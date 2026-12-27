use {
    super::*,
    crate::state::{Receipt, Vault},
    naclac_lang::prelude::*,
};

/// Imports its group through the glob re-exports of its parent module.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct CloseReceipt {
    #[account(group)]
    pub access: VaultAccess,

    #[account(
        mut,
        vault = access.vault,
        seeds = Receipt::seeds(access.vault.address()),
        bump,
        close = access.authority
    )]
    pub receipt: Account<Receipt>,
}

pub fn close_receipt(_ctx: Context<CloseReceipt>, _id: u64) -> Result {
    Ok(())
}
