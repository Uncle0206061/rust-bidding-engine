//! REST 端点。
use super::dto::{err_body, AuctionView, OfferReq, SignupReq};
use super::AppState;
use crate::domain::{BiddingId, TransfereeId};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::json;
use std::sync::Arc;

pub fn routes() -> axum::Router<Arc<crate::runtime::Engine>> {
    axum::Router::new()
        .route("/api/biddings/:id", axum::routing::get(view))
        .route("/api/biddings/:id/signup", axum::routing::post(signup))
        .route("/api/biddings/:id/offer", axum::routing::post(offer))
        .route("/api/biddings/:id/terminate", axum::routing::post(terminate))
        .route("/api/biddings/:id/offers", axum::routing::get(offers_list))
}

async fn view(State(engine): AppState, Path(id): Path<u64>) -> Result<Json<AuctionView>, StatusCode> {
    match engine.snapshot(BiddingId(id)).await {
        Ok(a) => Ok(Json(AuctionView::from(&a))),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

async fn offers_list(State(engine): AppState, Path(id): Path<u64>) -> Result<Json<serde_json::Value>, StatusCode> {
    match engine.snapshot(BiddingId(id)).await {
        Ok(a) => {
            let offers: Vec<serde_json::Value> = a.offers.iter().map(|o| json!({
                "transfereeId": o.transferee_id.0,
                "bidNumber": o.bid_number.0,
                "price": o.price,
                "at": o.at,
                "clientSeq": o.client_seq,
            })).collect();
            Ok(Json(json!({ "biddingId": id, "offers": offers })))
        }
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

async fn signup(State(engine): AppState, Path(id): Path<u64>, Json(req): Json<SignupReq>) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match engine.signup(BiddingId(id), TransfereeId(req.transferee_id), req.priority).await {
        Ok(p) => Ok(Json(json!({ "bidNumber": p.0 }))),
        Err(e) => Err((StatusCode::CONFLICT, Json(json!({ "error": e })))),
    }
}

async fn offer(State(engine): AppState, Path(id): Path<u64>, Json(req): Json<OfferReq>) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match engine.offer(BiddingId(id), TransfereeId(req.transferee_id), req.price, req.client_seq).await {
        Ok(deadline) => Ok(Json(json!({ "accepted": true, "deadline": deadline }))),
        Err(e) => {
            let status = if matches!(e, crate::domain::OfferError::NoSuchBidding) { StatusCode::NOT_FOUND } else { StatusCode::BAD_REQUEST };
            let b = err_body(&e);
            Err((status, Json(serde_json::to_value(b).unwrap())))
        }
    }
}

async fn terminate(State(engine): AppState, Path(id): Path<u64>) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match engine.terminate(BiddingId(id)).await {
        Ok(_) => Ok(Json(json!({ "terminated": true }))),
        Err(e) => {
            let status = if e.contains("不存在") { StatusCode::NOT_FOUND } else { StatusCode::CONFLICT };
            Err((status, Json(json!({ "error": e }))))
        }
    }
}