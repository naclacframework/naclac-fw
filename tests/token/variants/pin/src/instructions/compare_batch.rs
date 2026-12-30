//! The same four token calls through `batch` and through the batch of the official
//! `pinocchio-token` crate, on the same accounts, for their compute units to be compared.

use {
    core::mem::MaybeUninit,
    naclac_lang::{
        pinocchio::{cpi::CpiAccount, instruction::InstructionAccount},
        prelude::*,
    },
    pinocchio_token::instructions::{self as official, Batch, IntoBatch},
};

const ACCOUNTS: usize = 13;
const DATA_LEN: usize = 39;

#[derive(Accounts)]
pub struct CompareBatch {
    pub owner: Signer,

    /// SAFETY: validated by the token program in the batch.
    #[account(mut)]
    pub mint: UncheckedAccount,

    /// SAFETY: validated by the token program in the batch.
    #[account(mut)]
    pub source: UncheckedAccount,

    /// SAFETY: validated by the token program in the batch.
    #[account(mut)]
    pub destination: UncheckedAccount,

    /// SAFETY: validated by the token program in the batch.
    #[account(mut)]
    pub spare: UncheckedAccount,

    /// SAFETY: only receives the lamports of `spare`.
    #[account(mut)]
    pub receiver: UncheckedAccount,

    pub token_program: Program<Token>,
}

pub fn compare_batch(ctx: Context<CompareBatch>, use_official: u8, amount: u64) -> Result {
    if use_official == 0 {
        naclac_batch(ctx.accounts, amount)
    } else {
        official_batch(ctx.accounts, amount)
    }
}

#[inline(never)]
fn naclac_batch(accounts: &mut CompareBatch, amount: u64) -> Result {
    let cpi = accounts.cpi_handles();
    cpi.token_program.batch((
        MintToCheckedStep {
            mint: &cpi.mint,
            to: &cpi.source,
            authority: &cpi.owner,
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
        CloseAccountStep {
            account: &cpi.spare,
            destination: &cpi.receiver,
            authority: &cpi.owner,
        },
    ))
}

#[inline(never)]
fn official_batch(accounts: &mut CompareBatch, amount: u64) -> Result {
    let owner = accounts.owner.to_unchecked_account().view;
    let (mint, source) = (&accounts.mint.view, &accounts.source.view);
    let (destination, spare) = (&accounts.destination.view, &accounts.spare.view);
    let receiver = &accounts.receiver.view;

    let mut data = [const { MaybeUninit::<u8>::uninit() }; DATA_LEN];
    let mut metas = [const { MaybeUninit::<InstructionAccount>::uninit() }; ACCOUNTS];
    let mut infos = [const { MaybeUninit::<CpiAccount>::uninit() }; ACCOUNTS];
    let mut batch = Batch::new(&mut data, &mut metas, &mut infos)?;
    official::MintToChecked::new(mint, source, &owner, 1_000, 6).into_batch(&mut batch)?;
    official::TransferChecked::new(source, mint, destination, &owner, amount, 6)
        .into_batch(&mut batch)?;
    official::Burn::new(source, mint, &owner, 100).into_batch(&mut batch)?;
    official::CloseAccount::new(spare, receiver, &owner).into_batch(&mut batch)?;
    batch.invoke()
}
