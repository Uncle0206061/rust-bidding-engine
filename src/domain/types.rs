//! 领域类型：ID、号牌、金额。
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BiddingId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransfereeId(pub u64);

/// 竞买号牌（Java 规则：5 位随机大写字母 + 3 位序号）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BidNumber(pub String);

impl BidNumber {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 金额（对齐 Java BigDecimal；禁 f64）
pub type Money = Decimal;

/// 应价时长（秒）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DelaySeconds(pub u64);