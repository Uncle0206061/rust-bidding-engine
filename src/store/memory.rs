//! 内存实现（NO_DATABASE 模式 / 测试）。
use super::anyhow_like::Result;
use super::Store;
use crate::domain::{AcceptedOffer, Auction, AuctionStatus, BiddingId, BiddingResult, Settlement, Signup};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct MemoryStore {
    auctions: Mutex<HashMap<BiddingId, Auction>>,
    offers: Mutex<Vec<(BiddingId, AcceptedOffer)>>,
    signups: Mutex<Vec<(BiddingId, Signup)>>,
}

impl MemoryStore {
    pub fn seed(&self, a: Auction) {
        self.auctions.lock().unwrap().insert(a.id, a);
    }
    pub fn get(&self, id: BiddingId) -> Option<Auction> {
        self.auctions.lock().unwrap().get(&id).cloned()
    }
    pub fn offer_count(&self) -> usize {
        self.offers.lock().unwrap().len()
    }
    pub fn signup_count(&self, id: BiddingId) -> usize {
        self.signups.lock().unwrap().iter().filter(|(b, _)| *b == id).count()
    }
}

#[async_trait]
impl Store for MemoryStore {
    async fn load(&self, id: BiddingId) -> Result<Option<Auction>> {
        Ok(self.auctions.lock().unwrap().get(&id).cloned())
    }
    async fn load_active(&self) -> Result<Vec<Auction>> {
        Ok(self.auctions.lock().unwrap().values().filter(|a| a.status == AuctionStatus::Bidding).cloned().collect())
    }
    async fn list_signups(&self, id: BiddingId) -> Result<Vec<Signup>> {
        Ok(self.signups.lock().unwrap().iter().filter(|(b, _)| *b == id).map(|(_, s)| s.clone()).collect())
    }
    async fn list_offers(&self, id: BiddingId) -> Result<Vec<AcceptedOffer>> {
        Ok(self.offers.lock().unwrap().iter().filter(|(b, _)| *b == id).map(|(_, o)| o.clone()).collect())
    }
    async fn signup(&self, bidding: BiddingId, s: &Signup) -> Result<()> {
        self.signups.lock().unwrap().push((bidding, s.clone()));
        Ok(())
    }
    async fn offer(&self, bidding: BiddingId, offer: &AcceptedOffer) -> Result<()> {
        self.offers.lock().unwrap().push((bidding, offer.clone()));
        Ok(())
    }
    async fn set_status(&self, bidding: BiddingId, status: &AuctionStatus, result: Option<BiddingResult>, settlement: Option<&Settlement>) -> Result<()> {
        let mut m = self.auctions.lock().unwrap();
        if let Some(a) = m.get_mut(&bidding) {
            a.status = *status;
            a.result = result;
            if let Some(Settlement::Deal { price, bid_number, .. }) = settlement {
                a.transact_price = Some(*price);
                a.transact_bidnumber = Some(bid_number.clone());
            }
        }
        Ok(())
    }
}