use axum::{
    routing::get,
    Router,
    Json,
    extract::State,
};
use serde_json::json;
use std::sync::Arc;
use parking_lot::Mutex as ParkingMutex;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use crate::metrics::Metrics;
use crate::executor::Position;

type SharedMetrics = Arc<ParkingMutex<Metrics>>;
type SharedPositions = Arc<RwLock<Vec<Position>>>;

#[derive(Clone)]
struct AppState {
    metrics: SharedMetrics,
    positions: SharedPositions,
}

pub async fn start_api_server(
    port: u16,
    metrics: SharedMetrics,
    positions: SharedPositions,
) {
    let state = AppState { metrics, positions };

    let app = Router::new()
        .route("/health", get(health))
        .route("/metrics", get(get_metrics))
        .route("/positions", get(get_positions))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();

    axum::serve(listener, app).await.unwrap();
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "healthy",
        "timestamp": chrono::Utc::now().timestamp()
    }))
}

async fn get_metrics(State(state): State<AppState>) -> Json<serde_json::Value> {
    let metrics = state.metrics.lock();

    Json(json!({
        "total_trades": metrics.total_trades,
        "winning_trades": metrics.winning_trades,
        "losing_trades": metrics.losing_trades,
        "failed_trades": metrics.failed_trades,
        "win_rate": metrics.win_rate(),
        "total_profit": metrics.total_profit,
        "total_loss": metrics.total_loss,
        "net_pnl": metrics.net_pnl(),
    }))
}

async fn get_positions(State(state): State<AppState>) -> Json<Vec<Position>> {
    let positions = state.positions.read().await;
    Json(positions.clone())
}
