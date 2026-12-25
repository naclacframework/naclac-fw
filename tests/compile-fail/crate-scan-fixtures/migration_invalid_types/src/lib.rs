//! Must FAIL to build, with one error per struct: each names a `Migration` whose types or
//! position the compiler has to reject. Checked by `tests/diagnostics.rs`.
use naclac_lang::prelude::*;

declare_id!("6queAeH2Cq6WPuq6tpgRFBtFBanSNW3zdc9Y8dm4g7oF");

#[account(discriminator = [1])]
pub struct Old {
    pub value: u64,
}

#[account(discriminator = [1, 2])]
pub struct StartsLikeOld {
    pub value: u64,
}

#[account(discriminator = [2])]
pub struct New {
    pub value: u64,
}

#[account(discriminator = [3])]
pub struct Huge {
    pub bytes: [u8; 4096],
}

type Hidden = Migration<Old, New>;

#[derive(Accounts)]
pub struct SameStart {
    #[account(mut)]
    pub payer: Signer,
    #[account(mut, realloc::payer = payer)]
    pub vault: Migration<Old, StartsLikeOld>,
}

#[derive(Accounts)]
pub struct Foreign {
    #[account(mut)]
    pub payer: Signer,
    #[account(mut, realloc::payer = payer)]
    pub vault: Migration<TokenAccount, New>,
}

#[derive(Accounts)]
pub struct TooLarge {
    #[account(mut)]
    pub payer: Signer,
    #[account(mut, realloc::payer = payer)]
    pub vault: Migration<Old, Huge>,
}

#[derive(Accounts)]
pub struct Alias {
    #[account(mut)]
    pub vault: Hidden,
}

#[derive(Accounts)]
pub struct List {
    #[account(mut)]
    pub vaults: Remaining<Migration<Old, New>>,
}
