use naclac_lang::prelude::*;
use pump_amm_client::instructions::{TransferCreatorFeesToPumpV2Cpi, TransferCreatorFeesToPumpV2CpiAccounts};
use pump_amm_client::PumpAmm;
use pump_client::instructions::{DistributeCreatorFeesV2Cpi, DistributeCreatorFeesV2CpiAccounts, DistributeCreatorFeesV2CpiCall};
use pump_client::Pump;
use crate::constants::{
    AMM_CREATOR_VAULT_AUTHORITY_SEED, BONDING_CURVE_SEED, PUMP_AMM_PROGRAM_ID, PUMP_CREATOR_VAULT_SEED,
    PUMP_FEES_AUTHORITY_SEED, PUMP_GLOBAL_SEED, MAX_SHAREHOLDERS, PUMP_PROGRAM_ID, SHARING_CONFIG_SEED,
};
use crate::errors::FeesError;
use crate::events::UpdateFeeSharesEvent;
use crate::state::{BondingCurve, Global, Shareholder, SharingConfig};
use crate::systems::validate_shareholders;

// `authority` must equal `sharing_config.admin` — confirmed empirically via
// `reference/fee-tier-probe/src/bin/probe12.rs` against the real bytecode:
// signing with `sharing_config.admin` (and a deliberately different
// `global.admin_set_creator_authority`) passes the check and reaches the CPI
// chain; signing with `global.admin_set_creator_authority` instead fails
// immediately with `NotAuthorized`, before any CPI runs. So despite sharing
// `reset_fee_sharing_config`'s payout handler, `update_fee_shares(_v2)` does
// NOT share its authorization source.
#[derive(Accounts)]
#[instruction(bonding_curve_bump: u8, pump_creator_vault_bump: u8, coin_creator_vault_authority_bump: u8)]
pub struct UpdateFeeSharesV2 {
    #[account(mut)]
    pub authority: Signer,

    #[account(seeds = [PUMP_GLOBAL_SEED], seeds::program = PUMP_PROGRAM_ID, owner = PUMP_PROGRAM_ID)]
    pub global: Account<Global>,

    /// SAFETY: only used as PDA seed material for `bonding_curve`/`sharing_config`
    /// below, never read or invoked.
    pub mint: UncheckedAccount,

    #[account(
        mut,
        seeds = [SHARING_CONFIG_SEED, mint.address().as_ref()],
        bump = sharing_config.bump,
    )]
    pub sharing_config: Account<SharingConfig>,

    #[account(
        seeds = [BONDING_CURVE_SEED, mint.address().as_ref()],
        seeds::program = PUMP_PROGRAM_ID,
        bump = bonding_curve_bump,
        owner = PUMP_PROGRAM_ID,
    )]
    pub bonding_curve: Account<BondingCurve>,

    /// SAFETY: the `seeds`/`bump`/`seeds::program` constraint already verifies its
    /// address; it's a lamport-only PDA under `pump` (no stored data from this
    /// program's perspective), only ever a CPI target below, never deserialized.
    #[account(
        mut,
        seeds = [PUMP_CREATOR_VAULT_SEED, sharing_config.address().as_ref()],
        seeds::program = PUMP_PROGRAM_ID,
        bump = pump_creator_vault_bump,
    )]
    pub pump_creator_vault: UncheckedAccount,

    /// SAFETY: only touched by the non-native-quote path, which this scoped
    /// pass doesn't implement.
    #[account(mut)]
    pub pump_creator_vault_ata: UncheckedAccount,

    pub system_program: Program<System>,
    pub pump_program: Program<Pump>,
    pub pump_amm_program: Program<PumpAmm>,

    /// SAFETY: only checked against `WSOL_MINT` inside the nested CPI targets
    /// below; the non-native path isn't implemented in this scoped pass.
    pub quote_mint: UncheckedAccount,
    pub token_program: Program<Token>,
    pub associated_token_program: Program<AssociatedToken>,

    /// SAFETY: the `seeds`/`bump`/`seeds::program` constraint already verifies its
    /// address; it's a lamport-only PDA authority under `pump_amm` (no stored data
    /// from this program's perspective), only ever a CPI signer/target below,
    /// never deserialized.
    #[account(
        mut,
        seeds = [AMM_CREATOR_VAULT_AUTHORITY_SEED, sharing_config.address().as_ref()],
        seeds::program = PUMP_AMM_PROGRAM_ID,
        bump = coin_creator_vault_authority_bump,
    )]
    pub coin_creator_vault_authority: UncheckedAccount,

    /// SAFETY: only a CPI passthrough — deserialized and mutated by the nested
    /// `pump_amm::transfer_creator_fees_to_pump_v2` CPI target, never read here.
    #[account(mut)]
    pub coin_creator_vault_ata: UncheckedAccount,

    /// SAFETY: only used as the signed-CPI proof-of-origin for
    /// `pump::distribute_creator_fees_v2` below — the `seeds`/`bump`
    /// constraint already verifies its address, and it's never itself a
    /// signer of *this* instruction (it's signed by us, via our own seeds,
    /// only on the outgoing CPI).
    #[account(seeds = [PUMP_FEES_AUTHORITY_SEED], bump)]
    pub pump_fees_authority: UncheckedAccount,

    /// SAFETY: the current shareholders; the handler checks their count and
    /// forwards them to the `distribute_creator_fees_v2` CPI, which checks each
    /// address against the sharing config.
    pub shareholders: Remaining<UncheckedAccount>,
}

