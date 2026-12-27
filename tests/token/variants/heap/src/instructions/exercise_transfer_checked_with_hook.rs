use naclac_lang::prelude::*;
use crate::state::MintAuthority;
use crate::constants::SEED_MINT_AUTHORITY;

/// Real end-to-end proof of `transfer_checked_with_hook`
/// (`token/src/extensions/transfer_hook.rs`) — not just that
/// `initialize_transfer_hook`/`transfer_hook_update` are readable, but that
/// a real transfer against a hook-gated mint actually resolves the hook's
/// extra accounts and CPIs into the real hook program. `hook_program` plus
/// the hook's `ExtraAccountMetaList` PDA (passed in `hook_accounts`, the
/// documented mechanism in `client-rs/src/builder.rs` for exactly this
/// "token-2022 extensions" case) are combined into the `extra_accounts`
/// list `transfer_checked_with_hook_signed` requires.
#[derive(Accounts)]
pub struct ExerciseTransferCheckedWithHook {
    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub mint: InterfaceAccount<Mint>,

    #[account(mut)]
    pub source: InterfaceAccount<TokenAccount>,

    #[account(mut)]
    pub destination: InterfaceAccount<TokenAccount>,

    /// SAFETY: only used as an address (the hook program to CPI into) and
    /// passed through to `transfer_checked_with_hook_signed`, which itself
    /// resolves and validates the hook's required accounts against real
    /// Token-2022/`spl-transfer-hook-interface` rules; its data is never
    /// read or deserialized here.
    pub hook_program: UncheckedAccount,

    pub token_program: Program<Token2022>,

    /// SAFETY: the hook's extra accounts, only passed through to
    /// `transfer_checked_with_hook_signed`, which resolves and validates them
    /// against the hook's `ExtraAccountMetaList`; never read here.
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
                hook_program: ctx.accounts.hook_program.to_cpi_handle(),
                extra_accounts: &extra_accounts,
            },
            amount,
            decimals,
            signer,
        )?;

    Ok(())
}
