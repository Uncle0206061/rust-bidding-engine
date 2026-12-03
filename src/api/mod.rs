pub mod dto;
pub mod rest;
pub mod ws;

use std::sync::Arc;
use tower_http::cors::CorsLayer;

pub type AppState = axum::extract::State<Arc<crate::runtime::Engine>>;

pub fn router(engine: Arc<crate::runtime::Engine>) -> axum::Router {
    let hall = axum::routing::get(serve_hall);
    axum::Router::new()
        .route("/", hall)
        .route("/healthz", axum::routing::get(|| async { "ok" }))
        .merge(rest::routes())
        .merge(ws::routes())
        .layer(CorsLayer::permissive())
        .with_state(engine)
}

async fn serve_hall() -> axum::response::Html<&'static str> {
    axum::response::Html(include_str!("../../static/hall.html"))
}