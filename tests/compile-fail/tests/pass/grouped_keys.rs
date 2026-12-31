#![allow(unexpected_cfgs)]
// `namespace(key = value)` is accepted wherever `namespace::key = value` is, and both can be used
// in one struct.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[account]
pub struct Counter {
    pub value: u64,
}

mod min_value {
    use {super::Counter, naclac_lang::prelude::*};

    #[constraint_args]
    #[derive(Default)]
    pub struct Args {
        pub min: Option<u64>,
    }

    pub struct Constraint;

    pub const RULES: ConstraintRules = ConstraintRules { rules: &[] };

    impl AccountConstraint<Account<Counter>> for Constraint {
        type Args<'a> = Args;

        fn check(
            account: &Account<Counter>,
            args: &Args,
        ) -> core::result::Result<(), NaclacError> {
            match args.min {
                Some(min) if account.value >= min => Ok(()),
                _ => Err(NaclacError::Unauthorized),
            }
        }
    }
}

#[derive(Accounts)]
pub struct Create {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init,
        payer = payer,
        seeds = [b"mint"],
        bump,
        mint(decimals = 6, authority = payer, token_program = token_program),
    )]
    pub mint: Account<Mint>,

    #[account(init, payer = payer, associated_token(mint = mint, authority = payer))]
    pub ata: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub associated_token_program: Program<AssociatedToken>,
    pub system_program: Program<System>,
}

#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct Update {
    #[account(mut)]
    pub payer: Signer,

    pub mint: Account<Mint>,

    #[account(mut, token(mint = mint, authority = payer))]
    pub vault: Account<TokenAccount>,

    #[account(mut, token::mint = mint, token(authority = payer))]
    pub other_vault: Account<TokenAccount>,

    #[account(mut, realloc(space = new_space as usize, payer = payer))]
    pub resized: Account<Counter>,

    #[account(min_value(min = 10))]
    pub counter: Account<Counter>,

    pub system_program: Program<System>,

    #[account(token(mint = mint, authority = payer))]
    pub rest: Remaining<Account<TokenAccount>>,
}

#[derive(Accounts)]
pub struct Vaults {
    pub owner: Signer,
    pub mint: Account<Mint>,
    #[account(mut, token(mint = mint, authority = owner))]
    pub vault: Account<TokenAccount>,
}

#[derive(Accounts)]
pub struct TakesGroup {
    #[account(group)]
    pub vaults: Vaults,
    #[account(token(mint = vaults.mint, authority = vaults.owner))]
    pub other: Account<TokenAccount>,
}

fn main() {}
