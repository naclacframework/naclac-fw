//! Token movements in and out of a pool's PDA-owned vault, and closing the
//! pool's accounts once it holds no entitlements.

use {
    crate::{errors::CustomError, groups::BetPayoutAccounts, state::Pool},
    naclac_lang::prelude::*,
};

/// Transfers `amount` from the user's token account into the pool vault,
/// signed by the user.
pub fn deposit(
    token_program: &Program<Token>,
    from: &mut Account<TokenAccount>,
    mint: &Account<Mint>,
    vault: &mut Account<TokenAccount>,
    user: &Signer,
    amount: u64,
) -> Result {
    let decimals = mint.decimals();

    token_program.transfer_checked(
        TransferCheckedAccounts {
            from,
            mint,
            to: vault,
            authority: user,
        },
        amount,
        decimals,
    )
}

/// Transfers `amount` out of the pool vault to `to`, signed by the pool PDA.
/// Fails when the vault holds less than `amount`.
pub fn pay_from_vault(
    token_program: &Program<Token>,
    pool: &Account<Pool>,
    vault: &mut Account<TokenAccount>,
    mint: &Account<Mint>,
    to: &mut Account<TokenAccount>,
    amount: u64,
) -> Result {
    require!(
        amount <= vault.amount(),
        CustomError::InsufficientLiquidity
    );
    if amount == 0 {
        return Ok(());
    }

    let decimals = mint.decimals();

    pool.with_signer_seeds(|signer| {
        token_program.transfer_checked_signed(
            TransferCheckedAccounts {
                from: vault,
                mint,
                to,
                authority: pool,
            },
            amount,
            decimals,
            signer,
        )
    })
}

/// Transfers `amount` out of the pool vault to the bettor, signed by the pool
/// PDA. For the pool's last bet it also sends what is left to the treasury and
/// closes the vault, returning its rent to the sponsor. Fails when the vault
/// holds less than `amount`.
pub fn pay_bettor(accounts: &mut BetPayoutAccounts, amount: u64, is_last_bet: bool) -> Result {
    if !is_last_bet {
        return pay_from_vault(
            &accounts.token_program,
            &accounts.pool,
            &mut accounts.pool_vault,
            &accounts.token_mint,
            &mut accounts.user_token_account,
            amount,
        );
    }

    let left = accounts
        .pool_vault
        .amount()
        .checked_sub(amount)
        .ok_or(CustomError::InsufficientLiquidity)?;
    let decimals = accounts.token_mint.decimals();
    let bump = accounts.pool.bump;

    accounts.with_pool_signer(bump, |accounts, signer| {
        let cpi = accounts.cpi_handles();
        let pay_bettor = TransferCheckedStep {
            from: &cpi.pool_vault,
            mint: &cpi.token_mint,
            to: &cpi.user_token_account,
            authority: &cpi.pool,
            amount,
            decimals,
        };
        let pay_treasury = TransferCheckedStep {
            from: &cpi.pool_vault,
            mint: &cpi.token_mint,
            to: &cpi.treasury_token_account,
            authority: &cpi.pool,
            amount: left,
            decimals,
        };
        let close_vault = CloseAccountStep {
            account: &cpi.pool_vault,
            destination: &cpi.sponsor,
            authority: &cpi.pool,
        };
        cpi.token_program.batch_signed(
            (
                pay_bettor.when(amount > 0),
                pay_treasury.when(left > 0),
                close_vault,
            ),
            signer,
        )
    })
}

/// Closes the program-owned pool account and returns its rent to `rent_to`.
/// Must run after every CPI that signs as the pool.
pub fn close_pool_account(pool: &mut Account<Pool>, rent_to: &Signer) -> Result {
    let info = pool.to_unchecked_account();
    require!(info.owner() == crate::ID, CustomError::Unauthorized);

    let lamports = info.lamports()?;
    rent_to.to_unchecked_account().add_lamports(lamports)?;
    info.sub_lamports(lamports)?;
    pool.to_cpi_handle_mut().resize(0)?;

    let mut view = info.view;
    // SAFETY: the account is owned by this program, holds no lamports and no
    // data, and nothing reads it after this point in the instruction.
    unsafe {
        view.assign(SYSTEM_PROGRAM_ID.as_address());
    }

    Ok(())
}
