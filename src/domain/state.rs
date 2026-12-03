//! 竞拍状态机（对齐 BiddingServiceImpl 的五值语义）。
use super::error::StateError;

/// 0已结束/1未开始/2竞价中/3公告中/4暂停
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AuctionStatus {
    Finished = 0,
    NotStarted = 1,
    Bidding = 2,
    Announcing = 3,
    Suspended = 4,
}

impl AuctionStatus {
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim() {
            "0" => Some(Self::Finished),
            "1" => Some(Self::NotStarted),
            "2" => Some(Self::Bidding),
            "3" => Some(Self::Announcing),
            "4" => Some(Self::Suspended),
            _ => None,
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Self::Finished => "0",
            Self::NotStarted => "1",
            Self::Bidding => "2",
            Self::Announcing => "3",
            Self::Suspended => "4",
        }
    }
    pub fn zh(&self) -> &'static str {
        match self {
            Self::Finished => "已结束",
            Self::NotStarted => "未开始",
            Self::Bidding => "竞价中",
            Self::Announcing => "公告中",
            Self::Suspended => "暂停",
        }
    }
    /// 竞价窗口内才接受应价
    pub fn accepts_offer(&self) -> bool {
        matches!(self, Self::Bidding)
    }
}

/// 竞价结果（biddingResults 列语义：1成功/2流拍/3终止）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum BiddingResult {
    Success = 1,
    Passed = 2,
    Terminated = 3,
}

impl BiddingResult {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Success => "1",
            Self::Passed => "2",
            Self::Terminated => "3",
        }
    }
}

/// 状态事件
pub enum Transition {
    Open,
    Terminate,
    Close,
}

use serde::{Deserialize, Serialize};

/// transition：仅允许合法迁移（对齐 Java termination 语义：0/2 不可再中止）
pub fn transition(cur: AuctionStatus, ev: Transition) -> Result<AuctionStatus, StateError> {
    use AuctionStatus::*; use Transition::*;
    match (cur, ev) {
        (NotStarted | Announcing, Open) => Ok(Bidding),
        (Announcing | Suspended | NotStarted, Terminate) => Ok(Finished),
        (Bidding, Close) => Ok(Finished),
        (Bidding, Terminate) => Err(StateError::Invalid("竞价中不能中止".into())),
        (Finished, _) => Err(StateError::Invalid("已结束".into())),
        _ => Err(StateError::Invalid("非法迁移".into())),
    }
}