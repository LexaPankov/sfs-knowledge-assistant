use std::{sync::Arc, time::Instant};

use axum::{Json, extract::State, http::StatusCode};
use serde_json::json;
use uuid::Uuid;

use crate::{
    apertus::ApertusClient,
    cache::AnswerCache,
    config::Config,
    embedding::EmbeddingEngine,
    messages::{Lang, Message, reply_language, text},
    models::{AnswerStatus, AskRequest, AskResponse, Citation, RetrievedChunk},
    qdrant::QdrantStore,
};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub embeddings: EmbeddingEngine,
    pub qdrant: QdrantStore,
    pub apertus: ApertusClient,
    pub cache: AnswerCache,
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

async fn run_query(
    state: AppState,
    request: AskRequest,
    compare: bool,
) -> Result<AskResponse, ApiError> {
    let started = Instant::now();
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
    if let Some(mut cached) = state.cache.get(&cache_key) {
        cached.cached = true;
        cached.latency_ms = started.elapsed().as_millis();
        cached.request_id = Uuid::new_v4().to_string();
        return Ok(cached);
    }

    let query_embedding = state
        .embeddings
        .embed_query(question)
        .await
        .map_err(|error| internal_error(error, lang))?;
    let sources = state
        .qdrant
        .search(&query_embedding, 8)
        .await
        .map_err(|error| internal_error(error, lang))?;
    if sources.is_empty() {
        return Ok(AskResponse {
            status: AnswerStatus::NotInDocuments,
            answer: text(lang, Message::NoSources).to_string(),
            citations: Vec::new(),
            latency_ms: started.elapsed().as_millis(),
            cached: false,
            verifier_used: false,
            corpus_version: state.config.corpus_version.clone(),
            request_id: Uuid::new_v4().to_string(),
        });
    }

    let draft = state
        .apertus
        .answer(question, &request.language, mode, &sources)
        .await
        .map_err(|error| internal_error(error, lang))?;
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

    let verifier_needed = state.config.verifier_enabled
        && citations_valid
        && (mode == "compare" || contains_safety_terms(question));
    let mut verifier_used = false;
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
            Ok(result) if result.passed => {}
            Ok(_) | Err(_) => {
                status = AnswerStatus::NeedsHumanReview;
                // Citations are valid here, so keep the cited draft visible
                // behind an explicit warning instead of hiding it.
                answer = format!("{}\n\n{}", text(lang, Message::VerifierWarning), answer);
            }
        }
    }

    let citations = citations_for(&sources, &citation_ids);
    let response = AskResponse {
        status,
        answer,
        citations,
        latency_ms: started.elapsed().as_millis(),
        cached: false,
        verifier_used,
        corpus_version: state.config.corpus_version.clone(),
        request_id: Uuid::new_v4().to_string(),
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
    use super::{check_citations, extract_source_ids};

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
