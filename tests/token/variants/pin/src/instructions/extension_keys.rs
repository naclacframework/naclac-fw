//! Mints and token accounts whose Token-2022 extensions are written as keys of `mint` and `token`:
//! creating them, checking existing ones, and reading their metadata. Also the keys that check who
//! has a right over an account.

use {
    crate::{
        constants::{SEED_MINT, SEED_MINT_AUTHORITY},
        errors::TokenSuiteError,
        state::MintAuthority,
    },
    naclac_lang::prelude::*,
};

const MEMBER_MINT_EXTENSIONS: &[u16] = &[
    <InterestBearingConfig as Extension>::TYPE,
    <MetadataPointer as Extension>::TYPE,
    <GroupMemberPointer as Extension>::TYPE,
    <TokenGroupMember as Extension>::TYPE,
    TOKEN_METADATA_EXTENSION_TYPE,
];

#[instruction_args]
pub struct CreateExtendedMintArgs {
    pub id: u64,
    pub name: ZcString<64>,
    pub uri: ZcString<200>,
}

/// The mint authority is a PDA, so the metadata and the group take its signature.
#[derive(Accounts)]
#[instruction(args: CreateExtendedMintArgs)]
pub struct CreateExtendedMint {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init,
        payer = payer,
        seeds = [SEED_MINT, &args.id.to_le_bytes()],
        bump,
        mint(
            decimals = 6,
            authority = mint_authority,
            freeze_authority = payer,
            token_program = token_program,
            transfer_fee(
                basis_points = 100,
                maximum_fee = 5_000,
                config_authority = payer,
                withdraw_withheld_authority = None
            ),
            close_authority = payer,
            default_account_state = AccountState::Frozen,
            non_transferable,
            permanent_delegate = payer,
            transfer_hook(program_id = None, authority = payer),
            scaled_ui_amount(multiplier = 2.0, authority = payer),
            pausable = payer,
            permissioned_burn = payer,
            metadata(name = args.name, symbol = "EXT", uri = args.uri, update_authority = payer),
            group(max_size = 2, update_authority = payer)
        )
    )]
    pub mint: InterfaceAccount<Mint>,

    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub token_program: Interface<TokenInterface>,
    pub system_program: Program<System>,
}

pub fn create_extended_mint(
    _ctx: Context<CreateExtendedMint>,
    _args: CreateExtendedMintArgs,
) -> Result {
    Ok(())
}

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct CreateMemberMint {
    #[account(mut)]
    pub payer: Signer,

    #[account(mut)]
    pub group_mint: InterfaceAccount<Mint>,

    #[account(
        init,
        payer = payer,
        seeds = [SEED_MINT, &id.to_le_bytes()],
        bump,
        mint::decimals = 0,
        mint::authority = mint_authority,
        mint::token_program = token_program,
        mint::interest_bearing::rate = 500,
        mint::interest_bearing::rate_authority = payer,
        mint::group_member::group = group_mint,
        mint::group_member::group_update_authority = payer,
        mint::metadata::name = "Member",
        mint::metadata::symbol = "MEM",
        mint::metadata::uri = "https://example.invalid/member.json",
        mint::metadata::update_authority = None
    )]
    pub mint: InterfaceAccount<Mint>,

    #[account(seeds = [SEED_MINT_AUTHORITY], bump)]
    pub mint_authority: Account<MintAuthority>,

    pub token_program: Program<Token2022>,
    pub system_program: Program<System>,
}

pub fn create_member_mint(_ctx: Context<CreateMemberMint>, _id: u64) -> Result {
    Ok(())
}

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct CreateOrCheckMint {
    #[account(mut)]
    pub payer: Signer,

    /// SAFETY: only its address is used, as the mint's close authority.
    pub close_authority: UncheckedAccount,

    #[account(
        init_if_needed,
        payer = payer,
        seeds = [SEED_MINT, &id.to_le_bytes()],
        bump,
        mint(
            decimals = 6,
            authority = payer,
            token_program = token_program,
            close_authority = close_authority
        )
    )]
    pub mint: InterfaceAccount<Mint>,

    pub token_program: Interface<TokenInterface>,
    pub system_program: Program<System>,
}

