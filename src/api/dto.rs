//! 契约 DTO（字段名对齐 Java 实体列名 camelCase）。
use crate::domain::{Auction, OfferError};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuctionView {
    pub bidding_id: u64,
    pub status: String,
    pub status_zh: String,
    pub bidding_begin: DateTime<Utc>,
    pub bidding_end: DateTime<Utc>,
    pub start_bidding_price: Decimal,
    pub increase_price: Decimal,
    pub reserve_price: Decimal,
    pub current_price: Decimal,
    pub min_next_price: Decimal,
    pub delay_time: u64,
    pub deadline: DateTime<Utc>,
    pub offers_count: usize,
    pub signups_count: usize,
    pub result: Option<String>,
    pub transact_price: Option<Decimal>,
    pub transact_bidnumber: Option<String>,
    pub offers: Vec<OfferView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferView {
    pub transferee_id: u64,
    pub bid_number: String,
    pub price: Decimal,
    pub at: DateTime<Utc>,
    pub client_seq: u64,
}

impl From<&Auction> for AuctionView {
    fn from(a: &Auction) -> Self {
        Self {
            bidding_id: a.id.0,
            status: a.status.code().into(),
            status_zh: a.status.zh().into(),
            bidding_begin: a.bidding_begin,
            bidding_end: a.bidding_end,
            start_bidding_price: a.start_price,
            increase_price: a.increase,
            reserve_price: a.reserve_price,
            current_price: a.current_price(),
            min_next_price: a.min_next_price(),
            delay_time: a.delay.0,
            deadline: a.deadline(),
            offers_count: a.offers.len(),
            signups_count: a.signups.len(),
            result: a.result.map(|r| r.code().into()),
            transact_price: a.transact_price,
            transact_bidnumber: a.transact_bidnumber.as_ref().map(|b| b.0.clone()),
            offers: a.offers.iter().map(|o| OfferView {
                transferee_id: o.transferee_id.0,
                bid_number: o.bid_number.0.clone(),
                price: o.price,
                at: o.at,
                client_seq: o.client_seq,
            }).collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignupReq {
    pub transferee_id: u64,
    #[serde(default)]
    pub priority: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferReq {
    pub transferee_id: u64,
    pub price: Decimal,
    #[serde(default)]
    pub client_seq: u64,
}

impl OfferError {
    pub fn code(&self) -> &'static str {
        match self {
            OfferError::NotOpen => "NOT_OPEN",
            OfferError::AlreadyClosed => "ALREADY_CLOSED",
            OfferError::Paused => "PAUSED",
            OfferError::NotRegistered => "NOT_REGISTERED",
            OfferError::UnderMinIncrement => "UNDER_MIN_INCREMENT",
            OfferError::NotPriorityAtSamePrice => "NOT_PRIORITY_AT_SAME_PRICE",
            OfferError::DuplicateSeq => "DUPLICATE_SEQ",
            OfferError::NoSuchBidding => "NO_SUCH_BIDDING",
        }
    }
}

#[derive(Serialize)]
pub struct ErrorBody { pub error: CodeMsg }

#[derive(Serialize)]
pub struct CodeMsg { pub code: String, pub message: String }

pub fn err_body(e: &OfferError) -> ErrorBody {
    ErrorBody { error: CodeMsg { code: e.code().to_string(), message: e.to_string() } }
}