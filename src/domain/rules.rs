//! 应价规则（validate_offer）。
use chrono::{DateTime, Utc};

use super::{AcceptedOffer, Auction, Money, OfferError, TransfereeId};

pub fn validate_offer(
    auction: &Auction,
    transferee: TransfereeId,
    price: Money,
    at: DateTime<Utc>,
    client_seq: u64,
) -> Result<AcceptedOffer, OfferError> {
    if !auction.status.accepts_offer() {
        return Err(match auction.status {
            super::AuctionStatus::Finished => OfferError::AlreadyClosed,
            super::AuctionStatus::Suspended => OfferError::Paused,
            _ => OfferError::NotOpen,
        });
    }
    let signup = auction.signup_of(transferee).ok_or(OfferError::NotRegistered)?;
    if !signup.approved {
        return Err(OfferError::NotRegistered);
    }
    if at < auction.bidding_begin || at > auction.deadline() {
        return Err(OfferError::NotOpen);
    }
    if auction.offers.iter().any(|o| o.client_seq == client_seq) {
        return Err(OfferError::DuplicateSeq);
    }
    let is_same_price_follow = auction.highest().map(|h| price == h.price).unwrap_or(false);
    if is_same_price_follow {
        // 同价跟价：仅优先权人（R6）；跳过最低价检查
        if !signup.priority {
            return Err(OfferError::NotPriorityAtSamePrice);
        }
    } else if price < auction.min_next_price() {
        // 首口=起拍价；后续=最高+增幅（R4/R5，ADR-007）
        return Err(OfferError::UnderMinIncrement);
    }
    Ok(AcceptedOffer {
        transferee_id: transferee,
        bid_number: signup.bid_number.clone(),
        price,
        at,
        client_seq,
    })
}