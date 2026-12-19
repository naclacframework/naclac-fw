//! `create_pool`: opens a prediction pool and its PDA-owned token vault.

use {
    crate::{
        constants::{MAX_TITLE_LENGTH, SEED_POOL_VAULT},
        errors::CustomError,
        events::PoolCreated,
        state::{Pool, PoolStatus, Protocol},
    },
    naclac_lang::prelude::*,
};

#[instruction_args]
pub struct CreatePoolArgs {
    pub title: FixedString<MAX_TITLE_LENGTH>,
    pub start_time: i64,
    pub end_time: i64,
    pub max_accuracy_buffer: u64,
    pub conviction_bonus_bps: u64,
    pub validator: Address,
}

#[derive(Accounts)]
pub struct CreatePool {
    #[account(
        mut,
        seeds = Protocol::seeds(),
        bump,
        admin = created_by @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        init,
        payer = created_by,
        seeds = Pool::seeds(created_by.address(), protocol.total_pools),
        bump,
    )]
    pub pool: Account<Pool>,

    #[account(
        init,
        payer = created_by,
        seeds = [SEED_POOL_VAULT, pool.address().as_ref()],
        bump,
        token::mint = token_mint,
        token::authority = pool,
    )]
    pub pool_vault: Account<TokenAccount>,

    pub token_mint: Account<Mint>,

    #[account(mut)]
    pub created_by: Signer,

    pub token_program: Program<Token>,

    pub system_program: Program<System>,
}

/// Creates a pool and a PDA-owned vault for its staking mint.
pub fn create_pool(ctx: Context<CreatePool>, args: CreatePoolArgs) -> Result {
    let CreatePoolArgs {
        title,
        start_time,
        end_time,
        max_accuracy_buffer,
        conviction_bonus_bps,
        validator,
    } = args;

    require!(validator != Address::default(), CustomError::InvalidValidator);

    let now = Clock::get()?.unix_timestamp;

    title.as_str().map_err(|_| CustomError::InvalidTitle)?;

    let duration = end_time
        .checked_sub(start_time)
        .ok_or(CustomError::MathOverflow)?;
    require!(
        duration >= 10 && end_time > now,
        CustomError::DurationTooShort
    );

    let cutoff_duration = (duration / 20).clamp(10, 120);
    let cutoff_time = end_time
        .checked_sub(cutoff_duration)
        .ok_or(CustomError::MathOverflow)?;
    require!(cutoff_time > start_time, CustomError::InvalidTime);

    let initial_status = if now < start_time {
        PoolStatus::Upcoming
    } else {
        PoolStatus::Active
    };

    let pool = &mut ctx.accounts.pool;
    pool.created_by = ctx.accounts.created_by.address();
    pool.title = title;
    pool.pool_id = ctx.accounts.protocol.total_pools;
    pool.stake_token_mint = ctx.accounts.token_mint.address();
    pool.validator = validator;
    pool.start_time = start_time;
    pool.end_time = end_time;
    pool.cutoff_time = cutoff_time;
    pool.max_accuracy_buffer = max_accuracy_buffer;
    pool.conviction_bonus_bps = conviction_bonus_bps;
    pool.status.set(initial_status);

    let protocol = &mut ctx.accounts.protocol;
    protocol.total_pools = protocol
        .total_pools
        .checked_add(1)
        .ok_or(CustomError::MathOverflow)?;

    emit!(PoolCreated {
        pool_name: title,
        start_time,
        end_time,
    });

    Ok(())
}
