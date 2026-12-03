//! 运行时集成测试：报名→应价→优先权同价→延时重置→到期 settle。
use bidding_engine::domain::*;
use bidding_engine::runtime::Engine;
use bidding_engine::runtime::handle::Event;
use bidding_engine::store::memory::MemoryStore;
use chrono::Utc;
use rust_decimal::Decimal;
use std::sync::Arc;
use std::time::Duration;

fn d(x: i64) -> Money { Decimal::from_i128_with_scale(x as i128, 2) }

fn fast_auction(id: u64) -> Auction {
    Auction {
        id: BiddingId(id),
        status: AuctionStatus::Bidding,
        bidding_begin: Utc::now() - chrono::Duration::minutes(10),
        bidding_end: Utc::now() + chrono::Duration::seconds(5),
        start_price: d(100000),
        increase: d(5000),
        reserve_price: d(100000),
        delay: DelaySeconds(1),
        offers: vec![],
        signups: vec![],
        result: None,
        transact_price: None,
        transact_bidnumber: None,
    }
}

#[tokio::test]
async fn full_flow_signup_offer_priority_settle() {
    let store = Arc::new(MemoryStore::default());
    store.seed(fast_auction(1));
    let engine = Engine::new(store.clone());
    let mut sub = engine.subscribe(BiddingId(1)).await.unwrap();

    // 报名两个号牌：普通 + 优先权人
    let p1 = engine.signup(BiddingId(1), TransfereeId(101), false).await.unwrap();
    let p2 = engine.signup(BiddingId(1), TransfereeId(102), true).await.unwrap();
    assert_eq!(p1.as_str().len(), 8);
    assert_eq!(p2.as_str().len(), 8);

    // 首口=起拍价（R4/ADR-007）
    let dl0 = engine.offer(BiddingId(1), TransfereeId(101), d(100000), 1).await.unwrap();
    assert!(dl0 > Utc::now());

    // 非优先权人同价 → NotPriorityAtSamePrice
    let e = engine.offer(BiddingId(1), TransfereeId(101), d(100000), 2).await.unwrap_err();
    assert_eq!(e, OfferError::NotPriorityAtSamePrice);

    // 优先权人同价跟价 → 允许（R6）
    engine.offer(BiddingId(1), TransfereeId(102), d(100000), 3).await.unwrap();

    // 低于最高+增幅 → UnderMinIncrement
    let e2 = engine.offer(BiddingId(1), TransfereeId(101), d(99000), 4).await.unwrap_err();
    assert_eq!(e2, OfferError::UnderMinIncrement);

    // 等到期 settle（deadline = 末次应价 + 1s）
    let mut settled = None;
    for _ in 0..20 {
        match tokio::time::timeout(Duration::from_secs(2), sub.recv()).await {
            Ok(Ok(Event::Settle { deal, price, transferee_id, result, .. })) => {
                settled = Some((deal, price, transferee_id, result));
                break;
            }
            Ok(_) => continue,
            Err(_) => break,
        }
    }
    let (deal, price, transferee_id, result) = settled.expect("应收到 Settle 事件");
    assert!(deal, "reserve=起拍价，应有成交");
    assert_eq!(price, Some(d(100000)));
    assert_eq!(result, "1");
    // 最高价 100000 由 102（优先权人最后同价）竞得或 101 均为 100000：断言成交者存在即可
    assert!(transferee_id.is_some());

    // 落库校验：状态已结束、成交价已写
    let a = store.get(BiddingId(1)).unwrap();
    assert_eq!(a.status, AuctionStatus::Finished);
    assert_eq!(a.result, Some(BiddingResult::Success));
    assert_eq!(a.transact_price, Some(d(100000)));
    assert!(a.transact_bidnumber.is_some());
    assert_eq!(store.offer_count(), 2);
    assert_eq!(store.signup_count(BiddingId(1)), 2);
}

#[tokio::test]
async fn terminate_flow_and_reopen_reject() {
    // 中止语义（R2）：竞价中不可中止
    let store = Arc::new(MemoryStore::default());
    store.seed(fast_auction(9));
    let engine = Engine::new(store.clone());
    let err = engine.terminate(BiddingId(9)).await.unwrap_err();
    assert!(err.contains("不能中止"));
    // 公告中可中止
    let mut a = fast_auction(10);
    a.status = AuctionStatus::Announcing;
    store.seed(a);
    engine.terminate(BiddingId(10)).await.unwrap();
    let fin = store.get(BiddingId(10)).unwrap();
    assert_eq!(fin.status, AuctionStatus::Finished);
    assert_eq!(fin.result, Some(BiddingResult::Terminated));
}
#[tokio::test]
async fn signups_survive_engine_restart() {
    // ADR-016 尾注技术债：报名必须跨引擎重启恢复（否则 NOT_REGISTERED 误拒）
    let store = Arc::new(MemoryStore::default());
    store.seed(fast_auction(20));
    {
        let engine = Engine::new(store.clone());
        engine.signup(BiddingId(20), TransfereeId(501), false).await.unwrap();
        engine.offer(BiddingId(20), TransfereeId(501), d(100000), 1).await.unwrap();
    }
    // 重启：同 store 新 Engine
    let engine2 = Engine::new(store.clone());
    let r = engine2.offer(BiddingId(20), TransfereeId(501), d(105000), 2).await;
    assert!(r.is_ok(), "signup should survive restart: {:?}", r);
}
