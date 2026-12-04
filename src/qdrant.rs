use anyhow::{Context, Result, bail};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::collections::HashSet;

use crate::{
    config::Config,
    embedding::EmbeddingPair,
    models::{DocumentChunk, RetrievedChunk},
};

#[derive(Clone)]
pub struct QdrantStore {
    client: Client,
    base_url: String,
    api_key: Option<String>,
    collection: String,
    corpus_version: String,
}

impl QdrantStore {
    pub fn new(config: &Config) -> Result<Self> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        Ok(Self {
            client,
            base_url: config.qdrant_url.trim_end_matches('/').to_string(),
            api_key: config.qdrant_api_key.clone(),
            collection: config.qdrant_collection.clone(),
            corpus_version: config.corpus_version.clone(),
        })
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut request = self
            .client
            .request(method, format!("{}{}", self.base_url, path));
        if let Some(key) = &self.api_key {
            request = request.header("api-key", key);
        }
        request
    }

    pub async fn ensure_collection(&self) -> Result<()> {
        let path = format!("/collections/{}", self.collection);
        let response = self
            .request(reqwest::Method::GET, &path)
            .send()
            .await
            .context("connecting to Qdrant")?;
        if response.status().is_success() {
            return Ok(());
        }
        if response.status() != StatusCode::NOT_FOUND {
            let body = response.text().await.unwrap_or_default();
            bail!("Qdrant collection lookup failed: {body}");
        }

        let body = json!({
            "vectors": {
                "dense": { "size": 1024, "distance": "Cosine" }
            },
            "sparse_vectors": {
                "sparse": { "modifier": "idf" }
            }
        });
        let response = self
            .request(reqwest::Method::PUT, &path)
            .json(&body)
            .send()
            .await
            .context("creating Qdrant collection")?;
        if !response.status().is_success() {
            bail!(
                "Qdrant collection create failed: {}",
                response.text().await.unwrap_or_default()
            );
        }
        Ok(())
    }

    pub async fn upsert_batch(
        &self,
        chunks: &[DocumentChunk],
        embeddings: &[EmbeddingPair],
    ) -> Result<()> {
        if chunks.len() != embeddings.len() {
            bail!("chunk and embedding batch sizes differ");
        }
        if chunks.is_empty() {
            return Ok(());
        }
        self.ensure_collection().await?;

        let points: Vec<Value> = chunks
            .iter()
            .zip(embeddings)
            .map(|(chunk, embedding)| {
                let point_id = uuid::Uuid::new_v5(
                    &uuid::Uuid::NAMESPACE_URL,
                    format!("{}:{}:{}", self.corpus_version, chunk.source, chunk.id).as_bytes(),
                );
                json!({
                    "id": point_id,
                    "vector": {
                        "dense": embedding.dense,
                        "sparse": {
                            "indices": embedding.sparse.indices,
                            "values": embedding.sparse.values
                        }
                    },
                    "payload": {
                        "chunk_id": chunk.id,
                        "text": chunk.retrieval_text(),
                        "table_blocks": chunk.table_blocks,
                        "source": chunk.source,
                        "title": chunk.title,
                        "location": chunk.location,
                        "language": chunk.language,
                        "document_version": chunk.document_version,
                        "corpus_version": self.corpus_version
                    }
                })
            })
            .collect();

        let path = format!("/collections/{}/points?wait=true", self.collection);
        let response = self
            .request(reqwest::Method::PUT, &path)
            .json(&json!({ "points": points }))
            .send()
            .await
            .context("upserting points into Qdrant")?;
        if !response.status().is_success() {
            bail!(
                "Qdrant upsert failed: {}",
                response.text().await.unwrap_or_default()
            );
        }
        Ok(())
    }

    pub async fn search(&self, query: &EmbeddingPair, limit: usize) -> Result<Vec<RetrievedChunk>> {
        let path = format!("/collections/{}/points/query", self.collection);
        let filter = json!({
            "must": [{ "key": "corpus_version", "match": { "value": self.corpus_version } }]
        });
        let candidate_limit = limit.max(32);
        let dense_points = match self
            .query_points(&path, json!(query.dense), "dense", &filter, candidate_limit)
            .await
        {
            Ok(points) => points,
            Err(error) if is_missing_dense_vector(&error) => {
                tracing::warn!(collection = %self.collection, "Qdrant collection has no dense vector; falling back to sparse retrieval");
                Vec::new()
            }
            Err(error) => return Err(error),
        };
        let sparse_points = self
            .query_points(
                &path,
                json!({ "indices": query.sparse.indices, "values": query.sparse.values }),
                "sparse",
                &filter,
                candidate_limit,
            )
            .await?;

        // Keep the semantic ranking intact, while reserving a small number of
        // slots for exact lexical matches such as product codes and standards.
        let dense_slots = if dense_points.is_empty() {
            0
        } else {
            (limit * 3 / 4).max(1).min(limit)
        };
        let sparse_slots = if dense_points.is_empty() {
            limit
        } else {
            limit.saturating_sub(dense_slots)
        };
        let mut seen = HashSet::new();
        let mut results = Vec::with_capacity(limit);
        if dense_slots > 0 {
            append_unique(&mut results, &mut seen, &dense_points, dense_slots);
        }
        if sparse_slots > 0 {
            append_unique(&mut results, &mut seen, &sparse_points, sparse_slots);
        }
        append_unique(&mut results, &mut seen, &dense_points, limit);
        append_unique(&mut results, &mut seen, &sparse_points, limit);
        results.truncate(limit);
        for (rank, chunk) in results.iter_mut().enumerate() {
            chunk.score = 1.0 / (rank as f32 + 1.0);
        }
        Ok(results)
    }

    async fn query_points(
        &self,
        path: &str,
        query: Value,
        using: &str,
        filter: &Value,
        limit: usize,
    ) -> Result<Vec<Value>> {
        let body = json!({
            "query": query,
            "using": using,
            "filter": filter,
            "limit": limit,
            "with_payload": true,
            "with_vectors": false
        });
        let response = self
            .request(reqwest::Method::POST, path)
            .json(&body)
            .send()
            .await
            .context("querying Qdrant")?;
        if !response.status().is_success() {
            bail!(
                "Qdrant {using} search failed: {}",
                response.text().await.unwrap_or_default()
            );
        }
        let value: Value = response.json().await.context("decoding Qdrant response")?;
        Ok(value
            .pointer("/result/points")
            .and_then(Value::as_array)
            .or_else(|| value.pointer("/result").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default())
    }
}

