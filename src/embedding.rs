use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const QUERY_INSTRUCTION: &str = "Given a question about SFS fastening products, retrieve the technical documentation passages that answer it";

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

#[derive(Deserialize)]
struct DenseResponse {
    vectors: Vec<Vec<f32>>,
}

#[derive(Clone)]
pub struct EmbeddingEngine {
    client: Client,
    endpoint: String,
}

impl EmbeddingEngine {
    pub fn new(endpoint: impl Into<String>) -> Result<Self> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()?;
        Ok(Self {
            client,
            endpoint: endpoint.into().trim_end_matches('/').to_string(),
        })
    }

    pub async fn embed_batch(&self, texts: Vec<String>) -> Result<Vec<EmbeddingPair>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let response = self
            .client
            .post(format!("{}/embed", self.endpoint))
            .json(&serde_json::json!({ "texts": texts }))
            .send()
            .await
            .context("calling local MLX embedding service")?;
        if !response.status().is_success() {
            bail!(
                "local MLX embedding service returned {}: {}",
                response.status(),
                response.text().await.unwrap_or_default()
            );
        }
        let dense = response
            .json::<DenseResponse>()
            .await
            .context("decoding local MLX embedding response")?
            .vectors;
        if dense.len() != texts.len() {
            bail!("embedding service returned a different number of vectors than texts");
        }
        if dense.iter().any(|v| v.len() != 1024) {
            bail!("embedding service must return 1024-dimensional Qwen3 vectors");
        }
        Ok(texts
            .iter()
            .zip(dense)
            .map(|(text, dense)| EmbeddingPair {
                dense,
                sparse: lexical_vector(text),
            })
            .collect())
    }

    pub async fn embed_one(&self, text: String) -> Result<EmbeddingPair> {
        self.embed_batch(vec![text])
            .await?
            .into_iter()
            .next()
            .context("embedding service returned no vector")
    }

    /// Embeds a user question. Qwen3-Embedding expects an instruction prefix
    /// on queries (documents are embedded without one); the sparse vector is
    /// built from the bare question so exact product codes still match.
    pub async fn embed_query(&self, question: &str) -> Result<EmbeddingPair> {
        let terms = crate::glossary::expansions(question).join(" ");
        let instructed = if terms.is_empty() {
            format!("Instruct: {QUERY_INSTRUCTION}\nQuery: {question}")
        } else {
            format!("Instruct: {QUERY_INSTRUCTION}\nQuery: {question} ({terms})")
        };
        let mut pair = self.embed_one(instructed).await?;
        pair.sparse = lexical_vector(&format!("{question} {terms}"));
        Ok(pair)
    }
}

/// Hashed term counts for Qdrant's IDF sparse index. Product codes stay whole
/// ("bs-6.1", "fi-r-20n"); decimal commas become points so "BS-6,1" in a table
/// matches "BS-6.1" in a file name, and "_" separates words in file names.
pub fn lexical_vector(text: &str) -> SparseVector {
    let mut counts: HashMap<u32, u32> = HashMap::new();
    let mut token = String::new();
    for ch in text.chars().flat_map(char::to_lowercase) {
        let ch = if ch == ',' { '.' } else { ch };
        if ch.is_alphanumeric() || matches!(ch, '-' | '/' | '.') {
            token.push(ch);
        } else {
            add_token(&mut counts, &token);
            token.clear();
        }
    }
    add_token(&mut counts, &token);

    let mut terms: Vec<_> = counts.into_iter().collect();
    terms.sort_unstable_by_key(|(index, _)| *index);
    SparseVector {
        indices: terms.iter().map(|(index, _)| *index as usize).collect(),
        values: terms
            .iter()
            .map(|(_, count)| (*count as f32).ln_1p())
            .collect(),
    }
}

fn add_token(counts: &mut HashMap<u32, u32>, token: &str) {
    let token = token.trim_matches(|ch: char| !ch.is_alphanumeric());
    if token.chars().count() < 2 {
        return;
    }
    let mut hash = 2_166_136_261u32;
    for byte in token.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    let index = hash.max(1);
    *counts.entry(index).or_default() += 1;
}

#[cfg(test)]
mod tests {
    use super::lexical_vector;

    #[test]
    fn decimal_comma_and_point_codes_share_a_term() {
        let comma = lexical_vector("BS-6,1×300");
        let point = lexical_vector("BS-6.1_Product Sheet");
        assert!(
            comma
                .indices
                .iter()
                .any(|index| point.indices.contains(index))
        );
        assert!(
            !lexical_vector("BS-S-6,1")
                .indices
                .iter()
                .any(|index| point.indices.contains(index))
        );
    }
}
