//! 领域单测：状态机 / 应价规则 / 成交判定 / 号牌。
use bidding_engine::domain::*;
use chrono::{Duration, Utc};
use rust_decimal::Decimal;

fn d(x: i64) -> Money { Decimal::from_i128_with_scale(x as i128, 2) }

fn signup(id: TransfereeId, priority: bool) -> Signup {
    Signup { transferee_id: id, bid_number: BidNumber("ZZZZZ001".into()), priority, approved: true }
}

#[test]
fn state_transition_termination_semantics() {
    use AuctionStatus::*; use Transition::*;
    assert!(transition(Bidding, Terminate).is_err());
    assert!(transition(Finished, Terminate).is_err());
    assert!(transition(Finished, Close).is_err());
    assert_eq!(transition(Announcing, Terminate).unwrap(), Finished);
    assert_eq!(transition(Suspended, Terminate).unwrap(), Finished);
    assert_eq!(transition(NotStarted, Terminate).unwrap(), Finished);
    assert_eq!(transition(NotStarted, Open).unwrap(), Bidding);
    assert_eq!(transition(Announcing, Open).unwrap(), Bidding);
    assert_eq!(transition(Bidding, Close).unwrap(), Finished);
}

#[test]
fn status_codes_roundtrip() {
    for code in ["0", "1", "2", "3", "4"] {
        assert_eq!(AuctionStatus::from_code(code).unwrap().code(), code);
    }
    assert!(AuctionStatus::from_code("9").is_none());
    assert_eq!(AuctionStatus::from_code("2").unwrap().zh(), "竞价中");
}

#[test]
fn first_offer_at_start_price_allowed() {
    // R4/ADR-007：首口 == 起拍价 合法；< 起拍价 拒
    let mut a = auction_fixture(BiddingId(1));
    let t = TransfereeId(10);
    a.signups.push(signup(t, false));
    let now = Utc::now();
    assert_eq!(validate_offer(&a, t, d(95000), now, 1).unwrap_err(), OfferError::UnderMinIncrement);
    let o = validate_offer(&a, t, d(100000), now, 1).unwrap();
    assert_eq!(o.price, d(100000));
    a.offers.push(o);
    assert_eq!(validate_offer(&a, t, d(104999), now, 2).unwrap_err(), OfferError::UnderMinIncrement);
}

#[test]
fn offer_rules_basic() {
    let mut a = auction_fixture(BiddingId(2));
    let t = TransfereeId(11);
    a.signups.push(signup(t, false));
    let now = Utc::now();
    let o = validate_offer(&a, t, d(100000), now, 1).unwrap();
    a.offers.push(o);
    assert_eq!(validate_offer(&a, t, d(100000), now, 2).unwrap_err(), OfferError::NotPriorityAtSamePrice);
    assert_eq!(validate_offer(&a, t, d(110000), now, 1).unwrap_err(), OfferError::DuplicateSeq);
}

#[test]
fn offer_rules_window_and_registration() {
    let mut a = auction_fixture(BiddingId(3));
    let t = TransfereeId(20);
    let now = Utc::now();
    assert_eq!(validate_offer(&a, t, d(100000), now, 1).unwrap_err(), OfferError::NotRegistered);
    a.signups.push(signup(t, false));
    let before = a.bidding_begin - Duration::seconds(1);
    assert_eq!(validate_offer(&a, t, d(100000), before, 1).unwrap_err(), OfferError::NotOpen);
    a.status = AuctionStatus::Finished;
    assert_eq!(validate_offer(&a, t, d(100000), now, 1).unwrap_err(), OfferError::AlreadyClosed);
    a.status = AuctionStatus::Suspended;
    assert_eq!(validate_offer(&a, t, d(100000), now, 1).unwrap_err(), OfferError::Paused);
}

#[test]
fn priority_paddle_same_price_allowed() {
    let mut a = auction_fixture(BiddingId(4));
    let p = TransfereeId(30);
    a.signups.push(signup(p, true));
    let now = Utc::now();
    let o = validate_offer(&a, p, d(100000), now, 1).unwrap();
    a.offers.push(o);
    let r = validate_offer(&a, p, d(100000), now, 2);
    assert!(r.is_ok(), "priority should re-bid at same price: {:?}", r);
}

#[test]
fn deadline_extension_on_offer() {
    let mut a = auction_fixture(BiddingId(5));
    let t = TransfereeId(40);
    a.signups.push(signup(t, false));
    let base = a.deadline();
    let now = Utc::now();
    let o = validate_offer(&a, t, d(100000), now, 1).unwrap();
    a.offers.push(o);
    let extended = a.deadline();
    assert_eq!(extended, now + Duration::seconds(a.delay.0 as i64));
    assert!(extended < base);
}

#[test]
fn settle_rules() {
    let mut a = auction_fixture(BiddingId(6));
    assert_eq!(settle(&a), Settlement::Passed);
    let t = TransfereeId(50);
    a.signups.push(signup(t, false));
    a.offers.push(validate_offer(&a, t, d(100000), Utc::now(), 1).unwrap());
    a.offers.push(validate_offer(&a, t, d(105000), Utc::now(), 2).unwrap());
    assert_eq!(settle(&a), Settlement::Passed);
    a.offers.push(validate_offer(&a, t, d(120000), Utc::now(), 3).unwrap());
    match settle(&a) {
        Settlement::Deal { price, transferee_id, .. } => {
            assert_eq!(price, d(120000));
            assert_eq!(transferee_id, t);
        }
        _ => panic!("expected deal at reserve"),
    }
}

#[test]
fn paddle_format() {
    let p = gen_paddle(7);
    assert_eq!(p.as_str().len(), 8);
    assert!(p.as_str().ends_with("007"));
    assert!(p.as_str()[..5].chars().all(|c| c.is_ascii_uppercase()));
    let p2 = gen_paddle(1000);
    assert!(p2.as_str().ends_with("000"));
}