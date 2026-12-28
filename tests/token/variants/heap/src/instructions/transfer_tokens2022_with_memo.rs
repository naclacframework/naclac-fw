use naclac_lang::prelude::*;
use crate::state::MintAuthority;
use crate::constants::SEED_MINT_AUTHORITY;

/// Real end-to-end proof that Token-2022's `MemoTransfer` enforcement
/// (`check_previous_sibling_instruction_is_memo`, verified against the real
/// `spl-token-2022-11.0.0` processor) actually accepts a transfer preceded
/// by a real memo CPI at the same call depth. A memo instruction's data is
/// its text. It targets whichever address the caller passes as
/// `memo_program`, which nothing here checks.
#[derive(Accounts)]
pub struct TransferTokens2022WithMemo {
    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub mint: InterfaceAccount<Mint>,

    #[account(mut)]
    pub from: InterfaceAccount<TokenAccount>,

    #[account(mut)]
    pub to: InterfaceAccount<TokenAccount>,

    pub token_program: Program<Token2022>,

    /// SAFETY: never read or deserialized as SPL-token-shaped data — only
    /// its address is used, to build and invoke the real spl-memo
    /// instruction below.
    pub memo_program: UncheckedAccount,
}

pub fn transfer_tokens2022_with_memo(
    ctx: Context<TransferTokens2022WithMemo>,
    amount: u64,
) -> Result {
    let bump = ctx.accounts.mint_authority.bump;
    let bump_seed = [bump];
    let signer_seeds = naclac_lang::prelude::SignerSeeds::new([SEED_MINT_AUTHORITY, &bump_seed]);
    let signer = &[signer_seeds.signer()];
    let decimals = ctx.accounts.mint.decimals();

    let memo_program = ctx.accounts.memo_program.to_cpi_handle();
    naclac_lang::prelude::cpi::invoke_signed_paired(memo_program, &[], b"ok", &[])?;

    ctx.accounts.token_program.transfer_checked_signed(
        naclac_lang::prelude::TransferCheckedAccounts {
            from: &mut ctx.accounts.from,
            mint: &ctx.accounts.mint,
            to: &mut ctx.accounts.to,
            authority: &ctx.accounts.mint_authority,
        },
        amount,
        decimals,
        signer,
    )?;

    Ok(())
}
