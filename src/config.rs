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
        })
    }
}
