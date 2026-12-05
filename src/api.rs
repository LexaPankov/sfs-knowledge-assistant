use std::{sync::Arc, time::Instant};

use std::path::{Component, PathBuf};

use axum::{
    Json,
    extract::{Path, Query, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use uuid::Uuid;

use crate::{
    apertus::ApertusClient,
    cache::AnswerCache,
    config::Config,
    embedding::EmbeddingEngine,
    messages::{Lang, Message, reply_language, text},
    models::{
        AnswerStatus, AskRequest, AskResponse, Citation, PipelineTrace, RetrievedChunk,
        TraceSource, TraceStep,
    },
    qdrant::QdrantStore,
    research::{PaperReport, Pledge, PledgeBoard, PledgeRequest, ResearchService},
};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub embeddings: EmbeddingEngine,
    pub qdrant: QdrantStore,
    pub apertus: ApertusClient,
    pub cache: AnswerCache,
    pub research: ResearchService,
    pub knowledge: Arc<crate::knowledge::Knowledge>,
}

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

impl axum::response::IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let body = Json(json!({ "error": self.1 }));
        (self.0, body).into_response()
    }
}

pub async fn health(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "sfs-product-assistant",
        "model": state.config.llm_name,
        "collection": state.config.qdrant_collection,
        "corpus_version": state.config.corpus_version,
        "verifier_enabled": state.config.verifier_enabled,
    }))
}

#[derive(serde::Deserialize)]
pub struct PaperRequest {
    pub paper: String,
    #[serde(default)]
    pub refresh: bool,
}

/// Paper Check: claims vs. cited works, funding disclosure, Bitcoin timestamp.
pub async fn research_check(
    State(state): State<AppState>,
    Json(request): Json<PaperRequest>,
) -> Result<Json<PaperReport>, ApiError> {
    state
        .research
        .check(&request.paper, request.refresh)
        .await
        .map(Json)
        .map_err(research_error)
}

