use {
    crate::{events::Announced, groups::VaultAccess, state::Vault},
    naclac_lang::prelude::*,
};

/// A group under `#[event_cpi]`, which adds its own accounts after it.
#[event_cpi]
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Announce {
    #[account(group)]
    pub access: VaultAccess,
}

/// Reads the balance inside the signer helper of the group's vault.
pub fn announce(ctx: Context<Announce>, id: u64) -> Result {
    let bump = ctx.bumps.vault;
    let balance = ctx
        .accounts
        .with_vault_signer(id, bump, |accounts, _signer| accounts.access.vault.balance);
    emit_cpi!(Announced { balance });
    Ok(())
}
