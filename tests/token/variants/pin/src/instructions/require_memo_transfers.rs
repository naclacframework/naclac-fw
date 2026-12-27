use naclac_lang::prelude::*;
use crate::state::MintAuthority;
use crate::constants::SEED_MINT_AUTHORITY;

/// Turns required memos on for a token account of the mint authority PDA, growing the account
/// first when `reallocate_first` is not zero, and reads the new extension back.
#[derive(Accounts)]
pub struct RequireMemoTransfers {
    #[account(mut)]
    pub payer: Signer,

    #[account(mut)]
    pub token_account: InterfaceAccount<TokenAccount>,

    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub system_program: Program<System>,
    pub token_program: Program<Token2022>,
}

pub fn require_memo_transfers(
    ctx: Context<RequireMemoTransfers>,
    reallocate_first: u8,
) -> Result {
    let bump_seed = [ctx.accounts.mint_authority.bump];
    let signer_seeds = naclac_lang::prelude::SignerSeeds::new([SEED_MINT_AUTHORITY, &bump_seed]);
    let signer = &[signer_seeds.signer()];

    if reallocate_first != 0 {
        ctx.accounts.token_program.reallocate_signed(
            ctx.accounts.token_account.to_cpi_handle_mut(),
            ctx.accounts.payer.to_cpi_handle_mut(),
            ctx.accounts.system_program.to_cpi_handle(),
            ctx.accounts.mint_authority.to_cpi_handle(),
            &[AccountExtensionType::MemoTransfer],
            signer,
        )?;
    }

    ctx.accounts.token_program.enable_required_memo_transfers_signed(
        ctx.accounts.token_account.to_cpi_handle_mut(),
        ctx.accounts.mint_authority.to_cpi_handle(),
        signer,
    )?;

    let memo: MemoTransfer = ctx.accounts.token_account.get_extension()?;
    if !memo.require_incoming_transfer_memos() {
        return Err(NaclacError::ConstraintAddress.into());
    }

    Ok(())
}