pub async fn research_pledges(
    State(state): State<AppState>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<PledgeBoard>, ApiError> {
    let paper = query.get("paper").map(String::as_str).unwrap_or_default();
    state
        .research
        .pledges(paper)
        .await
        .map(Json)
        .map_err(research_error)
}

pub async fn research_pledge(
    State(state): State<AppState>,
    Json(request): Json<PledgeRequest>,
) -> Result<Json<Pledge>, ApiError> {
    state
        .research
        .pledge(request)
        .await
        .map(Json)
        .map_err(research_error)
}

/// Downloads a detached OpenTimestamps proof (`.ots`).
pub async fn research_proof(
    State(state): State<AppState>,
    Path(sha256): Path<String>,
    request: Request,
) -> Response {
    let Some(path) = state.research.proof_file(&sha256) else {
        return (StatusCode::NOT_FOUND, "Proof not found.").into_response();
    };
    match ServeFile::new(path).oneshot(request).await {
        Ok(response) => {
            let mut response = response.into_response();
            if let Ok(value) = format!(
                "attachment; filename=\"{}\"",
                if sha256.ends_with(".json") {
                    sha256.clone()
                } else {
                    format!("{}.ots", sha256.trim_end_matches(".ots"))
                }
            )
            .parse()
            {
                response
                    .headers_mut()
                    .insert(axum::http::header::CONTENT_DISPOSITION, value);
            }
            response
        }
        Err(_) => (StatusCode::NOT_FOUND, "Proof not found.").into_response(),
    }
}

fn research_error(error: anyhow::Error) -> ApiError {
    tracing::warn!(error = %format!("{error:#}"), "research check failed");
    ApiError(StatusCode::BAD_GATEWAY, format!("{error:#}"))
}

/// Serves an original document by its corpus-relative path so the UI can open
/// the cited page. Only plain relative paths inside `SFS_DOCS_DIR` resolve.
pub async fn source_file(
    State(state): State<AppState>,
    Path(relative): Path<String>,
    request: Request,
) -> Response {
    let not_found = || (StatusCode::NOT_FOUND, "Document not found.").into_response();
    let Some(root) = state.config.docs_dir.as_ref() else {
        return not_found();
    };
    let Some(path) = resolve_document(root, &relative) else {
        return not_found();
    };
    match ServeFile::new(path).oneshot(request).await {
        Ok(response) => response.into_response(),
        Err(_) => not_found(),
    }
}

fn resolve_document(root: &std::path::Path, relative: &str) -> Option<PathBuf> {
    let relative = std::path::Path::new(relative);
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let root = root.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    (path.starts_with(&root) && path.is_file()).then_some(path)
}

pub async fn ask(
    State(state): State<AppState>,
    Json(request): Json<AskRequest>,
) -> Result<Json<AskResponse>, ApiError> {
    run_query(state, request, false).await.map(Json)
}

pub async fn compare(
    State(state): State<AppState>,
    Json(request): Json<AskRequest>,
) -> Result<Json<AskResponse>, ApiError> {
    run_query(state, request, true).await.map(Json)
}

/// Times each pipeline stage for the UI's pipeline view.
struct Tracer {
    steps: Vec<TraceStep>,
    mark: Instant,
}

impl Tracer {
    fn new(started: Instant) -> Self {
        Self {
            steps: Vec::new(),
            mark: started,
        }
    }

    fn step(&mut self, id: &str, label: &str, service: &str, detail: String, state: &str) {
        let now = Instant::now();
        let ms = if state == "skip" {
            0.0
        } else {
            now.duration_since(self.mark).as_secs_f64() * 1000.0
        };
        self.steps.push(TraceStep {
            id: id.to_string(),
            label: label.to_string(),
            service: service.to_string(),
            detail,
            ms,
            state: state.to_string(),
        });
        self.mark = now;
    }

    fn finish(
        self,
        state: &AppState,
        path: &str,
        lang: Lang,
        sources: Vec<TraceSource>,
        hashes: Vec<(String, String)>,
    ) -> PipelineTrace {
        PipelineTrace {
            path: path.to_string(),
            language: format!("{lang:?}").to_lowercase(),
            collection: state.config.qdrant_collection.clone(),
            steps: self.steps,
            sources,
            hashes,
        }
    }
}

fn trace_sources(sources: &[RetrievedChunk], cited: &[String]) -> Vec<TraceSource> {
    sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let kind = if source.id.starts_with("kb:") {
                "knowledge"
            } else if source.id.starts_with("doc:") {
                "document"
            } else {
                "chunk"
            };
            let alias = format!("S{}", index + 1);
            TraceSource {
                id: alias.clone(),
                kind: kind.to_string(),
                title: if source.title.is_empty() {
                    source.source.clone()
                } else {
                    source.title.clone()
                },
                location: source.location.clone(),
                tier: crate::qdrant::source_tier(&source.source, false),
                score: source.score,
                cited: cited.iter().any(|id| id == &alias),
            }
        })
        .collect()
}

