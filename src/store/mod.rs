pub mod memory;
pub mod mysql;

use crate::domain::{AcceptedOffer, Auction, BidNumber, BiddingId, BiddingResult, Settlement, Signup, TransfereeId};
use async_trait::async_trait;

pub mod anyhow_like {
    pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
}
use anyhow_like::Result;

#[async_trait]
pub trait Store: Send + Sync + 'static {
    async fn load(&self, id: BiddingId) -> Result<Option<Auction>>;
    async fn load_active(&self) -> Result<Vec<Auction>>;
    async fn list_offers(&self, id: BiddingId) -> Result<Vec<AcceptedOffer>>;
    async fn list_signups(&self, id: BiddingId) -> Result<Vec<Signup>>;
    async fn signup(&self, bidding: BiddingId, s: &Signup) -> Result<()>;
    async fn offer(&self, bidding: BiddingId, offer: &AcceptedOffer) -> Result<()>;
    async fn set_status(&self, bidding: BiddingId, status: &AuctionStatus, result: Option<BiddingResult>, settlement: Option<&Settlement>) -> Result<()>;
}

#[allow(dead_code)]
pub fn next_paddle(seq: u32) -> BidNumber { crate::domain::gen_paddle(seq) }

use crate::domain::AuctionStatus;
#[allow(dead_code)]
pub fn demo_transferee(n: u64) -> TransfereeId { TransfereeId(n) }