//! Light server for the document audit only (no Qdrant or embedding server needed).
//! Serves /api/v1/audit and the web UI. The SFS assistant needs the main binary.
//!
//!     cargo run --release --bin audit_server
use std::{net::SocketAddr, sync::Arc};

use axum::{Json, Router, routing::get};
use serde_json::json;
use sfs_product_assistant::{audit, config::Config};
use tower_http::{services::ServeDir, trace::TraceLayer};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().init();
    let config = Arc::new(Config::from_env()?);
    let web_dir = std::env::var("WEB_DIR").unwrap_or_else(|_| "apps/web/dist".to_string());
    let app = Router::new()
        .route(
            "/health",
            get(|| async { Json(json!({"status": "ok", "service": "document-audit"})) }),
        )
        .nest_service("/api/v1/audit", audit::router(Arc::clone(&config))?)
        .fallback_service(ServeDir::new(&web_dir).append_index_html_on_directories(true))
        .layer(TraceLayer::new_for_http());
    let address = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!(%address, "document audit listening");
    axum::serve(tokio::net::TcpListener::bind(address).await?, app).await?;
    Ok(())
}
