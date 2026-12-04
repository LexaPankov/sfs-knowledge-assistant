use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub llm_name: String,
    pub llm_base_url: String,
    pub llm_api_key: String,
    pub embedding_url: String,
    pub qdrant_url: String,
    pub qdrant_api_key: Option<String>,
    pub qdrant_collection: String,
    pub corpus_version: String,
    pub port: u16,
    pub verifier_enabled: bool,
    /// Let Apertus pick the most useful sources from a wider candidate set.
    pub rerank_enabled: bool,
    /// Original documents, served read-only so the UI can open a cited page.
    pub docs_dir: Option<std::path::PathBuf>,
    /// Reserve context slots for documents whose title names a product code
    /// from the question (e.g. "BS-6,1" → "BS-6.1_Product Sheet").
    pub product_code_boost: bool,
    pub web_dir: std::path::PathBuf,
    pub docling_bin: Option<std::path::PathBuf>,
    /// Structured product knowledge from scripts/build_knowledge.py.
    pub knowledge_path: std::path::PathBuf,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        let llm_base_url =
            env::var("LLM_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:8001/v1/".to_string());
        let llm_api_key = env::var("LLM_API_KEY").unwrap_or_default();
        let qdrant_api_key = env::var("QDRANT_API_KEY")
            .ok()
            .filter(|value| !value.trim().is_empty());

        Ok(Self {
            llm_name: env::var("LLM_NAME").unwrap_or_else(|_| "apertus-v1-5-70b".to_string()),
            llm_base_url,
            llm_api_key,
            embedding_url: env::var("SFS_EMBEDDING_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8081".to_string()),
            qdrant_url: env::var("QDRANT_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:6333".to_string()),
            qdrant_api_key,
            qdrant_collection: env::var("QDRANT_COLLECTION")
                .unwrap_or_else(|_| "sfs_hybrid".to_string()),
            corpus_version: env::var("SFS_CORPUS_VERSION")
                .unwrap_or_else(|_| "local-dev".to_string()),
            port: env::var("PORT")
                .unwrap_or_else(|_| "8080".to_string())
                .parse()?,
            verifier_enabled: env::var("VERIFIER_ENABLED")
                .unwrap_or_else(|_| "true".to_string())
                .parse()
                .unwrap_or(true),
            // Off by default: in evaluation it fixed list questions but
            // dropped evidence elsewhere, for an extra model call.
            rerank_enabled: env::var("RERANK")
                .map(|value| value == "true" || value == "1")
                .unwrap_or(false),
            product_code_boost: env::var("PRODUCT_CODE_BOOST")
                .map(|value| value != "false" && value != "0")
                .unwrap_or(true),
            docs_dir: env::var_os("SFS_DOCS_DIR")
                .filter(|value| !value.is_empty())
                .map(Into::into),
            docling_bin: env::var_os("DOCLING_BIN").map(Into::into),
            knowledge_path: env::var_os("KNOWLEDGE_PATH")
                .map(Into::into)
                .unwrap_or_else(|| "storage/knowledge.json".into()),
            web_dir: env::var_os("WEB_DIR").map(Into::into).unwrap_or_else(|| {
                // Prefer the React build when present; fall back to the plain UI.
                let built = std::path::PathBuf::from("apps/web/dist");
                if built.join("index.html").is_file() {
                    built
                } else {
                    "web".into()
                }
            }),
        })
    }
}
