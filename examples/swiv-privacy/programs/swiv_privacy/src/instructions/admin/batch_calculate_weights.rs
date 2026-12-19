//! `batch_calculate_weights`: scores the bets passed as remaining accounts
//! against a resolving pool's outcome. Remaining accounts are `[bet, stake]`
//! pairs; each bet's weight uses the amount in its user's L1 stake account.

use {
    crate::{
        errors::CustomError,
        state::{Bet, BetStatus, Pool, PoolStatus, Stake},
        utils::math::{
            calculate_accuracy_score, calculate_conviction_bonus, calculate_time_bonus,
            calculate_weight,
        },
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct BatchCalculateWeights {
    pub admin: Signer,

    #[account(
        mut,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
    )]
    pub pool: Account<Pool>,

    /// SAFETY: `[bet, stake]` pairs; the handler checks each account's owner,
    /// type, writability and PDA.
    pub pairs: Remaining<UncheckedAccount>,
}

/// Scores writable bet PDAs exactly once against a fixed resolution, using each
/// bet's matching stake PDA as the sole source of stake. A bet that never had a
/// prediction placed is scored with weight 0 and forfeits its stake.
pub fn batch_calculate_weights(ctx: Context<BatchCalculateWeights>) -> Result {
    let pairs = ctx.accounts.pairs.as_slice();
    let pool = &mut ctx.accounts.pool;

    let status = pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;
    require!(
        status == PoolStatus::Resolving,
        CustomError::SettlementTooEarly
    );

    let pool_key = pool.address();

    require!(pairs.len().is_multiple_of(2), CustomError::InvalidBet);

    for (pair, infos) in pairs.as_chunks::<2>().0.iter().enumerate() {
        let (bet_info, stake_info) = (&infos[0], &infos[1]);
        let index = 2 + pair * 2;
        require!(
            bet_info.owner() == *ctx.program_id && bet_info.is_writable(),
            CustomError::InvalidBet
        );
        require!(
            stake_info.owner() == *ctx.program_id,
            CustomError::InvalidBet
        );

        let mut bet = Account::<Bet>::try_from_mut(bet_info, index)?;
        require!(bet.pool_pubkey == pool_key, CustomError::PoolMismatch);

        let user = bet.user_pubkey;
        let seeds = Bet::seeds(&pool_key, &user);
        let expected = derive_program_address(&seeds.as_slices(), bet.bump, ctx.program_id);
        require!(expected == bet_info.address(), CustomError::SeedMismatch);

        let stake = Account::<Stake>::try_from(stake_info, index + 1)?;
        require!(
            stake.pool_pubkey == pool_key && stake.user_pubkey == user,
            CustomError::PoolMismatch
        );
        let stake_seeds = Stake::seeds(&pool_key, &user);
        let expected_stake =
            derive_program_address(&stake_seeds.as_slices(), stake.bump, ctx.program_id);
        require!(
            expected_stake == stake_info.address(),
            CustomError::SeedMismatch
        );

        let bet_status = bet.status.get().map_err(|_| CustomError::InvalidBet)?;
        if bet_status == BetStatus::Resolved {
            require!(bet.is_weight_added.get(), CustomError::InvalidBet);
            continue;
        }
        require!(
            matches!(
                bet_status,
                BetStatus::Pending | BetStatus::Delegated | BetStatus::Active
            ) && !bet.is_weight_added.get(),
            CustomError::InvalidBet
        );

        let weight = if bet_status == BetStatus::Active {
            let accuracy = calculate_accuracy_score(
                bet.prediction,
                pool.resolution_result,
                pool.max_accuracy_buffer,
            )?;
            let time = calculate_time_bonus(pool.start_time, pool.cutoff_time, bet.creation_ts)?;
            let conviction = calculate_conviction_bonus(bet.update_count);
            calculate_weight(stake.amount, accuracy, time, conviction)?
        } else {
            0
        };

        pool.total_weight = pool
            .total_weight
            .checked_add(weight)
            .ok_or(CustomError::MathOverflow)?;
        pool.weights_calculated_count = pool
            .weights_calculated_count
            .checked_add(1)
            .ok_or(CustomError::MathOverflow)?;
        require!(
            pool.weights_calculated_count <= pool.total_participants,
            CustomError::WeightsIncomplete
        );

        bet.calculated_weight = weight;
        bet.is_weight_added.set(true);
        bet.status.set(BetStatus::Resolved);
    }

    Ok(())
}
