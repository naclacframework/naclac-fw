use {
    super::PayFlat,
    crate::{
        groups::{Payout, VaultAccess},
        state::{Receipt, Vault},
    },
    naclac_lang::prelude::*,
};

/// The accounts of `PayFlat`, taken from two groups.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct PayGrouped {
    #[account(group)]
    pub access: VaultAccess,

    #[account(group)]
    pub payout: Payout,

    #[account(
        init_if_needed,
        payer = access.authority,
        seeds = Receipt::seeds(access.vault.address()),
        bump
    )]
    pub receipt: Account<Receipt>,
}

const _: () = {
    assert!(PayGrouped::AUTHORITY_INDEX == PayFlat::AUTHORITY_INDEX);
    assert!(PayGrouped::VAULT_INDEX == PayFlat::VAULT_INDEX);
    assert!(PayGrouped::RECEIVER_INDEX == PayFlat::RECEIVER_INDEX);
    assert!(PayGrouped::SYSTEM_PROGRAM_INDEX == PayFlat::SYSTEM_PROGRAM_INDEX);
    assert!(PayGrouped::RECEIPT_INDEX == PayFlat::RECEIPT_INDEX);
    assert!(PayGrouped::LOOKUP_SLOTS == PayFlat::LOOKUP_SLOTS);
    assert!(PayGrouped::MUT_MASK[0] == PayFlat::MUT_MASK[0]);
    assert!(PayGrouped::UNIQUE_MASK[0] == PayFlat::UNIQUE_MASK[0]);
};

pub fn pay_grouped(ctx: Context<PayGrouped>, _id: u64, amount: u64) -> Result {
    if ctx.bumps.vault != ctx.accounts.access.vault.bump {
        return Err(ProgramError::InvalidSeeds);
    }
    ctx.accounts.payout.system_program.transfer(
        SystemTransferAccounts {
            from: &mut ctx.accounts.access.authority,
            to: &mut ctx.accounts.payout.receiver,
        },
        amount,
    )?;
    ctx.accounts.access.withdraw(amount)?;
    let vault = ctx.accounts.access.vault.address();
    let total = ctx.accounts.receipt.total;
    ctx.accounts.receipt.vault = vault;
    ctx.accounts.receipt.total = total + amount;
    Ok(())
}
