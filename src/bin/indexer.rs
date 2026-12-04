use std::{
    collections::HashMap,
    env,
    fs::File,
    io::{BufRead, BufReader},
};

use anyhow::{Context, Result, bail};
use dotenvy::dotenv;
use sfs_product_assistant::{
    config::Config,
    embedding::{EmbeddingEngine, lexical_vector},
    models::DocumentChunk,
    qdrant::QdrantStore,
};

const MAX_IDENTICAL_COPIES: usize = 2;

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    let args: Vec<String> = env::args().skip(1).collect();
    let sparse_only = args.iter().any(|arg| arg == "--sparse-only");
    let resume = args.iter().any(|arg| arg == "--resume");
    let tables_only = args.iter().any(|arg| arg == "--tables-only");
    let input = args
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .cloned()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "usage: cargo run --bin indexer -- <normalized-chunks.jsonl> [--resume | --tables-only | --sparse-only]"
            )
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

    // Boilerplate such as warranty terms repeats verbatim across hundreds of
    // documents and would crowd out product facts in retrieval; keep at most
    // two copies of any identical text.
    let before = chunks.len();
    let mut copies: HashMap<String, usize> = HashMap::new();
    chunks.retain(|chunk| {
        let count = copies.entry(chunk.text.trim().to_string()).or_default();
        *count += 1;
        *count <= MAX_IDENTICAL_COPIES
    });
    println!(
        "Skipped {} repeated chunks; indexing {}",
        before - chunks.len(),
        chunks.len()
    );

    // The embedder pads each batch to its longest text, so batching chunks of
    // similar length avoids wasted work. Point IDs are deterministic, so the
    // order of upserts does not matter.
    chunks.sort_by_cached_key(|chunk| chunk.embedding_text().len());

    let store = QdrantStore::new(&config)?;
    if sparse_only {
        // Same chunk selection as a full run, so every point already exists.
        for (index, batch) in chunks.chunks(512).enumerate() {
            let sparse: Vec<_> = batch
                .iter()
                .map(|chunk| lexical_vector(&chunk.embedding_text()))
                .collect();
            store.update_sparse(batch, &sparse).await?;
            println!("Updated sparse vectors for batch {}", index + 1);
        }
        println!(
            "Sparse update complete. Corpus version: {}",
            config.corpus_version
        );
        return Ok(());
    }
    store.ensure_collection().await?;
    if tables_only {
        // Re-embed table chunks after a change to their embedding text; points
        // keep their IDs, so the upsert replaces them in place.
        chunks.retain(|chunk| !chunk.table_blocks.is_empty());
        println!("Re-embedding {} table chunks", chunks.len());
    }
    if resume {
        let existing = store.existing_ids().await?;
        let before = chunks.len();
        chunks.retain(|chunk| !existing.contains(&store.point_key(chunk)));
        println!(
            "Resuming: {} already indexed, {} to go",
            before - chunks.len(),
            chunks.len()
        );
    }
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
