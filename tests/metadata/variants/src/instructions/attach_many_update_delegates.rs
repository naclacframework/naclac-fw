use naclac_lang::prelude::*;

/// Attaches an UpdateDelegate plugin naming 17 additional delegates, a list
/// longer than any one the other instructions in this program send. Delegate
/// `n` (1 to 17) is the address made of 32 bytes of `n`.
#[derive(Accounts)]
pub struct AttachManyUpdateDelegates {
    #[account(mut)]
    pub asset: Signer,

    #[account(mut)]
    pub payer: Signer,

    pub system_program: Program<System>,

    /// The external Metaplex Core program to CPI into.
    /// SAFETY: the real Metaplex Core program — external to this workspace.
    pub mpl_core_program: UncheckedAccount,
}

pub fn attach_many_update_delegates(ctx: Context<AttachManyUpdateDelegates>) -> Result {
    let delegates: [Address; 17] =
        core::array::from_fn(|i| Address::new_from_array([i as u8 + 1; 32]));

    attach_update_delegate_signed(
        ctx.accounts.mpl_core_program.to_cpi_handle(),
        AddAssetPluginAccounts {
            asset: ctx.accounts.asset.to_cpi_handle_mut(),
            collection: None,
            payer: ctx.accounts.payer.to_cpi_handle_mut(),
            authority: None,
            system_program: ctx.accounts.system_program.to_cpi_handle(),
            log_wrapper: None,
        },
        &delegates,
        &[],
    )?;

    Ok(())
}
