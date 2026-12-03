//! MySQL 实现（sqlx，动态查询串，编译无需连库）。
use super::anyhow_like::Result;
use super::Store;
use crate::domain::{AcceptedOffer, Auction, AuctionStatus, BidNumber, BiddingId, BiddingResult, DelaySeconds, Settlement, Signup};
use async_trait::async_trait;
use chrono::NaiveDateTime;
use rust_decimal::Decimal;
use sqlx::mysql::MySqlPoolOptions;
use sqlx::Row;

pub struct MySqlStore {
    pub pool: sqlx::MySqlPool,
}

impl MySqlStore {
    pub async fn connect(url: &str) -> Result<Self> {
        // ADR-017 代码级固化：会话时区强制 UTC（引擎按 UTC 语义处理 DATETIME）
        let pool = MySqlPoolOptions::new()
            .max_connections(8)
            .after_connect(|conn, _meta| Box::pin(async move {
                sqlx::query("SET time_zone = '+00:00'").execute(&mut *conn).await?;
                Ok(())
            }))
            .connect(url).await?;
        Ok(Self { pool })
    }

    pub async fn bootstrap_ddl(&self) -> Result<()> {
        let sql = include_str!("../../schema.sql");
        for stmt in sql.split(';') {
            let s = stmt.trim();
            if s.is_empty() { continue; }
            // 跳过纯注释头
            let body = s.lines().filter(|l| !l.trim_start().starts_with("--")).collect::<Vec<_>>().join(" ");
            if body.trim().is_empty() { continue; }
            sqlx::query(&body).execute(&self.pool).await?;
        }
        Ok(())
    }

    fn row_to_auction(row: &sqlx::mysql::MySqlRow) -> Result<Auction> {
        let id: i64 = row.try_get("id")?;
        let status_code: String = row.try_get::<Option<String>, _>("status")?.unwrap_or_else(|| "1".into());
        let delay: String = row.try_get::<Option<String>, _>("delay_time")?.unwrap_or_else(|| "30".into());
        let begin: NaiveDateTime = row.try_get("bidding_begin")?;
        let end: NaiveDateTime = row.try_get("bidding_end")?;
        let start_price: Option<Decimal> = row.try_get("start_bidding_price").ok();
        let increase: Option<Decimal> = row.try_get("increase_price").ok();
        let reserve: Option<Decimal> = row.try_get("reserve_price").ok();
        let transact_price: Option<Decimal> = row.try_get("transact_price").ok();
        let transact_bidnumber: Option<String> = row.try_get("transact_bidnumber").ok();
        Ok(Auction {
            id: BiddingId(id as u64),
            status: AuctionStatus::from_code(&status_code).unwrap_or(AuctionStatus::NotStarted),
            bidding_begin: begin.and_utc(),
            bidding_end: end.and_utc(),
            start_price: start_price.unwrap_or_default(),
            increase: increase.unwrap_or_default(),
            reserve_price: reserve.unwrap_or_default(),
            delay: DelaySeconds(delay.trim().parse().unwrap_or(30)),
            offers: vec![],
            signups: vec![],
            result: None,
            transact_price,
            transact_bidnumber: transact_bidnumber.map(BidNumber),
        })
    }
}

