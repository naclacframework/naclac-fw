#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod errors;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod token_zc {
    pub fn init_mint_authority(ctx: Context<InitMintAuthority>) -> Result {
        init_mint_authority::init_mint_authority(ctx)
    }

    pub fn create_extended_mint(
        ctx: Context<CreateExtendedMint>,
        args: CreateExtendedMintArgs,
    ) -> Result {
        extension_keys::create_extended_mint(ctx, args)
    }

    pub fn create_member_mint(ctx: Context<CreateMemberMint>, id: u64) -> Result {
        extension_keys::create_member_mint(ctx, id)
    }

    pub fn create_or_check_mint(ctx: Context<CreateOrCheckMint>, id: u64) -> Result {
        extension_keys::create_or_check_mint(ctx, id)
    }

    pub fn check_extended_mint(ctx: Context<CheckExtendedMint>) -> Result {
        extension_keys::check_extended_mint(ctx)
    }

    pub fn check_member_mints(ctx: Context<CheckMemberMints>) -> Result {
        extension_keys::check_member_mints(ctx)
    }

    pub fn add_metadata_field(
        ctx: Context<AddMetadataField>,
        args: AddMetadataFieldArgs,
    ) -> Result {
        extension_keys::add_metadata_field(ctx, args)
    }

    pub fn create_fixed_owner_account(ctx: Context<CreateFixedOwnerAccount>) -> Result {
        extension_keys::create_fixed_owner_account(ctx)
    }

    pub fn check_fixed_owner_account(ctx: Context<CheckFixedOwnerAccount>) -> Result {
        extension_keys::check_fixed_owner_account(ctx)
    }

    pub fn check_rights(ctx: Context<CheckRights>) -> Result {
        extension_keys::check_rights(ctx)
    }

    pub fn check_with_own_errors(ctx: Context<CheckWithOwnErrors>) -> Result {
        extension_keys::check_with_own_errors(ctx)
    }

    pub fn create_unchecked(ctx: Context<CreateUnchecked>, id: u64) -> Result {
        extension_keys::create_unchecked(ctx, id)
    }

    pub fn create_unchecked_extended(ctx: Context<CreateUncheckedExtended>, id: u64) -> Result {
        extension_keys::create_unchecked_extended(ctx, id)
    }

    pub fn create_mint(
        ctx: Context<CreateMint>,
        id: u64,
        decimals: u8,
    ) -> Result {
        create_mint::create_mint(ctx, id, decimals)
    }

    pub fn create_mint_with_freeze(
        ctx: Context<CreateMintWithFreeze>,
        id: u64,
        decimals: u8,
    ) -> Result {
        create_mint_with_freeze::create_mint_with_freeze(ctx, id, decimals)
    }

    pub fn check_vault_constraints(ctx: Context<CheckVaultConstraints>) -> Result {
        check_vault_constraints::check_vault_constraints(ctx)
    }

    pub fn check_vault_unchecked(ctx: Context<CheckVaultUnchecked>) -> Result {
        check_vault_unchecked::check_vault_unchecked(ctx)
    }

    pub fn check_remaining_vaults(ctx: Context<CheckRemainingVaults>) -> Result {
        check_remaining_vaults::check_remaining_vaults(ctx)
    }

    pub fn check_remaining_vaults_unchecked(
        ctx: Context<CheckRemainingVaultsUnchecked>,
    ) -> Result {
        check_remaining_vaults::check_remaining_vaults_unchecked(ctx)
    }

    pub fn check_vault_program(ctx: Context<CheckVaultProgram>) -> Result {
        check_vault_program::check_vault_program(ctx)
    }

    pub fn check_mint_freeze_authority(ctx: Context<CheckMintFreezeAuthority>) -> Result {
        check_mint_freeze_authority::check_mint_freeze_authority(ctx)
    }

    pub fn mint_to_vault(ctx: Context<MintToVault>, amount: u64) -> Result {
        mint_to_vault::mint_to_vault(ctx, amount)
    }

    pub fn transfer_tokens(ctx: Context<TransferTokens>, amount: u64) -> Result {
        transfer_tokens::transfer_tokens(ctx, amount)
    }

    pub fn create_ata(ctx: Context<CreateAssociatedTokenAccount>) -> Result {
        create_ata::create_ata(ctx)
    }

    pub fn create_ata_idempotent(ctx: Context<CreateAssociatedTokenAccountIdempotent>) -> Result {
        create_ata_idempotent::create_ata_idempotent(ctx)
    }

    pub fn init_sized_vault(ctx: Context<InitSizedVault>) -> Result {
        init_sized_vault::init_sized_vault(ctx)
    }

    pub fn check_ata_constraints(ctx: Context<CheckAtaConstraints>, ata_bump: u8) -> Result {
        check_ata_constraints::check_ata_constraints(ctx, ata_bump)
    }

    pub fn burn_vault_tokens(ctx: Context<BurnVaultTokens>, amount: u64) -> Result {
        burn_vault_tokens::burn_vault_tokens(ctx, amount)
    }

    pub fn set_mint_authority(ctx: Context<SetMintAuthority>, authority_type: u8) -> Result {
        set_mint_authority::set_mint_authority(ctx, authority_type)
    }

    pub fn freeze_vault_account(ctx: Context<FreezeVaultAccount>) -> Result {
        freeze_vault_account::freeze_vault_account(ctx)
    }

    pub fn thaw_vault_account(ctx: Context<ThawVaultAccount>) -> Result {
        thaw_vault_account::thaw_vault_account(ctx)
    }

    pub fn approve_vault_delegate(ctx: Context<ApproveVaultDelegate>, amount: u64) -> Result {
        approve_vault_delegate::approve_vault_delegate(ctx, amount)
    }

    pub fn revoke_vault_delegate(ctx: Context<RevokeVaultDelegate>) -> Result {
        revoke_vault_delegate::revoke_vault_delegate(ctx)
    }

    pub fn close_vault_account(ctx: Context<CloseVaultAccount>) -> Result {
        close_vault_account::close_vault_account(ctx)
    }

    pub fn transfer_tokens_checked(
        ctx: Context<TransferTokensChecked>,
        amount: u64,
        decimals: u8,
    ) -> Result {
        transfer_tokens_checked::transfer_tokens_checked(ctx, amount, decimals)
    }

    pub fn create_mint2022(
        ctx: Context<CreateMint2022>,
        id: u64,
        decimals: u8,
    ) -> Result {
        create_mint2022::create_mint2022(ctx, id, decimals)
    }

    pub fn mint_to_vault2022(ctx: Context<MintToVault2022>, amount: u64) -> Result {
        mint_to_vault2022::mint_to_vault2022(ctx, amount)
    }

    pub fn transfer_tokens2022(ctx: Context<TransferTokens2022>, amount: u64) -> Result {
        transfer_tokens2022::transfer_tokens2022(ctx, amount)
    }

    pub fn create_mint2022_with_transfer_hook(
        ctx: Context<CreateMint2022WithTransferHook>,
        args: CreateMint2022WithTransferHookArgs,
    ) -> Result {
        create_mint2022_with_transfer_hook::create_mint2022_with_transfer_hook(ctx, args)
    }

    pub fn exercise_transfer_checked_with_hook(
        ctx: Context<ExerciseTransferCheckedWithHook>,
        amount: u64,
        decimals: u8,
    ) -> Result {
        exercise_transfer_checked_with_hook::exercise_transfer_checked_with_hook(ctx, amount, decimals)
    }

    pub fn exercise_batch(ctx: Context<ExerciseBatch>, mode: u8, amount: u64) -> Result {
        exercise_batch::exercise_batch(ctx, mode, amount)
    }

    pub fn exercise_checked_calls(ctx: Context<ExerciseCheckedCalls>, decimals: u8) -> Result {
        exercise_checked_calls::exercise_checked_calls(ctx, decimals)
    }

    pub fn exercise_lamport_calls(ctx: Context<ExerciseLamportCalls>, partial: u64) -> Result {
        exercise_lamport_calls::exercise_lamport_calls(ctx, partial)
    }
}
