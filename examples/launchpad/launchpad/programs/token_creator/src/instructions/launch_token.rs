//! Single-transaction token launch: creates the mint, mints its supply to the
//! payer, seeds an AMM pool against a quote mint and locks the pool's first
//! liquidity shares under `launch_record`, which this program never moves.

use {
    crate::{
        errors::LaunchpadError,
        events::TokenLaunched,
        state::launch_record::{LaunchMintSeeds, LaunchRecord},
    },
    amm_client::{Amm, InitializeCpi, InitializeCpiAccounts},
    naclac_lang::prelude::*,
};

#[instruction_args]
#[derive(Copy)]
pub struct LaunchTokenArgs {
    pub id: u64,
    pub decimals: u8,
    pub name: ZcString<32>,
    pub symbol: ZcString<32>,
    pub uri: ZcString<200>,
    pub amount_token_pool: u64,
    pub amount_token_launcher: u64,
    pub amount_quote: u64,
}

/// `pool_vault_a` and `pool_vault_b` follow the AMM's own order: `pool_vault_a`
/// holds whichever of `mint` and `quote_mint` has the lower address.
#[derive(Accounts)]
#[instruction(args: LaunchTokenArgs)]
pub struct LaunchToken {
    #[account(mut)]
    pub payer: Signer,

    pub quote_mint: InterfaceAccount<Mint>,

    #[account(
        init,
        payer = payer,
        seeds = LaunchRecord::seeds(payer.address(), args.id),
        bump
    )]
    pub launch_record: Account<LaunchRecord>,

    /// SAFETY: the handler creates and initialises this account through
    /// Token-2022 at an address only this program can sign for; it is a raw SPL
    /// `Mint` with no naclac discriminator to check.
    #[account(
        mut,
        seeds = LaunchMintSeeds::seeds(payer.address(), args.id),
        bump
    )]
    pub mint: UncheckedAccount,

    /// SAFETY: the Associated Token program creates and address-checks this
    /// account in the handler; it is a raw SPL token account with no naclac
    /// discriminator to check. The mint is created in this same instruction, so
    /// nobody can create this account first.
    #[account(mut)]
    pub payer_token_account: UncheckedAccount,

    /// SAFETY: the AMM receives this as the depositor token account of
    /// `quote_mint` and checks its mint and its owner.
    #[account(mut)]
    pub payer_quote_account: UncheckedAccount,

    /// SAFETY: created and address-checked by the AMM `initialize` call that
    /// receives it.
    #[account(mut)]
    pub pool_state: UncheckedAccount,

    /// SAFETY: same as `pool_state`.
    #[account(mut)]
    pub pool_vault_a: UncheckedAccount,

    /// SAFETY: same as `pool_state`.
    #[account(mut)]
    pub pool_vault_b: UncheckedAccount,

    /// SAFETY: same as `pool_state`.
    #[account(mut)]
    pub pool_lp_mint: UncheckedAccount,

    /// SAFETY: the payer's LP associated token account, created and
    /// address-checked by the AMM `initialize` call that receives it; its owner
    /// is then reassigned to `launch_record`.
    #[account(mut)]
    pub payer_lp: UncheckedAccount,

    pub token_program: Program<Token2022>,

    /// The AMM's LP mint is always a classic Token mint.
    pub lp_token_program: Program<Token>,

    /// SAFETY: repeats `token_program` or `lp_token_program`, whichever owns the
    /// quote mint.
    #[account(dup)]
    pub quote_token_program: Interface<TokenInterface>,

    pub associated_token_program: Program<AssociatedToken>,
    pub system_program: Program<System>,
    pub amm_program: Program<Amm>,
}

/// The length of a mint whose only extension is a metadata pointer: the base
/// 165 bytes, the account type, then a 4-byte entry header and two addresses.
const MINT_SPACE_AT_CREATE: usize = 165 + 1 + 4 + 64;

/// The length Token-2022 gives the mint once it writes metadata whose name,
/// symbol and URI take `text_len` bytes together: an entry header, the update
/// authority, the mint, three text lengths and the count of extra fields. It
/// never leaves a mint at 355 bytes, the length of a multisig.
fn mint_space_with_metadata(text_len: usize) -> usize {
    let space = MINT_SPACE_AT_CREATE + 4 + 64 + 3 * 4 + 4 + text_len;
    if space == 355 {
        357
    } else {
        space
    }
}

/// Creates the mint with its metadata inside it. `launch_record` is the mint
/// authority and the payer can update the metadata.
fn create_mint(
    accounts: &mut LaunchToken,
    args: LaunchTokenArgs,
    mint_bump: u8,
    launch_record_bump: u8,
) -> Result {
    let (name, symbol, uri) = (args.name.as_str(), args.symbol.as_str(), args.uri.as_str());
    let space = mint_space_with_metadata(name.len() + symbol.len() + uri.len());
    let lamports = Rent::get()?.try_minimum_balance(space)?;
    let token_program = accounts.token_program.address();

    accounts.with_mint_signer(args, mint_bump, |accounts, signer| {
        system_program::create_account_signed(
            accounts.payer.to_cpi_handle_mut(),
            accounts.mint.to_cpi_handle_mut(),
            accounts.system_program.to_cpi_handle(),
            lamports,
            MINT_SPACE_AT_CREATE as u64,
            &token_program,
            signer,
        )
    })?;

    let mint = accounts.mint.address();
    accounts.token_program.initialize_metadata_pointer(
        accounts.mint.to_cpi_handle_mut(),
        None,
        Some(&mint),
    )?;

    let mint_authority = accounts.launch_record.address();
    accounts.token_program.initialize_mint(
        InitializeMintAccounts {
            mint: &mut accounts.mint,
        },
        args.decimals,
        &mint_authority,
        None,
    )?;

    accounts.with_launch_record_signer(args, launch_record_bump, |accounts, signer| {
        let metadata = accounts.mint.to_cpi_handle_mut();
        let mint = metadata.info;
        accounts.token_program.initialize_token_metadata_signed(
            metadata,
            accounts.payer.to_cpi_handle(),
            mint.to_cpi_handle(),
            accounts.launch_record.to_cpi_handle(),
            TokenMetadataInitializeParams { name, symbol, uri },
            signer,
        )
    })
}

