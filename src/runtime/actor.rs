//! Actor 主循环：指令 → 领域规则 → 落库 → 广播；到期 settle。
use super::handle::{Cmd, Event};
use crate::domain::{self, Auction, Transition};
use crate::store::Store;
use chrono::Utc;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};

pub async fn run(
    mut rx: mpsc::Receiver<Cmd>,
    store: Arc<dyn Store>,
    mut auction: Auction,
    events: broadcast::Sender<Event>,
) {
    let id = auction.id;
    tracing::info!(bidding = id.0, "actor up");

    // 终态场次（已结束）：仅响应 Snapshot 查询，无定时、无业务
    if auction.status == domain::AuctionStatus::Finished {
        while let Some(cmd) = rx.recv().await {
            if let Cmd::Snapshot { reply } = cmd {
                let _ = reply.send(auction.clone());
            }
        }
        tracing::info!(bidding = id.0, "terminal actor down");
        return;
    }

    loop {
        let wait = (auction.deadline() - Utc::now()).to_std().unwrap_or_default();
        let timer = tokio::time::sleep(wait);
        tokio::pin!(timer);
        tokio::select! {
            _ = &mut timer => {
                match domain::transition(auction.status, Transition::Close) {
                    Ok(st) => {
                        let settlement = domain::settle(&auction);
                        let (deal, res) = match &settlement {
                            domain::Settlement::Deal { .. } => (true, domain::BiddingResult::Success),
                            domain::Settlement::Passed => (false, domain::BiddingResult::Passed),
                        };
                        let _ = store.set_status(id, &st, Some(res), Some(&settlement)).await;
                        auction.status = st;
                        auction.result = Some(res);
                        let ev = match &settlement {
                            domain::Settlement::Deal { price, bid_number, transferee_id } => Event::Settle {
                                bidding_id: id.0, deal: true,
                                price: Some(*price),
                                bid_number: Some(bid_number.0.clone()),
                                transferee_id: Some(transferee_id.0),
                                result: "1".into(),
                            },
                            domain::Settlement::Passed => Event::Settle { bidding_id: id.0, deal: false, price: None, bid_number: None, transferee_id: None, result: "2".into() },
                        };
                        let _ = events.send(ev);
                        let _ = events.send(Event::State { bidding_id: id.0, status: "0".into(), status_zh: "已结束".into() });
                        tracing::info!(bidding = id.0, deal, "auction closed");
                        break;
                    }
                    Err(_) => { /* 非竞价中状态到期不处理（继续等待命令） */ }
                }
            }
            maybe = rx.recv() => match maybe {
                None => break,
                Some(Cmd::Offer { transferee, price, client_seq, reply }) => {
                    let now = Utc::now();
                    match domain::validate_offer(&auction, transferee, price, now, client_seq) {
                        Ok(offer) => {
                            if let Err(e) = store.offer(id, &offer).await {
                                let _ = reply.send(Err(domain::OfferError::NoSuchBidding));
                                tracing::error!(bidding = id.0, err = %e, "store offer failed");
                                continue;
                            }
                            auction.offers.push(offer.clone());
                            let deadline = auction.deadline();
                            let _ = reply.send(Ok(deadline));
                            let _ = events.send(Event::Offer {
                                bidding_id: id.0,
                                transferee_id: transferee.0,
                                bid_number: offer.bid_number.0.clone(),
                                price,
                                at: offer.at,
                                deadline,
                            });
                        }
                        Err(e) => { let _ = reply.send(Err(e)); }
                    }
                }
                Some(Cmd::Signup { transferee, priority, reply }) => {
                    if auction.signup_of(transferee).is_some() {
                        let _ = reply.send(Err("已报名".into()));
                        continue;
                    }
                    let seq = auction.signups.len() as u32 + 1;
                    let bid_number = domain::gen_paddle(seq);
                    let s = domain::Signup { transferee_id: transferee, bid_number: bid_number.clone(), priority, approved: true };
                    if let Err(e) = store.signup(id, &s).await {
                        let _ = reply.send(Err(format!("store: {e}")));
                        continue;
                    }
                    auction.signups.push(s);
                    let _ = events.send(Event::Signup { bidding_id: id.0, transferee_id: transferee.0, bid_number: bid_number.0.clone() });
                    let _ = reply.send(Ok(bid_number));
                }
                Some(Cmd::Terminate { reply }) => {
                    match domain::transition(auction.status, Transition::Terminate) {
                        Ok(st) => {
                            let res = domain::BiddingResult::Terminated;
                            let _ = store.set_status(id, &st, Some(res), None).await;
                            auction.status = st;
                            auction.result = Some(res);
                            let _ = events.send(Event::State { bidding_id: id.0, status: "0".into(), status_zh: "已结束".into() });
                            let _ = reply.send(Ok(()));
                            tracing::info!(bidding = id.0, "terminated");
                            break;
                        }
                        Err(e) => { let _ = reply.send(Err(e.to_string())); }
                    }
                }
                Some(Cmd::Snapshot { reply }) => { let _ = reply.send(auction.clone()); }
            },
        }
    }
    tracing::info!(bidding = id.0, "actor down");
}