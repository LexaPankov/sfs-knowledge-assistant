use anyhow::{Context, Result};
use fastembed::{Bgem3Embedding, Bgem3InitOptions, Bgem3Model};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, Serialize)]
pub struct SparseVector {
    pub indices: Vec<usize>,
    pub values: Vec<f32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EmbeddingPair {
    pub dense: Vec<f32>,
    pub sparse: SparseVector,
}

#[derive(Clone)]
pub struct EmbeddingEngine {
    inner: Arc<Mutex<Option<Bgem3Embedding>>>,
    cache_dir: PathBuf,
}

impl EmbeddingEngine {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
            cache_dir,
        }
    }

    pub async fn embed_batch(&self, texts: Vec<String>) -> Result<Vec<EmbeddingPair>> {
        let inner = Arc::clone(&self.inner);
        let cache_dir = self.cache_dir.clone();
        tokio::task::spawn_blocking(move || {
            let mut guard = inner
                .lock()
                .map_err(|_| anyhow::anyhow!("embedding lock poisoned"))?;
            if guard.is_none() {
                std::fs::create_dir_all(&cache_dir).with_context(|| {
                    format!("creating embedding cache at {}", cache_dir.display())
                })?;
                let options = Bgem3InitOptions::new(Bgem3Model::BGEM3Q)
                    .with_cache_dir(cache_dir)
                    .with_show_download_progress(true);
                *guard = Some(
                    Bgem3Embedding::try_new(options)
                        .context("loading open-weight BGE-M3 embedding model")?,
                );
            }
            let output = guard
                .as_mut()
                .expect("model initialized")
                .embed(texts, None)
                .context("generating dense and sparse BGE-M3 embeddings")?;

            Ok(output
                .dense
                .into_iter()
                .zip(output.sparse)
                .map(|(dense, sparse)| EmbeddingPair {
                    dense,
                    sparse: SparseVector {
                        indices: sparse.indices,
                        values: sparse.values,
                    },
                })
                .collect())
        })
        .await
        .context("embedding task panicked")?
    }

    pub async fn embed_one(&self, text: String) -> Result<EmbeddingPair> {
        self.embed_batch(vec![text])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("embedding model returned no vector"))
    }
}
