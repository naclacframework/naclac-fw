use naclac_lang::prelude::*;
use crate::state::MintAuthority;
use crate::constants::SEED_MINT_AUTHORITY;

/// Gives a mint's close authority, held by the mint authority PDA, to `new_authority`, or with
/// `None` removes it for good.
#[derive(Accounts)]
pub struct SetMintCloseAuthority {
    #[account(mut)]
    pub mint: InterfaceAccount<Mint>,

    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub token_program: Program<Token2022>,
}

pub fn set_mint_close_authority(
    ctx: Context<SetMintCloseAuthority>,
    new_authority: Option<Address>,
) -> Result {
    let bump_seed = [ctx.accounts.mint_authority.bump];
    let signer_seeds = naclac_lang::prelude::SignerSeeds::new([SEED_MINT_AUTHORITY, &bump_seed]);

    ctx.accounts.token_program.set_extension_authority_signed(
        ctx.accounts.mint.to_cpi_handle_mut(),
        ctx.accounts.mint_authority.to_cpi_handle(),
        ExtensionAuthorityType::CloseMint,
        new_authority.as_ref(),
        &[signer_seeds.signer()],
    )?;

    Ok(())
}