async fn run_query(
    state: AppState,
    request: AskRequest,
    compare: bool,
) -> Result<AskResponse, ApiError> {
    let started = Instant::now();
    let mut tracer = Tracer::new(started);
    let question = request.question.trim();
    let lang = reply_language(&request.language, question);
    if question.is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            text(lang, Message::EmptyQuestion).to_string(),
        ));
    }
    if question.chars().count() > 1200 {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            text(lang, Message::QuestionTooLong).to_string(),
        ));
    }
    tracer.step(
        "input",
        "Input guard",
        "Axum API · Rust",
        format!(
            "{} chars · reply in {}",
            question.chars().count(),
            format!("{lang:?}").to_uppercase()
        ),
        "ok",
    );

    let routed = crate::router::route(question, lang);
    tracer.step(
        "router",
        "Rule router",
        "src/router.rs · deterministic",
        if routed.is_some() {
            "matched an SFS rule: answered without a model call".to_string()
        } else {
            "no rule matched: continue to retrieval".to_string()
        },
        if routed.is_some() { "hit" } else { "ok" },
    );
    if let Some(routed) = routed {
        let trace = tracer.finish(&state, "rules", lang, Vec::new(), Vec::new());
        return Ok(AskResponse {
            status: routed.status,
            answer: routed.answer.to_string(),
            citations: Vec::new(),
            latency_ms: started.elapsed().as_millis(),
            cached: false,
            verifier_used: false,
            corpus_version: state.config.corpus_version.clone(),
            request_id: Uuid::new_v4().to_string(),
            model: "SFS rules · no model call".to_string(),
            trace: Some(trace),
        });
    }

    let mode = if compare || request.mode.eq_ignore_ascii_case("compare") {
        "compare"
    } else {
        "ask"
    };
    let cache_key = AnswerCache::make_key(
        question,
        &request.language,
        mode,
        &state.config.corpus_version,
        &state.config.llm_name,
    );
    let cached = state.cache.get(&cache_key);
    tracer.step(
        "cache",
        "Answer cache",
        "in-memory · key = question + corpus + model",
        if cached.is_some() {
            "hit: verified answer reused".to_string()
        } else {
            "miss".to_string()
        },
        if cached.is_some() { "hit" } else { "ok" },
    );
    if let Some(mut cached) = cached {
        let original = cached.trace.take().unwrap_or_default();
        let trace = tracer.finish(&state, "cache", lang, original.sources, original.hashes);
        cached.cached = true;
        cached.latency_ms = started.elapsed().as_millis();
        cached.request_id = Uuid::new_v4().to_string();
        cached.trace = Some(trace);
        return Ok(cached);
    }

    let query_embedding = state
        .embeddings
        .embed_query(question)
        .await
        .map_err(|error| internal_error(error, lang))?;
    tracer.step(
        "embed",
        "Embed question",
        "MLX · Qwen3-Embedding-0.6B · local",
        format!(
            "dense {} dims + sparse {} terms (hashed IDF, DE↔EN glossary)",
            query_embedding.dense.len(),
            query_embedding.sparse.indices.len()
        ),
        "ok",
    );
    let limit = if state.config.rerank_enabled {
        RERANK_CANDIDATES
    } else {
        CONTEXT_SOURCES
    };
    let candidates = state
        .qdrant
        .search(&query_embedding, question, limit)
        .await
        .map_err(|error| internal_error(error, lang))?;
    let candidate_pool = limit.max(32);
    tracer.step(
        "search",
        "Hybrid search",
        "Qdrant · vector database",
        format!(
            "top {candidate_pool} dense + top {candidate_pool} sparse, fused with source tiers{} → {}",
            if state.config.product_code_boost { " and product-code boost" } else { "" },
            candidates.len()
        ),
        "ok",
    );
    // Deterministic selections from product tables come first; retrieval
    // fills the remaining slots.
    let mut facts = state.knowledge.facts(question);
    let (clamping, variants, products) = state.knowledge.stats();
    tracer.step(
        "knowledge",
        "Product knowledge",
        "knowledge.json · deterministic solvers",
        if facts.is_empty() {
            format!("{clamping} clamping rows, {variants} variants, {products} products checked: no table rule applies")
        } else {
            format!(
                "{} computed fact(s): {}",
                facts.len(),
                facts
                    .iter()
                    .map(|fact| match fact.id.trim_start_matches("kb:") {
                        "clamping" => "clamping-range selection",
                        "variant" => "variant existence check",
                        "application" => "membrane → plate → fastener chain",
                        other => other,
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
        if facts.is_empty() { "ok" } else { "hit" },
    );
    let document = match state.qdrant.document_wide(question).await {
        Ok(document) => document,
        Err(error) => {
            tracing::warn!(error = %format!("{error:#}"), "document-wide read failed");
            None
        }
    };
    tracer.step(
        "document",
        "Whole-document read",
        "Qdrant · scroll by source",
        match &document {
            Some(document) => format!("\"which/all\" question: read all of {}", document.title),
            None => "not a which/all question".to_string(),
        },
        if document.is_some() { "hit" } else { "skip" },
    );
    let used_knowledge = !facts.is_empty();
    facts.extend(document);
    let candidates: Vec<RetrievedChunk> = facts.into_iter().chain(candidates).collect();
    let candidate_count = candidates.len();
    let sources: Vec<RetrievedChunk> = if state.config.rerank_enabled
        && candidates.len() > CONTEXT_SOURCES
    {
        match state
            .apertus
            .rerank(question, &candidates, CONTEXT_SOURCES)
            .await
        {
            Ok(sources) => sources,
            Err(error) => {
                tracing::warn!(error = %format!("{error:#}"), "rerank failed; using search order");
                candidates.into_iter().take(CONTEXT_SOURCES).collect()
            }
        }
    } else {
        candidates.into_iter().take(CONTEXT_SOURCES).collect()
    };
    tracer.step(
        "context",
        "Context selection",
        if state.config.rerank_enabled {
            "Apertus rerank"
        } else {
            "rank order · facts first"
        },
        format!(
            "{candidate_count} candidates → {} sources sent to the model",
            sources.len()
        ),
        "ok",
    );
    let path = if used_knowledge {
        "knowledge + retrieval"
    } else {
        "retrieval"
    };
    if sources.is_empty() {
        let trace = tracer.finish(&state, path, lang, Vec::new(), Vec::new());
        return Ok(AskResponse {
            status: AnswerStatus::NotInDocuments,
            answer: text(lang, Message::NoSources).to_string(),
            citations: Vec::new(),
            latency_ms: started.elapsed().as_millis(),
            cached: false,
            verifier_used: false,
            corpus_version: state.config.corpus_version.clone(),
            request_id: Uuid::new_v4().to_string(),
            model: state.config.llm_name.clone(),
            trace: Some(trace),
        });
    }

    let draft = state
        .apertus
        .answer(question, &request.language, mode, &sources)
        .await
        .map_err(|error| internal_error(error, lang))?;
    tracer.step(
        "generate",
        "Answer generation",
        "Apertus v1.5 70B · Keera gateway",
        format!(
            "temperature 0 · JSON mode · prompt {PROMPT_VERSION} · status \"{}\"",
            draft.status
        ),
        "ok",
    );
    let mut status = map_status(&draft.status);
    let check = check_citations(&draft.answer, &draft.citation_ids, sources.len());
    let citation_ids = check.ids.clone();
    let citations_valid = check.valid;
    let mut answer = draft.answer.clone();
    if matches!(&status, AnswerStatus::Answered) && !citations_valid {
        status = AnswerStatus::NeedsHumanReview;
        answer = text(lang, Message::MissingCitations).to_string();
    }
    if check.unknown_marker {
        status = AnswerStatus::NeedsHumanReview;
        answer = text(lang, Message::UnknownSource).to_string();
    }
    let citation_flagged = (!citations_valid && draft.status == "answered") || check.unknown_marker;
    tracer.step(
        "citations",
        "Citation gate",
        "Rust · deterministic",
        if citation_flagged {
            "answer cites a source that was not retrieved: blocked".to_string()
        } else {
            format!(
                "{} citation(s), all point to retrieved sources",
                citation_ids.len()
            )
        },
        if citation_flagged { "flag" } else { "ok" },
    );

    let verifier_needed = state.config.verifier_enabled
        && citations_valid
        && (mode == "compare" || contains_safety_terms(question));
    let mut verifier_used = false;
    let mut verifier_detail = "not needed: no comparison or safety topic".to_string();
    let mut verifier_state = "skip";
    if verifier_needed
        && matches!(
            &status,
            AnswerStatus::Answered | AnswerStatus::NeedsClarification
        )
    {
        verifier_used = true;
        let mut cited_draft = draft.clone();
        cited_draft.citation_ids = citation_ids.clone();
        match state.apertus.verify(question, &cited_draft, &sources).await {
            Ok(result) if result.passed => {
                verifier_detail = "second Apertus pass: every claim supported".to_string();
                verifier_state = "ok";
            }
            Ok(_) | Err(_) => {
                status = AnswerStatus::NeedsHumanReview;
                // Citations are valid here, so keep the cited draft visible
                // behind an explicit warning instead of hiding it.
                answer = format!("{}\n\n{}", text(lang, Message::VerifierWarning), answer);
                verifier_detail = "unsupported claim found: answer flagged for review".to_string();
                verifier_state = "flag";
            }
        }
    }
    tracer.step(
        "verify",
        "Claim verifier",
        "Apertus v1.5 70B · second pass",
        verifier_detail,
        verifier_state,
    );

    // A deterministic guard for what the model checks least reliably: values
    // borrowed from a similarly named product's table row.
    // Comparisons only: there several similarly named products meet in one
    // answer. In other answers table first columns are often categories
    // ("concrete substrate"), which would raise false alarms.
    let mut guard_state = "skip";
    let mut guard_detail = "comparisons only".to_string();
    if mode == "compare" && matches!(&status, AnswerStatus::Answered) {
        let issues = misattributed_values(question, &answer, &sources);
        guard_state = "ok";
        guard_detail = "no values borrowed from another product's row".to_string();
        if !issues.is_empty() {
            tracing::warn!(
                ?issues,
                "answer attributes table values to the wrong product"
            );
            status = AnswerStatus::NeedsHumanReview;
            answer = format!("{}\n\n{}", text(lang, Message::VerifierWarning), answer);
            guard_state = "flag";
            guard_detail = format!("{} value(s) belong to another product", issues.len());
        }
    }
    tracer.step(
        "attribution",
        "Attribution guard",
        "Rust · table rows by product",
        guard_detail,
        guard_state,
    );

    // One line per answer to locate run-to-run differences: same query and
    // retrieval hashes with a different answer hash point at generation.
    let source_ids: Vec<&str> = sources.iter().map(|source| source.id.as_str()).collect();
    let hashes = vec![
        ("query".to_string(), short_hash(question)),
        ("retrieval".to_string(), short_hash(&source_ids.join("|"))),
        ("answer".to_string(), short_hash(&answer)),
        ("prompt".to_string(), PROMPT_VERSION.to_string()),
    ];
    tracing::info!(
        query_hash = %hashes[0].1,
        retrieval_hash = %hashes[1].1,
        prompt_version = PROMPT_VERSION,
        model = %state.config.llm_name,
        status = ?status,
        answer_hash = %hashes[2].1,
        "answer trace"
    );

    let citations = citations_for(&sources, &citation_ids);
    let trace = tracer.finish(
        &state,
        path,
        lang,
        trace_sources(&sources, &citation_ids),
        hashes,
    );
    let response = AskResponse {
        status,
        answer,
        citations,
        latency_ms: started.elapsed().as_millis(),
        cached: false,
        verifier_used,
        corpus_version: state.config.corpus_version.clone(),
        request_id: Uuid::new_v4().to_string(),
        model: state.config.llm_name.clone(),
        trace: Some(trace),
    };

    if matches!(&response.status, AnswerStatus::Answered) && !response.citations.is_empty() {
        state.cache.put(cache_key, response.clone());
    }
    Ok(response)
}

struct CitationCheck {
    /// Source aliases the answer relies on: the model's `citation_ids`, or the
    /// inline `[S#]` markers when the model left that field empty.
    ids: Vec<String>,
    /// At least one citation, all citations resolve to retrieved sources, and
    /// every inline marker is listed among the citations.
    valid: bool,
    /// An inline marker points at a source that was never retrieved.
    unknown_marker: bool,
}

fn check_citations(answer: &str, citation_ids: &[String], source_count: usize) -> CitationCheck {
    let known = |id: &String| {
        id.strip_prefix('S')
            .and_then(|n| n.parse::<usize>().ok())
            .is_some_and(|n| (1..=source_count).contains(&n))
            && !id[1..].starts_with('0')
    };
    let markers = extract_source_ids(answer);
    let ids = if citation_ids.is_empty() {
        markers.clone()
    } else {
        citation_ids.to_vec()
    };
    let valid = !ids.is_empty()
        && ids.iter().all(known)
        && markers.iter().all(|marker| ids.contains(marker));
    let unknown_marker = markers.iter().any(|marker| !known(marker));
    CitationCheck {
        ids,
        valid,
        unknown_marker,
    }
}

fn extract_source_ids(answer: &str) -> Vec<String> {
    let bytes = answer.as_bytes();
    let mut ids = Vec::new();
    let mut index = 0;
    while index + 3 < bytes.len() {
        if bytes[index] != b'[' || bytes[index + 1] != b'S' {
            index += 1;
            continue;
        }
        let mut end = index + 2;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end > index + 2 && end < bytes.len() && bytes[end] == b']' {
            let id = String::from_utf8_lossy(&bytes[index + 1..end]).to_string();
            if !ids.contains(&id) {
                ids.push(id);
            }
            index = end + 1;
        } else {
            index += 1;
        }
    }
    ids
}

/// Values (cell texts with a digit) that the answer ties to a product, but
/// which the sources' tables only show in other products' rows. A clause
/// that names no product, or a value no table contains, is not judged.
fn misattributed_values(question: &str, answer: &str, sources: &[RetrievedChunk]) -> Vec<String> {
    let question = question.to_lowercase();
    // product (lower case) → values in its row
    let mut rows: Vec<(String, Vec<String>)> = Vec::new();
    for table in sources.iter().flat_map(|source| &source.table_blocks) {
        let mut by_row: std::collections::BTreeMap<usize, Vec<&crate::models::TableCell>> =
            std::collections::BTreeMap::new();
        for cell in table.cells.iter().filter(|cell| !cell.column_header) {
            by_row.entry(cell.row).or_default().push(cell);
        }
        for cells in by_row.values() {
            let Some(name) = cells.iter().min_by_key(|cell| cell.column) else {
                continue;
            };
            let product = name.text.trim().to_lowercase();
            if product.len() < 3 || !product.chars().any(char::is_alphabetic) {
                continue;
            }
            let values = cells
                .iter()
                .filter(|cell| cell.column != name.column)
                .map(|cell| cell.text.trim().to_lowercase())
                // Bare integers ("50") recur across rows and prove nothing.
                .filter(|value| {
                    value.len() >= 2
                        && value.chars().any(|c| c.is_ascii_digit())
                        && !value.chars().all(|c| c.is_ascii_digit())
                })
                .collect();
            rows.push((product, values));
        }
    }
    if rows.is_empty() {
        return Vec::new();
    }
    let mut issues = Vec::new();
    let lower = answer.to_lowercase();
    for clause in lower.split(['\n', ';']).flat_map(|part| part.split(". ")) {
        let named: Vec<&str> = rows
            .iter()
            .map(|(product, _)| product.as_str())
            // Only products the question asks about are judged.
            .filter(|product| contains_name(clause, product) && contains_name(&question, product))
            .collect();
        if named.is_empty() {
            continue;
        }
        for (product, values) in &rows {
            for value in values {
                if !clause.contains(value.as_str())
                    || named.iter().any(|n| n.contains(value.as_str()))
                {
                    continue;
                }
                let held_by_named = rows
                    .iter()
                    .any(|(other, vals)| named.contains(&other.as_str()) && vals.contains(value));
                if !held_by_named && !named.contains(&product.as_str()) {
                    issues.push(format!("{value} belongs to {product}"));
                }
            }
        }
    }
    issues.sort();
    issues.dedup();
    issues
}

/// `name` occurs in `text` and is not part of a longer word or code
/// ("board a" does not match inside "board ab").
fn contains_name(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + name.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric)
            && !after.is_some_and(|c| c.is_alphanumeric() || c == '-')
    })
}

