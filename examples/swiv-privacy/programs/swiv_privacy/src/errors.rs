//! Public errors for protocol administration and pool settlement.

use naclac_lang::prelude::*;

#[error_code]
pub enum CustomError {
    /// Global protocol is paused.
    Paused,
    /// Unauthorized admin action.
    Unauthorized,
    /// Math operation overflow.
    MathOverflow,
    /// Insufficient liquidity in pool.
    InsufficientLiquidity,
    /// Bet is already claimed.
    AlreadyClaimed,
    /// Pool is already resolved.
    AlreadyResolved,
    /// Weights have already been finalized.
    WeightsAlreadyFinalized,
    /// Bet is already initialized.
    BetAlreadyInitialized,
    /// Bet duration is too short.
    DurationTooShort,
    /// Invalid asset symbol.
    InvalidAsset,
    /// Asset is not whitelisted.
    AssetNotWhitelisted,
    /// Seeds do not result in a valid address.
    SeedMismatch,
    /// Bet does not match the current pool configuration.
    PoolMismatch,
    /// Admin force-settlement is not yet allowed for this bet.
    SettlementTooEarly,
    /// Emergency refund timeout has not been met.
    TimeoutNotMet,
    /// Bet weight has not been calculated yet.
    NotCalculatedYet,
    /// The pool must end before this operation is allowed.
    UndelegationTooEarly,
    /// Market is closed for new predictions.
    MarketClosed,
    /// Pool cannot be cancelled once resolution has started.
    PoolNotCancellable,
    /// Not all bets have been scored yet.
    WeightsIncomplete,
    /// Protocol fee exceeds the maximum allowed value.
    InvalidFee,
    /// New admin must not be the zero address.
    InvalidAdmin,
    /// Invalid timestamp or duration.
    InvalidTime,
    /// Invalid token amount.
    InvalidAmount,
    /// Invalid treasury wallet or token account.
    InvalidTreasury,
    /// Invalid token mint.
    InvalidMint,
    /// Invalid pool title.
    InvalidTitle,
    /// Invalid bet account or status.
    InvalidBet,
    /// Invalid pool status.
    InvalidPoolStatus,
    /// Bet must be delegated before a prediction is placed.
    BetNotDelegated,
    /// Place a bet before updating it.
    BetNotPlaced,
    /// Validator does not match the pool's validator.
    InvalidValidator,
    /// Bet can only be undelegated once scored after the pool ends, or by the admin.
    UndelegationNotAllowed,
}