/// Creates the payer's associated token account of the new mint.
fn create_payer_token_account(accounts: &mut LaunchToken) -> Result {
    let owner = accounts.payer.to_cpi_handle_mut().info;
    accounts.associated_token_program.create(CreateAtaAccounts {
        payer: &mut accounts.payer,
        associated_token: &mut accounts.payer_token_account,
        authority: &owner,
        mint: &accounts.mint,
        system_program: &accounts.system_program,
        token_program: &accounts.token_program,
    })
}

/// Whether `mint` sorts below `quote_mint`, which makes it the AMM's token A.
/// The AMM requires its token A address to sort below its token B address.
fn mint_sorts_first(mint: &Address, quote_mint: &Address) -> bool {
    let mint: &[u8] = mint.as_ref();
    let quote_mint: &[u8] = quote_mint.as_ref();
    mint < quote_mint
}

pub fn launch_token(ctx: Context<LaunchToken>, args: LaunchTokenArgs) -> Result {
    let id = args.id;
    let amount_token_pool = args.amount_token_pool;
    let amount_token_launcher = args.amount_token_launcher;
    let amount_quote = args.amount_quote;

    let amount_token_total = amount_token_pool
        .checked_add(amount_token_launcher)
        .ok_or(LaunchpadError::Overflow)?;

    let payer_address = ctx.accounts.payer.address();

    create_mint(ctx.accounts, args, ctx.bumps.mint, ctx.bumps.launch_record)?;
    create_payer_token_account(ctx.accounts)?;

    ctx.accounts
        .with_launch_record_signer(args, ctx.bumps.launch_record, |accounts, signer| {
            let cpi = accounts.cpi_handles();
            cpi.token_program.batch_signed(
                (
                    MintToStep {
                        mint: &cpi.mint,
                        to: &cpi.payer_token_account,
                        authority: &cpi.launch_record,
                        amount: amount_token_total,
                    },
                    SetAuthorityStep {
                        account_or_mint: &cpi.mint,
                        current_authority: &cpi.launch_record,
                        authority_type: AuthorityType::MintTokens,
                        new_authority: None,
                    },
                ),
                signer,
            )
        })?;

    let new_token_side = (
        ctx.accounts.mint.to_cpi_handle(),
        ctx.accounts.payer_token_account.to_cpi_handle_mut(),
        ctx.accounts.token_program.to_cpi_handle(),
        amount_token_pool,
    );
    let quote_side = (
        ctx.accounts.quote_mint.to_cpi_handle(),
        ctx.accounts.payer_quote_account.to_cpi_handle_mut(),
        ctx.accounts.quote_token_program.to_cpi_handle(),
        amount_quote,
    );
    let (side_a, side_b) = if mint_sorts_first(
        &ctx.accounts.mint.address(),
        &ctx.accounts.quote_mint.address(),
    ) {
        (new_token_side, quote_side)
    } else {
        (quote_side, new_token_side)
    };

    ctx.accounts.amm_program.initialize(
        InitializeCpiAccounts {
            payer: ctx.accounts.payer.to_cpi_handle_mut(),
            token_a_mint: side_a.0,
            token_b_mint: side_b.0,
            pool_state: ctx.accounts.pool_state.to_cpi_handle_mut(),
            lp_mint: ctx.accounts.pool_lp_mint.to_cpi_handle_mut(),
            vault_a: ctx.accounts.pool_vault_a.to_cpi_handle_mut(),
            vault_b: ctx.accounts.pool_vault_b.to_cpi_handle_mut(),
            depositor_token_a: side_a.1,
            depositor_token_b: side_b.1,
            depositor_lp: ctx.accounts.payer_lp.to_cpi_handle_mut(),
            token_program_a: side_a.2,
            token_program_b: side_b.2,
            lp_token_program: ctx.accounts.lp_token_program.to_cpi_handle(),
            associated_token_program: ctx.accounts.associated_token_program.to_cpi_handle(),
            system_program: ctx.accounts.system_program.to_cpi_handle(),
        },
        id,
        side_a.3,
        side_b.3,
    )?;

    ctx.accounts.lp_token_program.set_authority(
        SetAuthorityAccounts {
            account_or_mint: &mut ctx.accounts.payer_lp,
            current_authority: &ctx.accounts.payer,
        },
        AuthorityType::AccountOwner,
        Some(&ctx.accounts.launch_record.address()),
    )?;

    let launch_record = &mut ctx.accounts.launch_record;
    launch_record.creator = payer_address;
    launch_record.mint = ctx.accounts.mint.address();
    launch_record.amount_token = amount_token_pool;
    launch_record.amount_quote = amount_quote;

    emit!(TokenLaunched {
        id,
        mint: ctx.accounts.mint.address(),
        amount_token: amount_token_pool,
        amount_quote,
    });

    Ok(())
}
