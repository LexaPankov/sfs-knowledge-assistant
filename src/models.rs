use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentChunk {
    pub id: String,
    pub text: String,
    pub source: String,
    pub location: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub document_version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetrievedChunk {
    pub id: String,
    pub text: String,
    pub source: String,
    pub location: String,
    pub language: String,
    pub title: String,
    pub score: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerStatus {
    Answered,
    NeedsClarification,
    NotInDocuments,
    OutOfScope,
    NeedsHumanReview,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Citation {
    pub id: String,
    pub source: String,
    pub title: String,
    pub location: String,
    pub excerpt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AskRequest {
    pub question: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub mode: String,
}

fn default_language() -> String {
    "auto".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AskResponse {
    pub status: AnswerStatus,
    pub answer: String,
    pub citations: Vec<Citation>,
    pub latency_ms: u128,
    pub cached: bool,
    pub verifier_used: bool,
    pub corpus_version: String,
    pub request_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelAnswer {
    pub status: String,
    pub answer: String,
    #[serde(default)]
    pub citation_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationResult {
    pub passed: bool,
    #[serde(default)]
    pub issues: Vec<String>,
}
