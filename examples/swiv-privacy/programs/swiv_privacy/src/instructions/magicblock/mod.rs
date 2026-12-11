//! MagicBlock integration: delegating pools and bets to the private rollup and
//! returning them to L1.

pub mod batch_undelegate_bets;
pub mod close_bet_permission;
pub mod create_bet_permission;
pub mod delegate_bet;
pub mod delegate_pool;
pub mod undelegate;
pub mod undelegate_bet;
pub mod undelegate_pool;

pub use {
    batch_undelegate_bets::*, close_bet_permission::*, create_bet_permission::*, delegate_bet::*,
    delegate_pool::*, undelegate::*, undelegate_bet::*, undelegate_pool::*,
};