#[async_trait]
impl Store for MySqlStore {
    async fn load(&self, id: BiddingId) -> Result<Option<Auction>> {
        let row = sqlx::query("SELECT * FROM tb_bidding WHERE id = ?")
            .bind(id.0 as i64)
            .fetch_optional(&self.pool).await?;
        match row {
            Some(r) => Ok(Some(Self::row_to_auction(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_signups(&self, id: BiddingId) -> Result<Vec<Signup>> {
        let rows = sqlx::query("SELECT transferee_id, bid_number, bid_priority, approver_stauts FROM tb_bidding_transferee WHERE bidding_id = ? AND del_flag = 0")
            .bind(id.0 as i64)
            .fetch_all(&self.pool).await?;
        let mut out = Vec::new();
        for r in rows {
            let tid: i64 = r.try_get("transferee_id")?;
            let bn: String = r.try_get("bid_number")?;
            let prio: i64 = r.try_get::<Option<i64>, _>("bid_priority")?.unwrap_or(0);
            let st: Option<String> = r.try_get("approver_stauts")?;
            out.push(Signup {
                transferee_id: crate::domain::TransfereeId(tid as u64),
                bid_number: crate::domain::BidNumber(bn),
                priority: prio != 0,
                approved: st.map(|s| s == "1").unwrap_or(true),
            });
        }
        Ok(out)
    }
    async fn list_offers(&self, id: BiddingId) -> Result<Vec<AcceptedOffer>> {
        let rows = sqlx::query("SELECT transferee_id, bid_number, price, offer_time, client_seq FROM tb_bidding_offer WHERE bidding_id = ? ORDER BY id")
            .bind(id.0 as i64)
            .fetch_all(&self.pool).await?;
        let mut out = Vec::new();
        for r in rows {
            let tid: i64 = r.try_get("transferee_id")?;
            let bn: String = r.try_get("bid_number")?;
            let price: Decimal = r.try_get("price")?;
            let t: NaiveDateTime = r.try_get("offer_time")?;
            let seq: i64 = r.try_get("client_seq")?;
            out.push(AcceptedOffer { transferee_id: crate::domain::TransfereeId(tid as u64), bid_number: crate::domain::BidNumber(bn), price, at: t.and_utc(), client_seq: seq as u64 });
        }
        Ok(out)
    }
    async fn load_active(&self) -> Result<Vec<Auction>> {
        let rows = sqlx::query("SELECT * FROM tb_bidding WHERE status = '2'").fetch_all(&self.pool).await?;
        rows.iter().map(Self::row_to_auction).collect()
    }

    async fn signup(&self, bidding: BiddingId, s: &Signup) -> Result<()> {
        let next_id: i64 = sqlx::query("SELECT COALESCE(MAX(id),0)+1 AS n FROM tb_bidding_transferee")
            .fetch_one(&self.pool).await?
            .try_get("n")?;
        sqlx::query(
            "INSERT INTO tb_bidding_transferee (id, bidding_id, transferee_id, bid_number, bid_priority, del_flag, approver_stauts) VALUES (?,?,?,?,?,0,'1')",
        )
        .bind(next_id)
        .bind(bidding.0 as i64)
        .bind(s.transferee_id.0 as i64)
        .bind(&s.bid_number.0)
        .bind(if s.priority { 1 } else { 0 })
        .execute(&self.pool).await?;
        Ok(())
    }

    async fn offer(&self, bidding: BiddingId, o: &AcceptedOffer) -> Result<()> {
        sqlx::query(
            "INSERT INTO tb_bidding_offer (bidding_id, transferee_id, bid_number, price, offer_time, client_seq) VALUES (?,?,?,?,?,?)",
        )
        .bind(bidding.0 as i64)
        .bind(o.transferee_id.0 as i64)
        .bind(&o.bid_number.0)
        .bind(o.price)
        .bind(o.at.naive_utc())
        .bind(o.client_seq as i64)
        .execute(&self.pool).await?;
        Ok(())
    }

    async fn set_status(&self, bidding: BiddingId, status: &AuctionStatus, result: Option<BiddingResult>, settlement: Option<&Settlement>) -> Result<()> {
        let res_code: Option<&str> = result.map(|r| r.code());
        let (price, bidno): (Option<Decimal>, Option<String>) = match settlement {
            Some(Settlement::Deal { price, bid_number, .. }) => (Some(*price), Some(bid_number.0.clone())),
            _ => (None, None),
        };
        sqlx::query(
            "UPDATE tb_bidding SET status=?, bidding_results=?, transact_price=?, transact_bidnumber=?, update_date=NOW() WHERE id=?",
        )
        .bind(status.code())
        .bind(res_code)
        .bind(price)
        .bind(bidno)
        .bind(bidding.0 as i64)
        .execute(&self.pool).await?;
        Ok(())
    }
}