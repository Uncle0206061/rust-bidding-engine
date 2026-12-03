pub mod auction;
pub mod error;
pub mod paddle;
pub mod rules;
pub mod state;
pub mod types;

pub use auction::{auction_fixture, settle, AcceptedOffer, Auction, Settlement, Signup};
pub use error::{OfferError, StateError};
pub use paddle::gen_paddle;
pub use rules::validate_offer;
pub use state::{transition, AuctionStatus, BiddingResult, Transition};
pub use types::{BidNumber, BiddingId, DelaySeconds, Money, TransfereeId};