fn is_missing_dense_vector(error: &anyhow::Error) -> bool {
    error
        .to_string()
        .to_ascii_lowercase()
        .contains("vector with name `dense` is not configured")
}

fn append_unique(
    results: &mut Vec<RetrievedChunk>,
    seen: &mut HashSet<String>,
    points: &[Value],
    slots: usize,
) {
    let mut added = 0;
    for point in points {
        let Some(chunk) = parse_point(point) else {
            continue;
        };
        if seen.insert(chunk.id.clone()) {
            results.push(chunk);
            added += 1;
            if added >= slots {
                break;
            }
        }
    }
}

fn parse_point(point: &Value) -> Option<RetrievedChunk> {
    let payload = point.get("payload")?;
    let text = payload.get("text")?.as_str()?.to_string();
    let score = point.get("score").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    Some(RetrievedChunk {
        id: payload
            .get("chunk_id")
            .and_then(Value::as_str)
            .or_else(|| point.get("id").and_then(Value::as_str))
            .unwrap_or_default()
            .to_string(),
        source: payload
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or("Unknown source")
            .to_string(),
        title: payload
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        location: payload
            .get("location")
            .and_then(Value::as_str)
            .unwrap_or("Location unavailable")
            .to_string(),
        language: payload
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        text,
        score,
        table_blocks: payload
            .get("table_blocks")
            .and_then(|blocks| serde_json::from_value(blocks.clone()).ok())
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::is_missing_dense_vector;

    #[test]
    fn detects_only_qdrant_missing_dense_vector_error() {
        let missing = anyhow::anyhow!(
            "Qdrant dense search failed: {{\"status\":{{\"error\":\"Wrong input: Vector with name `dense` is not configured in this collection, available names: sparse\"}}}}"
        );
        let unrelated = anyhow::anyhow!("Qdrant connection timed out");
        assert!(is_missing_dense_vector(&missing));
        assert!(!is_missing_dense_vector(&unrelated));
    }
}
