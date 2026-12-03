//! 领域错误。
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum OfferError {
    #[error("竞价未开始")]
    NotOpen,
    #[error("竞价已结束")]
    AlreadyClosed,
    #[error("竞价暂停")]
    Paused,
    #[error("未报名/未通过审核")]
    NotRegistered,
    #[error("低于最低应价（当前价+增幅）")]
    UnderMinIncrement,
    #[error("非优先权人不能以相同价格跟价")]
    NotPriorityAtSamePrice,
    #[error("客户端序号重复")]
    DuplicateSeq,
    #[error("竞价不存在")]
    NoSuchBidding,
}

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("非法状态迁移: {0}")]
    Invalid(String),
}