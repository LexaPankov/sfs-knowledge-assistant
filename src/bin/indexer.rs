use std::{
    env,
    fs::File,
    io::{BufRead, BufReader},
};

use anyhow::{Context, Result, bail};
use dotenvy::dotenv;
use sfs_product_assistant::{
    config::Config, embedding::EmbeddingEngine, models::DocumentChunk, qdrant::QdrantStore,
};

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    let input = env::args().nth(1).ok_or_else(|| {
        anyhow::anyhow!("usage: cargo run --bin indexer -- <normalized-chunks.jsonl>")
    })?;
    let config = Config::from_env()?;
    let file = File::open(&input).with_context(|| format!("opening {input}"))?;
    let reader = BufReader::new(file);
    let mut chunks = Vec::new();

    for (line_number, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let chunk: DocumentChunk = serde_json::from_str(&line)
            .with_context(|| format!("invalid chunk JSON on line {}", line_number + 1))?;
        if chunk.text.trim().is_empty() {
            continue;
        }
        chunks.push(chunk);
    }
    if chunks.is_empty() {
        bail!("no non-empty chunks in input");
    }

    // The embedder pads each batch to its longest text, so batching chunks of
    // similar length avoids wasted work. Point IDs are deterministic, so the
    // order of upserts does not matter.
    chunks.sort_by_cached_key(|chunk| chunk.embedding_text().len());

    let store = QdrantStore::new(&config)?;
    store.ensure_collection().await?;
    let embedder = EmbeddingEngine::new(&config.embedding_url)?;
    let total = chunks.len();
    let batch_size = 64;
    let batches = chunks.chunks(batch_size);
    let batch_count = batches.len();
    for (index, batch) in batches.enumerate() {
        let texts = batch.iter().map(DocumentChunk::embedding_text).collect();
        let embeddings = embedder.embed_batch(texts).await?;
        store.upsert_batch(batch, &embeddings).await?;
        println!(
            "Indexed batch {}/{} ({} of {} chunks)",
            index + 1,
            batch_count,
            ((index + 1) * batch_size).min(total),
            total
        );
    }
    println!(
        "Indexing complete. Corpus version: {}",
        config.corpus_version
    );
    Ok(())
}
