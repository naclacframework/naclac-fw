use naclac_lang::prelude::*;
use crate::state::MintAuthority;
use crate::constants::SEED_MINT_AUTHORITY;

/// Transfers on a hook-gated mint with `transfer_checked_with_hook_signed`. `extra_accounts`
/// is `hook_program` followed by `hook_accounts`: the accounts the hook's
/// `ExtraAccountMetaList` names, and that list's PDA.
#[derive(Accounts)]
pub struct ExerciseTransferCheckedWithHook {
    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub mint: InterfaceAccount<Mint>,

    #[account(mut)]
    pub source: InterfaceAccount<TokenAccount>,

    #[account(mut)]
    pub destination: InterfaceAccount<TokenAccount>,

    /// SAFETY: only passed through to the transfer; Token-2022 invokes the hook program the
    /// mint names, and its data is never read here.
    pub hook_program: UncheckedAccount,

    pub token_program: Program<Token2022>,

    /// SAFETY: only passed through to the transfer; Token-2022 checks them against the hook's
    /// `ExtraAccountMetaList`, and they are never read here.
    pub hook_accounts: Remaining<UncheckedAccount>,
}

pub fn exercise_transfer_checked_with_hook(
    ctx: Context<ExerciseTransferCheckedWithHook>,
    amount: u64,
    decimals: u8,
) -> Result {
    let bump = ctx.accounts.mint_authority.bump;
    let bump_seed = [bump];
    let signer_seeds = naclac_lang::prelude::SignerSeeds::new([SEED_MINT_AUTHORITY, &bump_seed]);
    let signer = &[signer_seeds.signer()];

    let mut extra_accounts: Vec<CpiHandle<'_>> = vec![ctx.accounts.hook_program.to_cpi_handle()];
    extra_accounts.extend(
        ctx.accounts
            .hook_accounts
            .as_slice()
            .iter()
            .map(|info| info.to_cpi_handle()),
    );

    ctx.accounts
        .token_program
        .transfer_checked_with_hook_signed(
            naclac_lang::prelude::TransferCheckedWithHookAccounts {
                from: ctx.accounts.source.to_cpi_handle_mut(),
                mint: ctx.accounts.mint.to_cpi_handle(),
                to: ctx.accounts.destination.to_cpi_handle_mut(),
                authority: ctx.accounts.mint_authority.to_cpi_handle(),
                extra_accounts: &extra_accounts,
            },
            amount,
            decimals,
            signer,
        )?;

    Ok(())
}
