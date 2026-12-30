//! `batch_signed` against the same token calls sent one by one, on either token program.

use {
    crate::{constants::SEED_MINT_AUTHORITY, state::MintAuthority},
    naclac_lang::prelude::*,
};

/// Three-account steps up to the 64 accounts a pinocchio batch takes without `cpi-heap`.
const LARGE_BATCH: usize = 21;

#[derive(Accounts)]
pub struct ExerciseBatch {
    pub owner: Signer,

    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    #[account(mut)]
    pub mint: InterfaceAccount<Mint>,

    #[account(mut)]
    pub source: InterfaceAccount<TokenAccount>,

    #[account(mut)]
    pub destination: InterfaceAccount<TokenAccount>,

    /// Closed when it is given.
    #[account(mut)]
    pub spare: Option<InterfaceAccount<TokenAccount>>,

    /// SAFETY: only receives the lamports of `spare`.
    #[account(mut)]
    pub receiver: UncheckedAccount,

    pub token_program: Interface<TokenInterface>,
}

/// `mode` 0 sends the calls one by one and 1 as a batch, 2 sends a batch of `LARGE_BATCH` mints of
/// `amount`, and 3 a batch without any step.
pub fn exercise_batch(ctx: Context<ExerciseBatch>, mode: u8, amount: u64) -> Result {
    let bump_seed = [ctx.accounts.mint_authority.bump];
    let signer_seeds = SignerSeeds::new([SEED_MINT_AUTHORITY, &bump_seed]);
    let signer = &[signer_seeds.signer()];
    match mode {
        0 => one_by_one(ctx.accounts, amount, signer),
        1 => batched(ctx.accounts, amount, signer),
        2 => {
            let cpi = ctx.accounts.cpi_handles();
            let mint = MintToStep {
                mint: &cpi.mint,
                to: &cpi.source,
                authority: &cpi.mint_authority,
                amount,
            };
            cpi.token_program
                .batch_signed([mint; LARGE_BATCH], signer)
        }
        3 => {
            let cpi = ctx.accounts.cpi_handles();
            cpi.token_program.batch(None::<SyncNativeStep>)
        }
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

#[inline(never)]
fn one_by_one(accounts: &mut ExerciseBatch, amount: u64, signer: &[CpiSigner]) -> Result {
    accounts.token_program.mint_to_checked_signed(
        MintToAccounts {
            mint: &mut accounts.mint,
            to: &mut accounts.source,
            authority: &accounts.mint_authority,
        },
        1_000,
        6,
        signer,
    )?;
    accounts.token_program.transfer_checked(
        TransferCheckedAccounts {
            from: &mut accounts.source,
            mint: &accounts.mint,
            to: &mut accounts.destination,
            authority: &accounts.owner,
        },
        amount,
        6,
    )?;
    accounts.token_program.burn(
        BurnAccounts {
            mint: &mut accounts.mint,
            from: &mut accounts.source,
            authority: &accounts.owner,
        },
        100,
    )?;
    if let Some(spare) = accounts.spare.as_mut() {
        accounts.token_program.close_account(CloseAccountAccounts {
            account: spare,
            destination: &mut accounts.receiver,
            authority: &accounts.owner,
        })?;
    }
    Ok(())
}

#[inline(never)]
fn batched(accounts: &mut ExerciseBatch, amount: u64, signer: &[CpiSigner]) -> Result {
    let cpi = accounts.cpi_handles();
    cpi.token_program.batch_signed(
        (
            MintToCheckedStep {
                mint: &cpi.mint,
                to: &cpi.source,
                authority: &cpi.mint_authority,
                amount: 1_000,
                decimals: 6,
            },
            TransferCheckedStep {
                from: &cpi.source,
                mint: &cpi.mint,
                to: &cpi.destination,
                authority: &cpi.owner,
                amount,
                decimals: 6,
            },
            BurnStep {
                mint: &cpi.mint,
                from: &cpi.source,
                authority: &cpi.owner,
                amount: 100,
            },
            cpi.spare.as_ref().map(|spare| CloseAccountStep {
                account: spare,
                destination: &cpi.receiver,
                authority: &cpi.owner,
            }),
        ),
        signer,
    )
}
