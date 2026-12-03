//! Engine：场次 → Actor 会话表。
pub mod actor;
pub mod handle;

use crate::domain::{Auction, BidNumber, BiddingId, Money, OfferError, TransfereeId};
use crate::store::Store;
use handle::{AuctionHandle, Cmd, Event};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, oneshot, RwLock};

pub struct Engine {
    pub store: Arc<dyn Store>,
    handles: RwLock<HashMap<BiddingId, AuctionHandle>>,
}

impl Engine {
    pub fn new(store: Arc<dyn Store>) -> Self {
        Self { store, handles: RwLock::new(HashMap::new()) }
    }

    /// 启动恢复：装载全部竞价中场次
    pub async fn load_active(&self) -> usize {
        let list = self.store.load_active().await.unwrap_or_default();
        let n = list.len();
        for a in list { let _ = self.ensure(a.id).await; }
        n
    }

    /// 取或创建某场次 actor；死亡 actor 移除重建（终态场次以终态模式重启）
    pub async fn ensure(&self, id: BiddingId) -> Result<AuctionHandle, String> {
        {
            let m = self.handles.read().await;
            if let Some(h) = m.get(&id) {
                if !h.tx.is_closed() { return Ok(h.clone()); }
            }
        }
        self.handles.write().await.remove(&id);
        let mut auction = self.store.load(id).await.map_err(|e| e.to_string())?
            .ok_or_else(|| "竞价不存在".to_string())?;
        auction.offers = self.store.list_offers(id).await.unwrap_or_default();
        auction.signups = self.store.list_signups(id).await.unwrap_or_default();
        let (tx, rx) = mpsc::channel(64);
        let (ev, _) = broadcast::channel(256);
        let handle = AuctionHandle { tx, events: ev.clone(), bidding_id: id };
        {
            let mut m = self.handles.write().await;
            m.insert(id, handle.clone());
        }
        let store = self.store.clone();
        tokio::spawn(actor::run(rx, store, auction, ev));
        Ok(handle)
    }

    pub async fn offer(&self, id: BiddingId, transferee: TransfereeId, price: Money, client_seq: u64) -> Result<chrono::DateTime<chrono::Utc>, OfferError> {
        let h = self.ensure(id).await.map_err(|_| OfferError::NoSuchBidding)?;
        let (tx, rx) = oneshot::channel();
        h.tx.send(Cmd::Offer { transferee, price, client_seq, reply: tx }).await.map_err(|_| OfferError::NoSuchBidding)?;
        rx.await.map_err(|_| OfferError::NoSuchBidding)?
    }

    pub async fn signup(&self, id: BiddingId, transferee: TransfereeId, priority: bool) -> Result<BidNumber, String> {
        let h = self.ensure(id).await?;
        let (tx, rx) = oneshot::channel();
        h.tx.send(Cmd::Signup { transferee, priority, reply: tx }).await.map_err(|e| e.to_string())?;
        rx.await.map_err(|e| e.to_string())?
    }

    pub async fn terminate(&self, id: BiddingId) -> Result<(), String> {
        let h = self.ensure(id).await?;
        let (tx, rx) = oneshot::channel();
        h.tx.send(Cmd::Terminate { reply: tx }).await.map_err(|e| e.to_string())?;
        rx.await.map_err(|e| e.to_string())?
    }

    pub async fn snapshot(&self, id: BiddingId) -> Result<Auction, String> {
        let h = self.ensure(id).await?;
        let (tx, rx) = oneshot::channel();
        h.tx.send(Cmd::Snapshot { reply: tx }).await.map_err(|e| e.to_string())?;
        rx.await.map_err(|e| e.to_string())
    }

    pub async fn subscribe(&self, id: BiddingId) -> Result<broadcast::Receiver<Event>, String> {
        let h = self.ensure(id).await?;
        Ok(h.events.subscribe())
    }
}