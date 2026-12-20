use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct TouchVaults {
    #[account(mut)]
    pub first: Account<Vault>,

    #[account(mut)]
    pub rest: Remaining<Account<Vault>>,
}

pub fn touch_vaults(ctx: Context<TouchVaults>) -> Result {
    ctx.accounts.first.balance += 1;
    for vault in ctx.accounts.rest.iter() {
        let mut vault = vault?;
        vault.balance += 1;
        NaclacAccount::exit(&vault, ctx.program_id)?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct TouchVaultsByHand {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: the handler gives each item the owner check and load a
    /// `Remaining<Account<Vault>>` item gets.
    #[account(mut)]
    pub rest: Remaining<UncheckedAccount>,
}

/// `touch_vaults` with each item's owner check and load written in the
/// handler.
pub fn touch_vaults_by_hand(ctx: Context<TouchVaultsByHand>) -> Result {
    ctx.accounts.first.balance += 1;
    let rest = &ctx.accounts.rest;
    for (index, info) in rest.as_slice().iter().enumerate() {
        let slot = rest.slot(index);
        if Owner::program_owner(info) != *ctx.program_id {
            return Err(NaclacError::ConstraintOwner.err(slot));
        }
        let mut vault = Account::<Vault>::try_from_mut(info, slot)?;
        vault.balance += 1;
        NaclacAccount::exit(&vault, ctx.program_id)?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct TouchStrict {
    #[account(mut)]
    pub a: Account<Vault>,

    #[account(mut)]
    pub b: Account<Vault>,
}

pub fn touch_strict(ctx: Context<TouchStrict>) -> Result {
    ctx.accounts.a.balance += 1;
    ctx.accounts.b.balance += 1;
    Ok(())
}