pub fn create_or_check_mint(_ctx: Context<CreateOrCheckMint>, _id: u64) -> Result {
    Ok(())
}

/// Accepts the mints of [`CreateExtendedMint`] whose authorities are `authority`.
#[derive(Accounts)]
pub struct CheckExtendedMint {
    /// SAFETY: only its address is used, in the checks of `mint`.
    pub authority: UncheckedAccount,

    #[account(mint(
        transfer_fee(config_authority = authority, withdraw_withheld_authority = None),
        close_authority = authority,
        default_account_state = AccountState::Frozen,
        non_transferable,
        permanent_delegate = authority,
        transfer_hook(program_id = None, authority = authority),
        metadata_pointer(metadata_address = mint, authority = None),
        group_pointer(group_address = mint, authority = None),
        scaled_ui_amount(authority = authority),
        pausable = authority,
        permissioned_burn = authority,
        metadata(update_authority = authority),
        group(update_authority = authority)
    ))]
    pub mint: InterfaceAccount<Mint>,
}

pub fn check_extended_mint(_ctx: Context<CheckExtendedMint>) -> Result {
    Ok(())
}

/// Accepts mints with no extensions but those of [`CreateMemberMint`].
#[derive(Accounts)]
pub struct CheckMemberMints {
    /// SAFETY: only its address is used, in the checks of `mints`.
    pub rate_authority: UncheckedAccount,

    #[account(mint(
        allowed_extensions = MEMBER_MINT_EXTENSIONS,
        interest_bearing(rate_authority = rate_authority),
        metadata(update_authority = None)
    ))]
    pub mints: Remaining<InterfaceAccount<Mint>>,
}

pub fn check_member_mints(ctx: Context<CheckMemberMints>) -> Result {
    for mint in ctx.accounts.mints.iter() {
        mint?;
    }
    Ok(())
}

#[instruction_args]
pub struct AddMetadataFieldArgs {
    pub name: ZcString<32>,
    pub key: ZcString<16>,
    pub value: ZcString<16>,
}

#[derive(Accounts)]
pub struct AddMetadataField {
    pub update_authority: Signer,

    #[account(mut)]
    pub mint: InterfaceAccount<Mint>,

    pub token_program: Program<Token2022>,
}

/// Adds the field as the mint's first additional one, then fails unless the reader finds it in the
/// grown account, beside the mint's address, its name and the signer as update authority.
pub fn add_metadata_field(ctx: Context<AddMetadataField>, args: AddMetadataFieldArgs) -> Result {
    ctx.accounts.token_program.update_token_metadata_field(
        ctx.accounts.mint.to_cpi_handle_mut(),
        ctx.accounts.update_authority.to_cpi_handle(),
        Field::Key(args.key.as_str()),
        args.value.as_str(),
    )?;
    let authority = ctx.accounts.update_authority.address();
    let address = ctx.accounts.mint.address();
    let matches = ctx.accounts.mint.with_token_metadata(|metadata| {
        let value = metadata.additional_field(args.key.as_str())?;
        let first = metadata.additional_fields().next().transpose()?;
        Ok(metadata.update_authority == Some(authority)
            && metadata.mint == address
            && metadata.name == args.name.as_str()
            && value == Some(args.value.as_str())
            && first == Some((args.key.as_str(), args.value.as_str())))
    })?;
    if !matches {
        return Err(NaclacError::ConstraintAddress.into());
    }
    Ok(())
}

#[derive(Accounts)]
pub struct CreateFixedOwnerAccount {
    #[account(mut)]
    pub payer: Signer,

    pub mint: InterfaceAccount<Mint>,

