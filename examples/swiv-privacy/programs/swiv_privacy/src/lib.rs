//! Prediction pools with L1 deposits and settlement, and private bet placement
//! and scoring in a MagicBlock rollup.

#![no_std]

use {instructions::*, naclac_lang::prelude::*};

declare_id!("9tm2sLjXouT9SKndmGc4RYp78DtSPq5HjQyCH37oT5Rx");

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;
pub mod utils;

#[program]
pub mod swiv_privacy {
    pub fn initialize_protocol(ctx: Context<InitializeProtocol>, protocol_fee_bps: u64) -> Result {
        admin::initialize_protocol(ctx, protocol_fee_bps)
    }

    pub fn update_config(
        ctx: Context<UpdateConfig>,
        new_treasury: Option<Address>,
        new_protocol_fee_bps: Option<u64>,
        new_batch_settle_wait_duration: Option<i64>,
    ) -> Result {
        admin::update_config(
            ctx,
            new_treasury,
            new_protocol_fee_bps,
            new_batch_settle_wait_duration,
        )
    }

    pub fn transfer_admin(ctx: Context<TransferAdmin>, new_admin: Address) -> Result {
        admin::transfer_admin(ctx, new_admin)
    }

    pub fn set_pause(ctx: Context<SetPause>, paused: Bool) -> Result {
        admin::set_pause(ctx, paused)
    }

    pub fn delegate_pool(ctx: Context<DelegatePool>, pool_id: u64) -> Result {
        magicblock::delegate_pool(ctx, pool_id)
    }

    pub fn delegate_bet(ctx: Context<DelegateBet>) -> Result {
        magicblock::delegate_bet(ctx)
    }

    pub fn undelegate_pool(ctx: Context<UndelegatePool>) -> Result {
        magicblock::undelegate_pool(ctx)
    }

    pub fn undelegate_bet(ctx: Context<UndelegateBet>) -> Result {
        magicblock::undelegate_bet(ctx)
    }

    pub fn batch_undelegate_bets(ctx: Context<BatchUndelegateBets>) -> Result {
        magicblock::batch_undelegate_bets(ctx)
    }

    pub fn create_bet_permission(ctx: Context<CreateBetPermission>) -> Result {
        magicblock::create_bet_permission(ctx)
    }

    pub fn close_bet_permission(ctx: Context<CloseBetPermission>) -> Result {
        magicblock::close_bet_permission(ctx)
    }

    #[discriminator = [196, 28, 41, 206, 48, 37, 51, 167]]
    pub fn undelegate(ctx: Context<Undelegate>, callback_args: &[u8]) -> Result {
        magicblock::undelegate(ctx, callback_args)
    }

    pub fn create_pool(
        ctx: Context<CreatePool>,
        title: FixedString<128>,
        start_time: i64,
        end_time: i64,
        max_accuracy_buffer: u64,
        conviction_bonus_bps: u64,
        validator: Address,
    ) -> Result {
        pool::create_pool(
            ctx,
            title,
            start_time,
            end_time,
            max_accuracy_buffer,
            conviction_bonus_bps,
            validator,
        )
    }

    pub fn place_bet(ctx: Context<PlaceBet>, prediction: u64) -> Result {
        pool::place_bet(ctx, prediction)
    }

    pub fn init_bet(ctx: Context<InitBet>, amount: u64) -> Result {
        pool::init_bet(ctx, amount)
    }

    pub fn resolve_pool(ctx: Context<ResolvePool>, final_outcome: u64) -> Result {
        pool::resolve_pool(ctx, final_outcome)
    }

    pub fn batch_calculate_weights(ctx: Context<BatchCalculateWeights>) -> Result {
        admin::batch_calculate_weights(ctx)
    }

    pub fn finalize_weights(ctx: Context<FinalizeWeights>) -> Result {
        pool::finalize_weights(ctx)
    }

    pub fn claim_reward(ctx: Context<ClaimReward>) -> Result {
        pool::claim_reward(ctx)
    }

    pub fn update_bet(ctx: Context<UpdateBet>, new_prediction: u64) -> Result {
        pool::update_bet(ctx, new_prediction)
    }

    pub fn add_stake(ctx: Context<AddStake>, amount: u64) -> Result {
        pool::add_stake(ctx, amount)
    }

    pub fn emergency_refund(ctx: Context<EmergencyRefund>) -> Result {
        pool::emergency_refund(ctx)
    }

    pub fn cancel_pool(ctx: Context<CancelPool>) -> Result {
        pool::cancel_pool(ctx)
    }

    pub fn close_pool(ctx: Context<ClosePool>) -> Result {
        pool::close_pool(ctx)
    }
}
