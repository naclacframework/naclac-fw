#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod errors;
pub mod instructions;

use instructions::*;

#[program]
pub mod error_codes {
    pub fn check_amount(ctx: Context<CheckAmount>, amount: u64) -> Result {
        check_amount::check_amount(ctx, amount)
    }

    pub fn check_authority(ctx: Context<CheckAuthority>) -> Result {
        check_authority::check_authority(ctx)
    }

    pub fn require_signer(ctx: Context<RequireSigner>) -> Result {
        require_signer::require_signer(ctx)
    }

    pub fn check_fixed_address(ctx: Context<CheckFixedAddress>) -> Result {
        check_fixed_address::check_fixed_address(ctx)
    }

    pub fn check_custom_constraint(ctx: Context<CheckCustomConstraint>) -> Result {
        check_custom_constraint::check_custom_constraint(ctx)
    }
}
