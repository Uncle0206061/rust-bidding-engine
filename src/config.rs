//! 配置。
use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: Option<String>,
    pub bind_addr: String,
    pub enable_ddl: bool,
    pub no_database: bool,
    pub seed_demo: bool,
}

impl Config {
    pub fn from_env() -> Self {
        let database_url = env::var("DATABASE_URL").ok().filter(|s| !s.is_empty());
        let no_database = env::var("NO_DATABASE").map(|v| v == "1").unwrap_or(false);
        Config {
            database_url,
            bind_addr: env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8090".into()),
            enable_ddl: env::var("ENABLE_DDL").map(|v| v != "0").unwrap_or(true),
            no_database,
            seed_demo: env::var("SEED_DEMO").map(|v| v == "1").unwrap_or(false),
        }
    }
}