/// Bump when prompts or source rendering change, so traces stay comparable.
const PROMPT_VERSION: &str = "v13";

fn short_hash(text: &str) -> String {
    crate::timestamp::sha256_hex(text.as_bytes())[..12].to_string()
}

const CONTEXT_SOURCES: usize = 8;
const RERANK_CANDIDATES: usize = 20;

fn map_status(value: &str) -> AnswerStatus {
    match value.trim().to_ascii_lowercase().as_str() {
        "answered" => AnswerStatus::Answered,
        "needs_clarification" => AnswerStatus::NeedsClarification,
        "out_of_scope" => AnswerStatus::OutOfScope,
        _ => AnswerStatus::NotInDocuments,
    }
}

fn citations_for(sources: &[RetrievedChunk], ids: &[String]) -> Vec<Citation> {
    ids.iter()
        .filter_map(|id| {
            let index = id
                .strip_prefix('S')?
                .parse::<usize>()
                .ok()?
                .checked_sub(1)?;
            let source = sources.get(index)?;
            Some(Citation {
                id: id.clone(),
                source: source.source.clone(),
                title: if source.title.is_empty() {
                    source.source.clone()
                } else {
                    source.title.clone()
                },
                location: source.location.clone(),
                excerpt: source.text.chars().take(420).collect(),
            })
        })
        .collect()
}

