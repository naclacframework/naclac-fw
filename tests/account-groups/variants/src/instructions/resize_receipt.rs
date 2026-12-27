use {
    crate::{
        groups::VaultAccess,
        state::{Receipt, Vault},
    },
    naclac_lang::prelude::*,
};

/// The group's authority pays for the new size.
#[derive(Accounts)]
#[instruction(id: u64, space: u64)]
pub struct ResizeReceipt {
    #[account(group)]
    pub access: VaultAccess,

    #[account(
        mut,
        seeds = Receipt::seeds(access.vault.address()),
        bump,
        realloc = space as usize,
        realloc::payer = access.authority
    )]
    pub receipt: Account<Receipt>,

    pub system_program: Program<System>,
}

pub fn resize_receipt(_ctx: Context<ResizeReceipt>, _id: u64, _space: u64) -> Result {
    Ok(())
}
