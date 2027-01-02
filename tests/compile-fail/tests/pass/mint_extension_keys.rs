#![allow(unexpected_cfgs)]
// Every Token-2022 extension key of `mint` and `token`, on new and on existing accounts, and the
// keys of their own that can be `None`. A key takes an account, an address, a constant or `None`,
// as its value allows.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

const NAME: &str = "Name";
const MULTIPLIER: f64 = 1.5;
const DELEGATE: Address = Address::new_from_array([7; 32]);
const ALLOWED: [u16; 1] = [TOKEN_METADATA_EXTENSION_TYPE];

#[derive(Accounts)]
pub struct Create {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init,
        payer = payer,
        seeds = [b"fee"],
        bump,
        mint(
            decimals = 6,
            authority = payer,
            freeze_authority = payer,
            token_program = token_program,
            transfer_fee(
                basis_points = 50,
                maximum_fee = 1_000,
                config_authority = None,
                withdraw_withheld_authority = payer
            ),
            close_authority = None,
            default_account_state = AccountState::Initialized,
            non_transferable,
            interest_bearing(rate = -5, rate_authority = payer),
            permanent_delegate = DELEGATE,
            transfer_hook(program_id = DELEGATE, authority = None),
            metadata_pointer(metadata_address = fee_mint, authority = payer),
            group_pointer(group_address = fee_mint, authority = payer),
            group_member_pointer(member_address = DELEGATE, authority = None),
            pausable = payer,
            permissioned_burn = payer,
            metadata(name = NAME, symbol = "SYM", uri = NAME, update_authority = None),
            group(max_size = 10, update_authority = None)
        )
    )]
    pub fee_mint: InterfaceAccount<Mint>,

    #[account(
        init,
        payer = payer,
        seeds = [b"member"],
        bump,
        mint::decimals = 0,
        mint::authority = payer,
        mint::scaled_ui_amount::multiplier = MULTIPLIER,
        mint::scaled_ui_amount::authority = payer,
        mint::group_member::group = fee_mint,
        mint::group_member::group_update_authority = payer,
    )]
    pub member_mint: InterfaceAccount<Mint>,

    #[account(
        init_if_needed,
        payer = payer,
        seeds = [b"maybe"],
        bump,
        mint(
            decimals = 6,
            authority = payer,
            freeze_authority = None,
            close_authority = payer,
            pausable = payer
        )
    )]
    pub maybe_mint: InterfaceAccount<Mint>,

    #[account(
        init,
        payer = payer,
        seeds = [b"vault"],
        bump,
        token(mint = member_mint, authority = payer, immutable_owner)
    )]
    pub vault: InterfaceAccount<TokenAccount>,

    pub token_program: Interface<TokenInterface>,
    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct Check {
    pub authority: Signer,

    #[account(mint(
        transfer_fee(config_authority = None, withdraw_withheld_authority = authority),
        close_authority = None,
        default_account_state = AccountState::Initialized,
        non_transferable,
        interest_bearing(rate_authority = authority),
        permanent_delegate = None,
        transfer_hook(program_id = DELEGATE),
        metadata_pointer(metadata_address = mint),
        group_pointer(authority = authority),
        group_member_pointer(member_address = DELEGATE),
        pausable = None,
        permissioned_burn = authority,
        metadata(update_authority = None),
        group(update_authority = authority),
        allowed_extensions = ALLOWED
    ))]
    pub mint: InterfaceAccount<Mint>,

    #[account(mint(
        decimals = 6,
        authority = None,
        freeze_authority = None,
        scaled_ui_amount(authority = authority)
    ))]
    pub scaled_mint: InterfaceAccount<Mint>,

    #[account(token(
        mint = mint,
        delegate = None,
        close_authority = authority,
        immutable_owner
    ))]
    pub vault: InterfaceAccount<TokenAccount>,

    #[account(mint(
        authority = None,
        allowed_extensions = INFORMATIONAL_MINT_EXTENSIONS,
        metadata(update_authority = None)
    ))]
    pub rest: Remaining<InterfaceAccount<Mint>>,
}

fn main() {}