fn contains_safety_terms(question: &str) -> bool {
    let q = question.to_lowercase();
    [
        "wind",
        "windsog",
        "last",
        "load",
        "pull-out",
        "extraction",
        "torque",
        "rpm",
        "safety",
        "sicher",
        "sicherheit",
        "montage",
        "installation",
        "vorbohren",
        "arrachement",
        "carico",
        "calcolo",
        "beton",
        "concrete",
    ]
    .iter()
    .any(|term| q.contains(term))
}

fn internal_error(error: anyhow::Error, lang: Lang) -> ApiError {
    tracing::error!(error = %error, "request failed");
    ApiError(
        StatusCode::BAD_GATEWAY,
        text(lang, Message::InternalError).to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::{check_citations, extract_source_ids, misattributed_values, resolve_document};
    use crate::models::{RetrievedChunk, TableBlock, TableCell};

    fn table(rows: &[&[&str]]) -> RetrievedChunk {
        let mut cells = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            for (c, text) in row.iter().enumerate() {
                cells.push(TableCell {
                    row: r,
                    column: c,
                    row_span: 1,
                    column_span: 1,
                    text: text.to_string(),
                    row_header: false,
                    column_header: r == 0,
                    source_coordinate: None,
                });
            }
        }
        RetrievedChunk {
            id: "t".into(),
            text: String::new(),
            source: "s".into(),
            location: String::new(),
            language: String::new(),
            title: String::new(),
            score: 0.0,
            table_blocks: vec![TableBlock {
                id: format!("{rows:?}"),
                caption: String::new(),
                location: String::new(),
                provenance: None,
                cells,
            }],
        }
    }

    #[test]
    fn flags_values_borrowed_from_a_similarly_named_product() {
        let sources = vec![
            table(&[
                &["Product", "Thickness", "Fire class"],
                &["Panel A", "12.5", "A2-s1,d0"],
                &["Panel B", "15", "A1"],
            ]),
            table(&[
                &["Product", "Thickness", "Weight"],
                &["Board A", "12.5", "10.2"],
                &["Board B", "15", "12.4"],
            ]),
        ];
        let wrong = "Board A is 12.5 mm and weighs 10.2 kg/m². The fire class for Board A is A2-s1,d0 and for Board B is A1.";
        assert_eq!(
            misattributed_values("Compare Board A and Board B.", wrong, &sources),
            vec!["a1 belongs to panel b", "a2-s1,d0 belongs to panel a"]
        );
        let right = "Board A is 12.5 mm and weighs 10.2 kg/m²; Board B is 15 mm and weighs 12.4 kg/m². Panel A has fire class A2-s1,d0.";
        assert!(misattributed_values("Compare Board A and Board B.", right, &sources).is_empty());
        // Products the question does not ask about, and bare integers, are not judged.
        assert!(
            misattributed_values("Compare Board A and Board B.", "Panel A is A1.", &sources)
                .is_empty()
        );
        assert!(
            misattributed_values("Compare Board A and Board B.", "Board A: 15 mm", &sources)
                .is_empty()
        );
    }

    #[test]
    fn serves_only_files_inside_the_documents_folder() {
        let root = std::env::temp_dir().join(format!("sfs-docs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("Product Sheets")).unwrap();
        std::fs::write(root.join("Product Sheets/a.pdf"), b"%PDF").unwrap();
        std::fs::write(root.parent().unwrap().join("secret.txt"), b"x").unwrap();
        assert!(resolve_document(&root, "Product Sheets/a.pdf").is_some());
        assert!(resolve_document(&root, "../secret.txt").is_none());
        assert!(resolve_document(&root, "/etc/passwd").is_none());
        assert!(resolve_document(&root, "Product Sheets").is_none());
        assert!(resolve_document(&root, "").is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn accepts_answers_citing_retrieved_sources() {
        let check = check_citations(
            "Length 300 mm [S1], no. 2156413 [S2].",
            &ids(&["S1", "S2"]),
            8,
        );
        assert!(check.valid && !check.unknown_marker);
    }

    #[test]
    fn falls_back_to_inline_markers() {
        let check = check_citations("Pre-drill 12.5 mm boards [S3].", &[], 8);
        assert_eq!(check.ids, vec!["S3"]);
        assert!(check.valid);
    }

    #[test]
    fn rejects_missing_unknown_or_unlisted_citations() {
        assert!(!check_citations("No markers.", &[], 8).valid);
        let unknown = check_citations("Fact [S9].", &ids(&["S9"]), 8);
        assert!(!unknown.valid && unknown.unknown_marker);
        assert!(!check_citations("Fact [S2].", &ids(&["S1"]), 8).valid);
        assert!(!check_citations("Fact [S0].", &ids(&["S0"]), 8).valid);
        assert!(!check_citations("Fact [S01].", &ids(&["S01"]), 8).valid);
    }

    #[test]
    fn extracts_unique_inline_source_aliases_only() {
        assert_eq!(
            extract_source_ids("Fact [S1]. Another [S2], repeated [S1]; invalid [Sx] [S999x]."),
            vec!["S1", "S2"]
        );
    }
}