    #[account(
        init,
        payer = payer,
        seeds = [b"fixed_owner", mint.address().as_ref()],
        bump,
        token(mint = mint, authority = payer, token_program = token_program, immutable_owner)
    )]
    pub token_account: InterfaceAccount<TokenAccount>,

    pub token_program: Interface<TokenInterface>,
    pub system_program: Program<System>,
}

pub fn create_fixed_owner_account(_ctx: Context<CreateFixedOwnerAccount>) -> Result {
    Ok(())
}

#[derive(Accounts)]
pub struct CheckFixedOwnerAccount {
    #[account(token(immutable_owner))]
    pub token_account: InterfaceAccount<TokenAccount>,
}

pub fn check_fixed_owner_account(_ctx: Context<CheckFixedOwnerAccount>) -> Result {
    Ok(())
}

/// Accepts a mint nobody can mint from or freeze, and a token account of it with no delegate that
/// `closer` can close.
#[derive(Accounts)]
pub struct CheckRights {
    /// SAFETY: only its address is used, in the checks of `token_account`.
    pub closer: UncheckedAccount,

    #[account(mint(authority = None, freeze_authority = None))]
    pub mint: InterfaceAccount<Mint>,

    #[account(token(mint = mint, delegate = None, close_authority = closer))]
    pub token_account: InterfaceAccount<TokenAccount>,
}

pub fn check_rights(_ctx: Context<CheckRights>) -> Result {
    Ok(())
}

/// Keys with an error of the program's own beside keys without one.
#[derive(Accounts)]
pub struct CheckWithOwnErrors {
    /// SAFETY: only its address is used, in the checks of the other accounts.
    pub authority: UncheckedAccount,

    #[account(mint(
        decimals = 6 @ TokenSuiteError::WrongDecimals,
        authority = authority @ TokenSuiteError::WrongMintAuthority,
        freeze_authority = None,
        permanent_delegate = None,
        close_authority = None @ TokenSuiteError::ClosableMint
    ))]
    pub mint: InterfaceAccount<Mint>,

    #[account(token(
        mint = mint @ TokenSuiteError::WrongMint,
        authority = authority,
        delegate = None @ TokenSuiteError::DelegatedAccount
    ))]
    pub token_account: InterfaceAccount<TokenAccount>,
}

pub fn check_with_own_errors(_ctx: Context<CheckWithOwnErrors>) -> Result {
    Ok(())
}

/// A mint and a token account of it, both created without the checks of `init`.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct CreateUnchecked {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init_unchecked,
        payer = payer,
        seeds = [SEED_MINT, &id.to_le_bytes()],
        bump,
        mint(decimals = 6, authority = payer, token_program = token_program)
    )]
    pub mint: InterfaceAccount<Mint>,

    #[account(
        init_unchecked,
        payer = payer,
        seeds = [b"unchecked_token", &id.to_le_bytes()],
        bump,
        token(mint = mint, authority = payer, token_program = token_program)
    )]
    pub token_account: InterfaceAccount<TokenAccount>,

    pub token_program: Interface<TokenInterface>,
    pub system_program: Program<System>,
}

pub fn create_unchecked(_ctx: Context<CreateUnchecked>, _id: u64) -> Result {
    Ok(())
}

/// [`CreateUnchecked`] with extensions on both accounts.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct CreateUncheckedExtended {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init_unchecked,
        payer = payer,
        seeds = [SEED_MINT, &id.to_le_bytes()],
        bump,
        mint(
            decimals = 6,
            authority = payer,
            token_program = token_program,
            close_authority = payer
        )
    )]
    pub mint: InterfaceAccount<Mint>,

    #[account(
        init_unchecked,
        payer = payer,
        seeds = [b"unchecked_token", &id.to_le_bytes()],
        bump,
        token(mint = mint, authority = payer, token_program = token_program, immutable_owner)
    )]
    pub token_account: InterfaceAccount<TokenAccount>,

    pub token_program: Program<Token2022>,
    pub system_program: Program<System>,
}

pub fn create_unchecked_extended(_ctx: Context<CreateUncheckedExtended>, _id: u64) -> Result {
    Ok(())
}
