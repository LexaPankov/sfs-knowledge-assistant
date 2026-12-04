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

pub async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok", "service": "sfs-product-assistant" }))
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
    let allowed_aliases: Vec<String> = (1..=sources.len())
        .map(|index| format!("S{index}"))
        .collect();
    let answer_markers = extract_source_ids(&draft.answer);
    let citation_ids = if draft.citation_ids.is_empty() {
        answer_markers.clone()
    } else {
        draft.citation_ids.clone()
    };
    let citations_valid = !citation_ids.is_empty()
        && citation_ids
            .iter()
            .all(|id| allowed_aliases.iter().any(|allowed| allowed == id))
        && answer_markers
            .iter()
            .all(|id| citation_ids.iter().any(|cited| cited == id));
    let mut answer = draft.answer.clone();
    if matches!(&status, AnswerStatus::Answered) && !citations_valid {
        status = AnswerStatus::NeedsHumanReview;
        answer = text(lang, Message::MissingCitations).to_string();
    }
    if !answer_markers.is_empty()
        && !answer_markers
            .iter()
            .all(|id| allowed_aliases.iter().any(|allowed| allowed == id))
    {
        status = AnswerStatus::NeedsHumanReview;
        answer = text(lang, Message::UnknownSource).to_string();
    }

    let verifier_needed = state.config.verifier_enabled
        && citations_valid
        && (mode == "compare" || contains_safety_terms(question) || sources.len() >= 5);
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
    use super::extract_source_ids;

    #[test]
    fn extracts_unique_inline_source_aliases_only() {
        assert_eq!(
            extract_source_ids("Fact [S1]. Another [S2], repeated [S1]; invalid [Sx] [S999x]."),
            vec!["S1", "S2"]
        );
    }
}
