//! 入口：store 选择 → DDL → 种子 → 引擎恢复 → axum。
use bidding_engine::api::router;
use bidding_engine::config::Config;
use bidding_engine::domain::*;
use bidding_engine::runtime::Engine;
use bidding_engine::store::memory::MemoryStore;
use bidding_engine::store::mysql::MySqlStore;
use bidding_engine::store::Store;
use chrono::Utc;
use rust_decimal::Decimal;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let cfg = Config::from_env();
    tracing::info!(?cfg, "bidding-engine starting");

    let store: Arc<dyn Store> = if cfg.no_database {
        let mem = Arc::new(MemoryStore::default());
        if cfg.seed_demo {
            seed_demo_memory(&mem).await;
        }
        mem
    } else {
        let url = cfg.database_url.clone().expect("DATABASE_URL required (or NO_DATABASE=1)");
        let my = Arc::new(MySqlStore::connect(&url).await.expect("mysql connect"));
        if cfg.enable_ddl {
            my.bootstrap_ddl().await.expect("ddl bootstrap");
        }
        if cfg.seed_demo {
            seed_demo_mysql(&my).await;
        }
        my
    };

    let engine = Arc::new(Engine::new(store));
    let n = engine.load_active().await;
    tracing::info!(restored = n, "active auctions restored");

    let app = router(engine);
    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await.expect("bind");
    tracing::info!(addr = %cfg.bind_addr, "listening (hall at /)");
    axum::serve(listener, app).await.expect("serve");
}

async fn seed_demo_memory(mem: &Arc<MemoryStore>) {
    let mk = |id: u64, status: AuctionStatus, reserve: i64, end_secs: i64| Auction {
        id: BiddingId(id),
        status,
        bidding_begin: Utc::now() - chrono::Duration::minutes(10),
        bidding_end: Utc::now() + chrono::Duration::seconds(end_secs),
        start_price: Decimal::from_i128_with_scale(100000, 2),
        increase: Decimal::from_i128_with_scale(5000, 2),
        reserve_price: Decimal::from_i128_with_scale(reserve as i128, 2),
        delay: DelaySeconds(30),
        offers: vec![],
        signups: vec![],
        result: None,
        transact_price: None,
        transact_bidnumber: None,
    };
    mem.seed(mk(1, AuctionStatus::Bidding, 120000, 1800));
    mem.seed(mk(2, AuctionStatus::Bidding, 90000, 600));
    mem.seed(mk(3, AuctionStatus::Announcing, 150000, 3600));
}

async fn seed_demo_mysql(my: &Arc<MySqlStore>) {
    let _ = sqlx::query(
        "INSERT INTO tb_bidding (id, project_id, status, bidding_begin, bidding_end, start_bidding_price, increase_price, reserve_price, delay_time) VALUES (1,'DEMO','2', NOW() - INTERVAL 10 MINUTE, NOW() + INTERVAL 30 MINUTE, 100000.00, 5000.00, 120000.00, '30') ON DUPLICATE KEY UPDATE status='2'",
    ).execute(&my.pool).await;
    tracing::info!("seeded demo bidding id=1");
}