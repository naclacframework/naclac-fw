use {
    crate::{
        groups::{Audit, VaultAccess},
        state::{Receipt, Vault},
    },
    naclac_lang::prelude::*,
};

/// A group with an optional account, followed by a `Remaining` list.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct AuditReceipt {
    #[account(group)]
    pub access: VaultAccess,

    #[account(group)]
    pub audit: Audit,

    /// SAFETY: only counted.
    pub rest: Remaining<UncheckedAccount>,
}

/// Adds one to the receipt when it is present.
pub fn audit_receipt(ctx: Context<AuditReceipt>, _id: u64, expected_rest: u64) -> Result {
    if ctx.accounts.rest.len() as u64 != expected_rest {
        return Err(ProgramError::InvalidArgument);
    }
    if let Some(receipt) = ctx.accounts.audit.receipt.as_mut() {
        receipt.total += 1;
    }
    Ok(())
}
