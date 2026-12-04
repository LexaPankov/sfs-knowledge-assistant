use std::{net::SocketAddr, sync::Arc};

use axum::{
    Router,
    routing::{get, post},
};
use sfs_product_assistant::{
    apertus::ApertusClient,
    api::{AppState, ask, compare, health, source_file},
    cache::AnswerCache,
    config::Config,
    embedding::EmbeddingEngine,
    qdrant::QdrantStore,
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
    let state = AppState {
        embeddings,
        qdrant,
        apertus: ApertusClient::new(&config)?,
        cache: AnswerCache::new(),
        config: Arc::clone(&config),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/v1/ask", post(ask))
        .route("/api/v1/compare", post(compare))
        .route("/api/v1/files/{*path}", get(source_file))
        .fallback_service(ServeDir::new(&config.web_dir).append_index_html_on_directories(true))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let address = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, web_dir = %config.web_dir.display(), "SFS Product Knowledge Assistant listening");
    axum::serve(listener, app).await?;
    Ok(())
}
