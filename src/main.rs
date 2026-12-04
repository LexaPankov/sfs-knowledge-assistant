use std::{net::SocketAddr, sync::Arc};

use axum::{
    Router,
    routing::{get, post},
};
use sfs_product_assistant::{
    apertus::ApertusClient,
    audit,
    api::{
        AppState, ask, compare, health, research_check, research_pledge, research_pledges,
        research_proof, source_file,
    },
    cache::AnswerCache,
    config::Config,
    embedding::EmbeddingEngine,
    qdrant::QdrantStore,
    research::ResearchService,
};
use tower_http::{services::ServeDir, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Arc::new(Config::from_env()?);
    let qdrant = QdrantStore::new(&config)?;
    qdrant.ensure_collection().await?;
    let embeddings = EmbeddingEngine::new(&config.embedding_url)?;
    let apertus = ApertusClient::new(&config)?;
    let research = ResearchService::new(
        apertus.clone(),
        embeddings.clone(),
        "storage/research",
        config.docling_bin.clone(),
    )?;
    let state = AppState {
        embeddings,
        qdrant,
        apertus,
        research,
        knowledge: Arc::new(
            match sfs_product_assistant::knowledge::Knowledge::load(&config.knowledge_path) {
                Ok(knowledge) => {
                    tracing::info!(path = %config.knowledge_path.display(), "loaded product knowledge");
                    knowledge
                }
                Err(error) => {
                    tracing::warn!(%error, "no product knowledge; table selections disabled");
                    Default::default()
                }
            },
        ),
        cache: AnswerCache::new(),
        config: Arc::clone(&config),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/v1/ask", post(ask))
        .route("/api/v1/compare", post(compare))
        .route("/api/v1/files/{*path}", get(source_file))
        .route("/api/v1/research/check", post(research_check))
        .route(
            "/api/v1/research/pledges",
            get(research_pledges).post(research_pledge),
        )
        .route("/api/v1/research/proofs/{sha256}", get(research_proof))
        // Document audit by upload (src/audit.rs): audit, verify, demo funding
        .nest_service("/api/v1/audit", audit::router(Arc::clone(&config))?)
        .fallback_service(ServeDir::new(&config.web_dir).append_index_html_on_directories(true))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let address = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, web_dir = %config.web_dir.display(), "SFS Product Knowledge Assistant listening");
    axum::serve(listener, app).await?;
    Ok(())
}
