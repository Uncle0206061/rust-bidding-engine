//! Actor 指令与事件帧。
use crate::domain::{BidNumber, BiddingId, Money, OfferError, TransfereeId};
use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, oneshot};

pub enum Cmd {
    Offer {
        transferee: TransfereeId,
        price: Money,
        client_seq: u64,
        reply: oneshot::Sender<Result<DateTime<Utc>, OfferError>>,
    },
    Signup {
        transferee: TransfereeId,
        priority: bool,
        reply: oneshot::Sender<Result<BidNumber, String>>,
    },
    Terminate {
        reply: oneshot::Sender<Result<(), String>>,
    },
    Snapshot {
        reply: oneshot::Sender<crate::domain::Auction>,
    },
}

/// 广播事件（WS 帧 payload；variant 字段 camelCase 对齐页面契约）
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    #[serde(rename_all = "camelCase")]
    Signup { bidding_id: u64, transferee_id: u64, bid_number: String },
    #[serde(rename_all = "camelCase")]
    Offer { bidding_id: u64, transferee_id: u64, bid_number: String, price: Money, at: DateTime<Utc>, deadline: DateTime<Utc> },
    #[serde(rename_all = "camelCase")]
    State { bidding_id: u64, status: String, status_zh: String },
    #[serde(rename_all = "camelCase")]
    Settle { bidding_id: u64, deal: bool, price: Option<Money>, bid_number: Option<String>, transferee_id: Option<u64>, result: String },
}

pub struct AuctionHandle {
    pub tx: mpsc::Sender<Cmd>,
    pub events: broadcast::Sender<Event>,
    pub bidding_id: BiddingId,
}

impl Clone for AuctionHandle {
    fn clone(&self) -> Self {
        Self { tx: self.tx.clone(), events: self.events.clone(), bidding_id: self.bidding_id }
    }
}