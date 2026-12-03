//! WebSocket 竞价大厅。
use super::dto::AuctionView;
use super::AppState;
use crate::domain::{BiddingId, TransfereeId};
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use futures::stream::StreamExt;
use serde::Deserialize;
use std::sync::Arc;

pub fn routes() -> axum::Router<Arc<crate::runtime::Engine>> {
    axum::Router::new().route("/ws/:id", axum::routing::get(upgrade))
}

async fn upgrade(State(engine): AppState, Path(id): Path<u64>, ws: WebSocketUpgrade) -> axum::response::Response {
    ws.on_upgrade(move |socket| handle(engine, id, socket))
}

#[derive(Deserialize)]
struct WsIn {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    transferee_id: u64,
    #[serde(default)]
    price: Option<rust_decimal::Decimal>,
    #[serde(default)]
    client_seq: u64,
}

async fn handle(engine: Arc<crate::runtime::Engine>, id: u64, mut socket: WebSocket) {
    let bid = BiddingId(id);
    let mut rx = match engine.subscribe(bid).await {
        Ok(r) => r,
        Err(_) => {
            let _ = socket.send(Message::Text(serde_json::json!({"type":"error","code":"NO_SUCH_BIDDING"}).to_string())).await;
            return;
        },
    };
    if let Ok(a) = engine.snapshot(bid).await {
        let view = AuctionView::from(&a);
        if let Ok(s) = serde_json::to_string(&view) {
            let _ = socket.send(Message::Text(s)).await;
        }
    }
    loop {
        tokio::select! {
            ev = rx.recv() => match ev {
                Ok(e) => {
                    let frame = serde_json::to_value(&e).unwrap();
                    if socket.send(Message::Text(frame.to_string())).await.is_err() { break; }
                }
                Err(_) => break,
            },
            msg = socket.next() => match msg {
                Some(Ok(Message::Text(t))) => {
                    let inn: WsIn = match serde_json::from_str(&t) {
                        Ok(v) => v,
                        Err(_) => {
                            let _ = socket.send(Message::Text(serde_json::json!({"type":"error","code":"BAD_FRAME"}).to_string())).await;
                            continue;
                        },
                    };
                    if inn.kind == "offer" {
                        if let Some(price) = inn.price {
                            if let Err(e) = engine.offer(bid, TransfereeId(inn.transferee_id), price, inn.client_seq).await {
                                let _ = socket.send(Message::Text(serde_json::json!({
                                    "type":"error","code": e.code(),"message": e.to_string(),
                                }).to_string())).await;
                            }
                        }
                    }
                }
                Some(Ok(_)) => {},
                _ => break,
            },
        }
    }
}