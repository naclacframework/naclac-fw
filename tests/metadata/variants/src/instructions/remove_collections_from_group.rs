use naclac_lang::prelude::*;

/// Removes the accounts in `items` (Collection
/// accounts) from a Group via
/// `naclac_metadata::remove_collections_from_group_signed`.
#[derive(Accounts)]
pub struct RemoveCollectionsFromGroup {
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

pub fn remove_collections_from_group(ctx: Context<RemoveCollectionsFromGroup>) -> Result {
    let items: Vec<CpiHandleMut<'_>> = ctx.accounts.items.as_slice().iter().map(to_item).collect();

    remove_collections_from_group_signed(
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

/// See `add_assets_to_group.rs`'s `to_item` doc comment.
fn to_item(info: &UncheckedAccount) -> CpiHandleMut<'_> {
    CpiHandleMut {
        info: *info,
        _phantom: core::marker::PhantomData,
    }
}
