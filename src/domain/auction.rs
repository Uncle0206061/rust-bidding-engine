//! Auction 聚合根：一场竞价的全部状态。
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;

use super::{AuctionStatus, BidNumber, BiddingId, BiddingResult, DelaySeconds, Money, TransfereeId};

#[derive(Debug, Clone)]
pub struct AcceptedOffer {
    pub transferee_id: TransfereeId,
    pub bid_number: BidNumber,
    pub price: Money,
    pub at: DateTime<Utc>,
    pub client_seq: u64,
}

#[derive(Debug, Clone)]
pub struct Signup {
    pub transferee_id: TransfereeId,
    pub bid_number: BidNumber,
    pub priority: bool,
    pub approved: bool,
}

#[derive(Debug, Clone)]
pub struct Auction {
    pub id: BiddingId,
    pub status: AuctionStatus,
    pub bidding_begin: DateTime<Utc>,
    pub bidding_end: DateTime<Utc>,
    pub start_price: Money,
    pub increase: Money,
    pub reserve_price: Money,
    pub delay: DelaySeconds,
    pub offers: Vec<AcceptedOffer>,
    pub signups: Vec<Signup>,
    pub result: Option<BiddingResult>,
    pub transact_price: Option<Money>,
    pub transact_bidnumber: Option<BidNumber>,
}

impl Auction {
    pub fn highest(&self) -> Option<&AcceptedOffer> {
        self.offers.iter().max_by(|a, b| a.price.cmp(&b.price))
    }
    pub fn current_price(&self) -> Money {
        self.highest().map(|o| o.price).unwrap_or(self.start_price)
    }
    /// 最低可应价：首口=起拍价（ADR-007）；后续=当前最高+增幅
    pub fn min_next_price(&self) -> Money {
        match self.highest() {
            None => self.start_price,
            Some(_) => self.current_price() + self.increase,
        }
    }
    pub fn deadline(&self) -> DateTime<Utc> {
        match self.highest() {
            Some(o) => o.at + chrono::Duration::seconds(self.delay.0 as i64),
            None => self.bidding_end,
        }
    }
    pub fn signup_of(&self, t: TransfereeId) -> Option<&Signup> {
        self.signups.iter().find(|s| s.transferee_id == t)
    }
}

#[derive(Debug, PartialEq)]
pub enum Settlement {
    Deal { price: Money, bid_number: BidNumber, transferee_id: TransfereeId },
    Passed,
}

pub fn settle(auction: &Auction) -> Settlement {
    match auction.highest() {
        Some(o) if o.price >= auction.reserve_price => Settlement::Deal {
            price: o.price,
            bid_number: o.bid_number.clone(),
            transferee_id: o.transferee_id,
        },
        _ => Settlement::Passed,
    }
}

#[allow(dead_code)]
pub fn auction_fixture(id: BiddingId) -> Auction {
    Auction {
        id,
        status: AuctionStatus::Bidding,
        bidding_begin: Utc::now() - chrono::Duration::minutes(10),
        bidding_end: Utc::now() + chrono::Duration::minutes(30),
        start_price: Decimal::from_i128_with_scale(100000, 2),
        increase: Decimal::from_i128_with_scale(5000, 2),
        reserve_price: Decimal::from_i128_with_scale(120000, 2),
        delay: DelaySeconds(30),
        offers: vec![],
        signups: vec![],
        result: None,
        transact_price: None,
        transact_bidnumber: None,
    }
}