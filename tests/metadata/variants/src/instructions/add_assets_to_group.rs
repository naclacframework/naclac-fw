use naclac_lang::prelude::*;

/// Adds the accounts in `items` (Asset accounts) to a
/// Group via `naclac_metadata::add_assets_to_group_signed`.
#[derive(Accounts)]
pub struct AddAssetsToGroup {
    #[account(mut)]
    pub group: Signer,

    #[account(mut)]
    pub payer: Signer,

    pub system_program: Program<System>,

    /// SAFETY: the real Metaplex Core program — external to this workspace.
    pub mpl_core_program: UncheckedAccount,

    /// SAFETY: only passed through to the Metaplex Core CPI as the group's
    /// items; never read here.
    pub items: Remaining<UncheckedAccount>,
}

pub fn add_assets_to_group(ctx: Context<AddAssetsToGroup>) -> Result {
    let items: Vec<CpiHandleMut<'_>> = ctx.accounts.items.as_slice().iter().map(to_item).collect();

    add_assets_to_group_signed(
        ctx.accounts.mpl_core_program.to_cpi_handle(),
        GroupRelationshipAccounts {
            group: ctx.accounts.group.to_cpi_handle_mut(),
            payer: ctx.accounts.payer.to_cpi_handle_mut(),
            authority: None,
            system_program: ctx.accounts.system_program.to_cpi_handle(),
        },
        &items,
        &[],
    )?;

    Ok(())
}

/// Copies a remaining-account's `UncheckedAccount` into a `CpiHandleMut` — a
/// plain data copy, not a real exclusive Rust borrow; matches
/// `naclac-metadata`'s own `execute.rs::ExecutePayer::AssetSignerPda`
/// branch, which builds a `CpiHandleMut` the same way from a shared
/// reference.
fn to_item(info: &UncheckedAccount) -> CpiHandleMut<'_> {
    CpiHandleMut {
        info: *info,
        _phantom: core::marker::PhantomData,
    }
}
