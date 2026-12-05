use anyhow::{Context, Result, bail};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::Arc};
use tokio::sync::OnceCell;

use crate::{
    config::Config,
    embedding::{EmbeddingPair, SparseVector},
    models::{DocumentChunk, RetrievedChunk, TableBlock},
};

#[derive(Clone)]
pub struct QdrantStore {
    client: Client,
    base_url: String,
    api_key: Option<String>,
    collection: String,
    corpus_version: String,
    product_code_boost: bool,
    titles: Arc<OnceCell<Vec<String>>>,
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
            product_code_boost: config.product_code_boost,
            titles: Arc::new(OnceCell::new()),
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
                let point_id = self.point_id(chunk);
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

    fn point_id(&self, chunk: &DocumentChunk) -> uuid::Uuid {
        uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_URL,
            format!("{}:{}:{}", self.corpus_version, chunk.source, chunk.id).as_bytes(),
        )
    }

    /// IDs of every point already stored, used to resume an interrupted run.
    pub async fn existing_ids(&self) -> Result<HashSet<String>> {
        let path = format!("/collections/{}/points/scroll", self.collection);
        let mut ids = HashSet::new();
        let mut offset = Value::Null;
        loop {
            let body = json!({ "limit": 5000, "offset": offset, "with_payload": false, "with_vector": false });
            let response = self
                .request(reqwest::Method::POST, &path)
                .json(&body)
                .send()
                .await
                .context("listing Qdrant points")?;
            if !response.status().is_success() {
                bail!(
                    "Qdrant scroll failed: {}",
                    response.text().await.unwrap_or_default()
                );
            }
            let value: Value = response.json().await?;
            for point in value
                .pointer("/result/points")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(id) = point.get("id").and_then(Value::as_str) {
                    ids.insert(id.to_string());
                }
            }
            offset = value
                .pointer("/result/next_page_offset")
                .cloned()
                .unwrap_or(Value::Null);
            if offset.is_null() {
                return Ok(ids);
            }
        }
    }

    pub fn point_key(&self, chunk: &DocumentChunk) -> String {
        self.point_id(chunk).to_string()
    }

    /// Replaces only the sparse vectors of already indexed chunks, e.g. after a
    /// tokenizer change, without recomputing dense embeddings.
    pub async fn update_sparse(
        &self,
        chunks: &[DocumentChunk],
        sparse: &[SparseVector],
    ) -> Result<()> {
        let points: Vec<Value> = chunks
            .iter()
            .zip(sparse)
            .map(|(chunk, vector)| {
                json!({
                    "id": self.point_id(chunk),
                    "vector": { "sparse": { "indices": vector.indices, "values": vector.values } }
                })
            })
            .collect();
        let path = format!("/collections/{}/points/vectors?wait=true", self.collection);
        let response = self
            .request(reqwest::Method::PUT, &path)
            .json(&json!({ "points": points }))
            .send()
            .await
            .context("updating sparse vectors in Qdrant")?;
        if !response.status().is_success() {
            bail!(
                "Qdrant sparse update failed: {}",
                response.text().await.unwrap_or_default()
            );
        }
        Ok(())
    }

    pub async fn search(
        &self,
        query: &EmbeddingPair,
        question: &str,
        limit: usize,
    ) -> Result<Vec<RetrievedChunk>> {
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
        let code_points = if self.product_code_boost && !dense_points.is_empty() {
            self.code_scoped_points(&path, query, question).await?
        } else {
            Vec::new()
        };
        // Warranties, declarations of performance and certificates repeat
        // product names on every page but rarely answer technical questions.
        let wants_paperwork = asks_for_paperwork(question);
        let code_points = prefer_technical(code_points, wants_paperwork);
        let dense_points = prefer_technical(dense_points, wants_paperwork);
        let sparse_points = prefer_technical(sparse_points, wants_paperwork);

        let mut seen = HashSet::new();
        let mut results = Vec::with_capacity(limit);

        // A product named in the question: give the model its whole product
        // sheet as one source instead of scattered fragments of it.
        let mut limit = limit;
        if let Some(sheet) = code_points
            .iter()
            .map(source_of)
            .find(|source| source.to_lowercase().contains("product sheet"))
        {
            if let Some(document) = self.whole_document(sheet, false).await? {
                seen.insert(format!("doc:{sheet}"));
                results.push(document);
                limit = limit.saturating_sub(2).max(results.len());
            }
        }
        let skip_source: Option<String> = results.first().map(|doc| doc.source.clone());
        let keep = |points: &[Value]| -> Vec<Value> {
            points
                .iter()
                .filter(|p| Some(source_of(p)) != skip_source.as_deref())
                .cloned()
                .collect()
        };
        let (code_points, dense_points, sparse_points) = (
            keep(&code_points),
            keep(&dense_points),
            keep(&sparse_points),
        );
        append_unique(&mut results, &mut seen, &code_points, CODE_SLOTS.min(limit));
        // System-level questions (isofast / isotak / isoweld): the current
        // catalogue describes the systems; overview tables only list parts.
        if mentions_system(question) {
            let catalogue = keep(&self.catalogue_points(&path, query).await?);
            let slots = (results.len() + 2).min(limit);
            append_unique(&mut results, &mut seen, &catalogue, slots);
        }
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

    /// Dense search restricted to documents whose title names a product code
    /// from the question, so a product's own sheet is not crowded out by
    /// catalogue pages about similar products (BS-6,1 vs BS-S-6,1).
    async fn code_scoped_points(
        &self,
        path: &str,
        query: &EmbeddingPair,
        question: &str,
    ) -> Result<Vec<Value>> {
        let codes = product_codes(question);
        if codes.is_empty() {
            return Ok(Vec::new());
        }
        let titles = self.titles.get_or_try_init(|| self.load_titles()).await?;
        let matched: Vec<&String> = titles
            .iter()
            .filter(|title| title_names_code(title, &codes))
            .take(64)
            .collect();
        if matched.is_empty() {
            return Ok(Vec::new());
        }
        let filter = json!({
            "must": [
                { "key": "corpus_version", "match": { "value": self.corpus_version } },
                { "key": "title", "match": { "any": matched } }
            ]
        });
        // Fetch more than the reserved slots so product sheets can win over
        // the many pages of declarations that share the product's name.
        self.query_points(path, json!(query.dense), "dense", &filter, CODE_SLOTS * 4)
            .await
    }

    /// All chunks of one document in page order, condensed into a single
    /// source. `None` when the document is too large to pass whole.
    /// `wide`: document-wide questions. Every chunk of the document is kept;
    /// if the document exceeds the budget, each part is shortened rather than
    /// parts dropped, and the text states its coverage.
    async fn whole_document(&self, source: &str, wide: bool) -> Result<Option<RetrievedChunk>> {
        let path = format!("/collections/{}/points/scroll", self.collection);
        let body = json!({
            "limit": 400,
            "with_payload": ["text", "location", "table_blocks", "title", "language", "source"],
            "with_vector": false,
            "filter": { "must": [
                { "key": "corpus_version", "match": { "value": self.corpus_version } },
                { "key": "source", "match": { "value": source } }
            ] }
        });
        let response = self
            .request(reqwest::Method::POST, &path)
            .json(&body)
            .send()
            .await
            .context("reading a whole document from Qdrant")?;
        if !response.status().is_success() {
            bail!(
                "Qdrant scroll failed: {}",
                response.text().await.unwrap_or_default()
            );
        }
        let value: Value = response.json().await?;
        // Each table is printed whole, once, where its first row chunk sits;
        // text chunks keep their own text. Ordered by page, then first row.
        let mut printed_tables = HashSet::new();
        let mut parts: Vec<(usize, usize, String)> = Vec::new();
        for point in value
            .pointer("/result/points")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(payload) = point.get("payload") else {
                continue;
            };
            let location = payload
                .get("location")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let tables: Vec<TableBlock> = payload
                .get("table_blocks")
                .and_then(|blocks| serde_json::from_value(blocks.clone()).ok())
                .unwrap_or_default();
            let body = if tables.is_empty() {
                payload
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            } else {
                tables
                    .iter()
                    .filter(|table| printed_tables.insert(table.id.clone()))
                    .map(TableBlock::compact_text)
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            if body.trim().is_empty() {
                continue;
            }
            parts.push((
                first_page(&location),
                first_row(&location),
                format!(
                    "[{}]\n{body}",
                    location.split(", table").next().unwrap_or(&location)
                ),
            ));
        }
        if parts.is_empty() {
            return Ok(None);
        }
        parts.sort_by_key(|(page, row, _)| (*page, *row));
        let full_len: usize = parts.iter().map(|(_, _, text)| text.len()).sum();
        if !wide && full_len > MAX_DOCUMENT_CHARS {
            return Ok(None);
        }
        let per_part = if wide && full_len > WIDE_DOCUMENT_CHARS {
            Some(WIDE_DOCUMENT_CHARS / parts.len().max(1))
        } else {
            None
        };
        let mut text = parts
            .iter()
            .map(|(_, _, text)| match per_part {
                Some(limit) if text.len() > limit => {
                    let mut end = limit;
                    while !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    format!("{} [...]", &text[..end])
                }
                _ => text.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        if wide {
            let pages: std::collections::BTreeSet<usize> = parts
                .iter()
                .map(|(page, _, _)| *page)
                .filter(|p| *p > 0)
                .collect();
            text = format!(
                "Coverage: all {} parts of this document ({} pages) are included{}. Answer \"which/all\" questions from the complete document and say so.\n\n{text}",
                parts.len(),
                pages.len(),
                if per_part.is_some() {
                    ", each shortened to its beginning"
                } else {
                    ""
                }
            );
        }
        let pages: Vec<usize> = parts
            .iter()
            .map(|(page, _, _)| *page)
            .filter(|p| *p > 0)
            .collect();
        let location = match (pages.iter().min(), pages.iter().max()) {
            (Some(first), Some(last)) if first != last => format!("Pages {first}-{last}"),
            (Some(page), _) => format!("Page {page}"),
            _ => "Whole document".to_string(),
        };
        let first = value
            .pointer("/result/points/0/payload")
            .cloned()
            .unwrap_or(Value::Null);
        Ok(Some(RetrievedChunk {
            id: format!("doc:{source}"),
            text,
            source: source.to_string(),
            title: first
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            location,
            language: first
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            score: 1.0,
            table_blocks: Vec::new(),
        }))
    }

    /// Document-wide mode: the question enumerates something about one
    /// product's document (e.g. the languages of its declaration of
    /// performance); returns that whole document with a coverage note.
    pub async fn document_wide(&self, question: &str) -> Result<Option<RetrievedChunk>> {
        let Some(kind) = document_wide_type(question) else {
            return Ok(None);
        };
        let codes = product_codes(question);
        if codes.is_empty() {
            return Ok(None);
        }
        let titles = self.titles.get_or_try_init(|| self.load_titles()).await?;
        let Some(title) = titles
            .iter()
            .find(|title| title_names_code(title, &codes) && title.to_lowercase().contains(kind))
        else {
            return Ok(None);
        };
        // Titles are file stems; look the source up by title.
        let path = format!("/collections/{}/points/scroll", self.collection);
        let body = json!({
            "limit": 1,
            "with_payload": ["source"],
            "with_vector": false,
            "filter": { "must": [
                { "key": "corpus_version", "match": { "value": self.corpus_version } },
                { "key": "title", "match": { "value": title } }
            ] }
        });
        let response = self
            .request(reqwest::Method::POST, &path)
            .json(&body)
            .send()
            .await
            .context("looking up a document by title")?;
        let value: Value = response.json().await?;
        let Some(source) = value
            .pointer("/result/points/0/payload/source")
            .and_then(Value::as_str)
        else {
            return Ok(None);
        };
        self.whole_document(source, true).await
    }

    /// Dense search within the current (2025) catalogues.
    async fn catalogue_points(&self, path: &str, query: &EmbeddingPair) -> Result<Vec<Value>> {
        let titles = self.titles.get_or_try_init(|| self.load_titles()).await?;
        let catalogues: Vec<&String> = titles
            .iter()
            .filter(|title| {
                let lower = title.to_lowercase();
                lower.contains("2025") && (lower.contains("katalog") || lower.contains("catalog"))
            })
            .collect();
        if catalogues.is_empty() {
            return Ok(Vec::new());
        }
        let filter = json!({
            "must": [
                { "key": "corpus_version", "match": { "value": self.corpus_version } },
                { "key": "title", "match": { "any": catalogues } }
            ]
        });
        self.query_points(path, json!(query.dense), "dense", &filter, 2)
            .await
    }

    async fn load_titles(&self) -> Result<Vec<String>> {
        let path = format!("/collections/{}/points/scroll", self.collection);
        let mut titles = HashSet::new();
        let mut offset = Value::Null;
        loop {
            let body = json!({
                "limit": 2000,
                "offset": offset,
                "with_payload": ["title"],
                "with_vector": false,
                "filter": { "must": [{ "key": "corpus_version", "match": { "value": self.corpus_version } }] }
            });
            let response = self
                .request(reqwest::Method::POST, &path)
                .json(&body)
                .send()
                .await
                .context("listing document titles in Qdrant")?;
            if !response.status().is_success() {
                bail!(
                    "Qdrant scroll failed: {}",
                    response.text().await.unwrap_or_default()
                );
            }
            let value: Value = response.json().await?;
            for point in value
                .pointer("/result/points")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(title) = point.pointer("/payload/title").and_then(Value::as_str) {
                    titles.insert(title.to_string());
                }
            }
            offset = value
                .pointer("/result/next_page_offset")
                .cloned()
                .unwrap_or(Value::Null);
            if offset.is_null() {
                break;
            }
        }
        tracing::info!(documents = titles.len(), "loaded document titles");
        Ok(titles.into_iter().collect())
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

const CODE_SLOTS: usize = 3;

fn mentions_system(question: &str) -> bool {
    let lower = question.to_lowercase();
    ["isofast", "isotak", "isoweld"]
        .iter()
        .any(|system| lower.contains(system))
}
const MAX_DOCUMENT_CHARS: usize = 14_000;
const WIDE_DOCUMENT_CHARS: usize = 40_000;

/// "Which/all/every" questions that name a document type of a product.
fn document_wide_type(question: &str) -> Option<&'static str> {
    let lower = question.to_lowercase();
    let enumerates = [
        "which languages",
        "what languages",
        "welche sprachen",
        "welchen sprachen",
        "quelles langues",
        "quelle lingue",
        "in which",
        "alle ",
        "all ",
        "every",
        "list",
        "liste",
        "tous",
        "tutti",
        "tutte",
    ]
    .iter()
    .any(|term| lower.contains(term));
    if !enumerates {
        return None;
    }
    [
        (
            &[
                "declaration of performance",
                "leistungserklärung",
                "déclaration des performances",
                "dichiarazione di prestazione",
                "dop",
            ][..],
            "declaration of performance",
        ),
        (
            &[
                "product sheet",
                "datenblatt",
                "fiche produit",
                "scheda prodotto",
            ][..],
            "product sheet",
        ),
    ]
    .iter()
    .find(|(terms, _)| terms.iter().any(|term| lower.contains(term)))
    .map(|(_, kind)| *kind)
}

/// "Page 2, table rows 10-17" → 10; 0 for text chunks.
fn first_row(location: &str) -> usize {
    location
        .split_once("rows ")
        .and_then(|(_, rows)| rows.split('-').next())
        .and_then(|row| row.trim().parse().ok())
        .unwrap_or(0)
}

/// "Page 5, table rows 2-8" → 5; 0 when there is no page.
fn first_page(location: &str) -> usize {
    location
        .split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())
        .and_then(|part| part.parse().ok())
        .filter(|_| location.to_lowercase().starts_with("page"))
        .unwrap_or(0)
}

fn source_of(point: &Value) -> &str {
    point
        .pointer("/payload/source")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn is_paperwork(source: &str) -> bool {
    let lower = source.to_lowercase();
    [
        "warranties/",
        "dops/",
        "fm coc",
        "gutachten",
        "declaration of performance",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn asks_for_paperwork(question: &str) -> bool {
    let lower = question.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    // Short abbreviations must match whole words ("eta" is inside "metallic").
    words
        .iter()
        .any(|w| matches!(*w, "dop" | "dops" | "eta" | "fm" | "ce"))
        || [
            "warrant",
            "garantie",
            "gewährleist",
            "declaration",
            "leistungserklärung",
            "certificat",
            "zertifikat",
            "approval",
            "zulassung",
            "gutachten",
        ]
        .iter()
        .any(|term| words.iter().any(|w| w.starts_with(term)))
}

/// Ranks current official documents first: 0 = catalogues, product sheets
/// and installation guidance, 1 = other material, 2 = the archive of flat-roof
/// info bulletins up to 2019, 3 = warranties, declarations and certificates.
pub fn source_tier(source: &str, wants_paperwork: bool) -> u8 {
    let lower = source.to_lowercase();
    if is_paperwork(&lower) {
        return if wants_paperwork { 1 } else { 3 };
    }
    if [
        "catalogues/",
        "product sheets/",
        "hardboard recommendations/",
        "operating instructions/",
        "isoweld pull-through",
        "partial safety factors",
        "eta/",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
    {
        0
    } else if [
        "fr infos/2015/",
        "fr infos/2016/",
        "fr infos/2017/",
        "fr infos/2018/",
        "fr infos/2019/",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
    {
        // Superseded material such as the 2017 catalogue; recent bulletins
        // stay at tier 1 because they answer specific application questions.
        2
    } else {
        1
    }
}

/// Stable reorder by source tier, so within a tier the search ranking holds.
fn prefer_technical(mut points: Vec<Value>, wants_paperwork: bool) -> Vec<Value> {
    points.sort_by_key(|p| source_tier(source_of(p), wants_paperwork));
    points
}

/// Product codes in a question: hyphenated tokens with letters and digits,
/// such as "BS-6,1", "FI-R-20n" or "TIA-T25-6,3". Lengths after "×"/"x" are
/// dropped ("BS-6,1×320" → "bs-6.1") and decimal commas become points.
pub fn product_codes(question: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for word in question.split_whitespace() {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let mut code = normalize_code(word);
        if let Some(position) = code.find('×') {
            code.truncate(position);
        } else if let Some(position) = code.char_indices().skip(1).find_map(|(i, c)| {
            (c == 'x'
                && code[..i].ends_with(|p: char| p.is_ascii_digit())
                && code[i + 1..].starts_with(|n: char| n.is_ascii_digit()))
            .then_some(i)
        }) {
            code.truncate(position);
        }
        if code.contains('-')
            && code.chars().any(|c| c.is_ascii_alphabetic())
            && code.chars().any(|c| c.is_ascii_digit())
            && !codes.contains(&code)
        {
            codes.push(code);
        }
    }
    codes
}

fn normalize_code(text: &str) -> String {
    text.to_lowercase().replace(',', ".")
}

/// True when one of the title's "_"- or space-separated parts is exactly a
/// code, so "BS-6.1_Product Sheet_EN" names "bs-6.1" but not "bs-s-6.1".
fn title_names_code(title: &str, codes: &[String]) -> bool {
    normalize_code(title)
        .split(|c: char| c == '_' || c.is_whitespace())
        .any(|part| codes.iter().any(|code| code == part))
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
    use super::{is_missing_dense_vector, product_codes, title_names_code};

    #[test]
    fn extracts_product_codes_from_questions() {
        assert_eq!(
            product_codes("Bis zu welcher Länge gibt es die BS-6,1 und welche Materialnummer?"),
            vec!["bs-6.1"]
        );
        assert_eq!(
            product_codes("Bitte die Materialnummer für die BS-6,1×320."),
            vec!["bs-6.1"]
        );
        assert_eq!(
            product_codes("Is FI-R-20n ok with TIA-T25-6,3?"),
            vec!["fi-r-20n", "tia-t25-6.3"]
        );
        assert!(product_codes("What is the difference between isofast and isotak?").is_empty());
        assert!(product_codes("Artikelnummer 1814780").is_empty());
    }

    #[test]
    fn recognizes_paperwork_questions_by_whole_words() {
        use super::asks_for_paperwork;
        assert!(asks_for_paperwork("Gibt es eine ETA für die BS-6,1?"));
        assert!(asks_for_paperwork("Which warranty applies to isotak?"));
        assert!(!asks_for_paperwork("isofast is a full metallic system"));
        assert!(!asks_for_paperwork("Welche Drehzahl für Holz?"));
    }

    #[test]
    fn ranks_current_official_documents_first() {
        use super::source_tier;
        assert_eq!(
            source_tier("Catalogues/DE/SFS_Flachdach_Katalog_2025_DE_WEB.pdf", false),
            0
        );
        assert_eq!(
            source_tier(
                "Product Sheets/02 Fasteners/BS-6.1_Product Sheet_EN_V3.01.pdf",
                false
            ),
            0
        );
        assert_eq!(
            source_tier("FR Infos/2017/2017_001_Flat Roof Catalogue/x.pdf", false),
            2
        );
        assert_eq!(
            source_tier("FR Infos/2022/2022_003 isotak sleeves/x.pdf", false),
            1
        );
        assert_eq!(
            source_tier("Warranties/10 Years/Fasteners/WD-10.pdf", false),
            3
        );
        assert_eq!(
            source_tier("DoPs/Fasteners/BS-6,1_Declaration of Performance.pdf", true),
            1
        );
    }

    #[test]
    fn detects_document_wide_questions() {
        use super::document_wide_type;
        assert_eq!(
            document_wide_type(
                "In which languages is the Declaration of Performance for the BS-6,1 available?"
            ),
            Some("declaration of performance")
        );
        assert_eq!(
            document_wide_type("What is the pull-out value of BS-6,1?"),
            None
        );
        assert_eq!(
            document_wide_type("Which product sheet describes BS-6,1?"),
            None
        );
        assert_eq!(
            document_wide_type("List all accessories in the product sheet of BS-6,1."),
            Some("product sheet")
        );
    }

    #[test]
    fn matches_titles_by_whole_code() {
        let codes = vec!["bs-6.1".to_string()];
        assert!(title_names_code("BS-6.1_Product Sheet_EN_V3.01", &codes));
        assert!(title_names_code(
            "BS-6,1_Declaration of Performance",
            &codes
        ));
        assert!(!title_names_code("BS-S-6.1_Product Sheet_EN_V3.01", &codes));
        assert!(!title_names_code(
            "SFS_Flachdach_Katalog_2025_DE_WEB",
            &codes
        ));
    }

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