/// Sets the final, one-shot shareholder list on `sharing_config`. Before applying
/// it: (1) CPIs into `pump_amm` to sweep any AMM-side coin-creator fees into the
/// bonding-curve vault, (2) CPIs into `pump::distribute_creator_fees_v2` to pay out
/// any currently pending bonding-curve creator fees to the *current* (pre-update)
/// shareholder list, then (3) overwrites `sharing_config.shareholders` and sets
/// `admin_revoked = true` so no further call can succeed.
pub fn update_fee_shares_v2(
    ctx: Context<UpdateFeeSharesV2>,
    bonding_curve_bump: u8,
    pump_creator_vault_bump: u8,
    coin_creator_vault_authority_bump: u8,
    shareholders: ZcVec<Shareholder>,
) -> Result {
    require!(
        ctx.accounts.authority.address() == ctx.accounts.sharing_config.admin,
        FeesError::NotAuthorized
    );
    require!(
        ctx.accounts.sharing_config.version != 1,
        FeesError::InvalidSharingConfig
    );
    require!(
        ctx.accounts.sharing_config.admin_revoked == 0,
        FeesError::FeeSharesAlreadyUpdated
    );

    let new_shareholders: Vec<Shareholder> = shareholders.iter().collect();
    validate_shareholders(&new_shareholders)?;

    let current_shareholders_len = ctx.accounts.sharing_config.shareholders_len as usize;
    require!(
        ctx.accounts.shareholders.as_slice().len() == current_shareholders_len,
        FeesError::NotEnoughRemainingAccounts
    );

    ctx.accounts.pump_amm_program.transfer_creator_fees_to_pump_v2(
        TransferCreatorFeesToPumpV2CpiAccounts {
            payer: ctx.accounts.authority.to_cpi_handle_mut(),
            quote_mint: ctx.accounts.quote_mint.to_cpi_handle(),
            token_program: ctx.accounts.token_program.to_cpi_handle(),
            system_program: ctx.accounts.system_program.to_cpi_handle(),
            associated_token_program: ctx.accounts.associated_token_program.to_cpi_handle(),
            coin_creator: ctx.accounts.sharing_config.to_cpi_handle(),
            coin_creator_vault_authority: ctx.accounts.coin_creator_vault_authority.to_cpi_handle_mut(),
            coin_creator_vault_ata: ctx.accounts.coin_creator_vault_ata.to_cpi_handle_mut(),
            pump_creator_vault: ctx.accounts.pump_creator_vault.to_cpi_handle_mut(),
            pump_creator_vault_ata: ctx.accounts.pump_creator_vault_ata.to_cpi_handle_mut(),
        },
        coin_creator_vault_authority_bump,
        pump_creator_vault_bump,
    )?;

    let mut remaining_for_distribute: Vec<(UncheckedAccount, bool, bool)> =
        Vec::with_capacity(current_shareholders_len);
    for account in ctx.accounts.shareholders.as_slice() {
        remaining_for_distribute.push((*account, true, false));
    }

    let pump_fees_authority_signer_seeds: &[&[u8]] =
        &[PUMP_FEES_AUTHORITY_SEED, &[ctx.bumps.pump_fees_authority]];
    let pump_fees_authority_signer: &[&[&[u8]]] = &[pump_fees_authority_signer_seeds];
    ctx.accounts.pump_program.distribute_creator_fees_v2_with_remaining_accounts(
        DistributeCreatorFeesV2CpiCall {
            accounts: DistributeCreatorFeesV2CpiAccounts {
                payer: ctx.accounts.authority.to_cpi_handle_mut(),
                mint: ctx.accounts.mint.to_cpi_handle(),
                bonding_curve: ctx.accounts.bonding_curve.to_cpi_handle(),
                sharing_config: ctx.accounts.sharing_config.to_cpi_handle(),
                creator_vault: ctx.accounts.pump_creator_vault.to_cpi_handle_mut(),
                system_program: ctx.accounts.system_program.to_cpi_handle(),
                creator_vault_quote_token_account: ctx.accounts.pump_creator_vault_ata.to_cpi_handle_mut(),
                quote_mint: ctx.accounts.quote_mint.to_cpi_handle(),
                quote_token_program: ctx.accounts.token_program.to_cpi_handle(),
                associated_token_program: ctx.accounts.associated_token_program.to_cpi_handle(),
                pump_fees_authority: ctx.accounts.pump_fees_authority.to_cpi_handle(),
            },
            bonding_curve_bump,
            creator_vault_bump: pump_creator_vault_bump,
            initialize_ata: Bool::from(false),
            signer_seeds: pump_fees_authority_signer,
            remaining_accounts: &remaining_for_distribute,
        },
    )?;

    let timestamp = unix_timestamp()?;
    let sharing_config_address = ctx.accounts.sharing_config.address();
    let mint_address = ctx.accounts.mint.address();
    let admin = ctx.accounts.sharing_config.admin;

    let sharing_config = &mut ctx.accounts.sharing_config;
    for (i, shareholder) in new_shareholders.iter().enumerate() {
        sharing_config.shareholders[i] = *shareholder;
    }
    sharing_config.shareholders_len = new_shareholders.len() as u32;
    sharing_config.admin_revoked = 1;
    let version = sharing_config.version;

    let mut event_shareholders = FixedVec::<Shareholder, MAX_SHAREHOLDERS>::new();
    event_shareholders.try_set_from_slice(&new_shareholders)?;

    emit!(UpdateFeeSharesEvent {
        timestamp,
        mint: mint_address,
        sharing_config: sharing_config_address,
        admin,
        new_shareholders: event_shareholders,
        version,
    });

    Ok(())
}
