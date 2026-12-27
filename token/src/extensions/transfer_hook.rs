//! `TransferHook` (mint) and `TransferHookAccount` (token-account) extensions and their CPIs
//! (`transfer_checked_with_hook` is `solana`-backend only).

#[cfg(not(feature = "pinocchio"))]
use {
    super::tlv::get_extension,
    crate::{
        prelude::{vec, NaclacError, Vec},
        token::{transfer_checked_data, CheckedTransferParams, TRANSFER_CHECKED_ROLES},
        wrappers::ToAddress,
    },
};
use {
    super::{
        instruction::{pointer_setup_data, pointer_update_data, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `TransferHook` mint extension (`authority`, `program_id`).
/// Reading this does not resolve extra hook accounts; use `transfer_checked_with_hook` for CPIs.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferHook(pub [u8; 64]);

unsafe impl Pod for TransferHook {}
unsafe impl Zeroable for TransferHook {}
impl Extension for TransferHook {
    const TYPE: u16 = 14; // ExtensionType::TransferHook
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl TransferHook {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn program_id(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

/// Raw 1-byte `TransferHookAccount` extension (Token-2022 sets `transferring` during hook CPIs).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferHookAccount(pub [u8; 1]);

unsafe impl Pod for TransferHookAccount {}
unsafe impl Zeroable for TransferHookAccount {}
impl Extension for TransferHookAccount {
    const TYPE: u16 = 15; // ExtensionType::TransferHookAccount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

impl TransferHookAccount {
    pub fn transferring(&self) -> bool {
        self.0[0] != 0
    }
}

pub(crate) const TRANSFER_HOOK: u8 = 36;

#[inline(never)]
fn initialize_transfer_hook(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    hook_program_id: Option<&Address>,
) -> Result<()> {
    let data = pointer_setup_data(TRANSFER_HOOK, authority, hook_program_id)?;
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn transfer_hook_update_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    hook_program_id: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = pointer_update_data(TRANSFER_HOOK, hook_program_id)?;
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

/// Accounts for `transfer_checked_with_hook(_signed)` (`solana` backend only;
/// `spl-transfer-hook-interface` requires `solana_account_info::AccountInfo`).
/// `extra_accounts` must include the mint's hook program, its `ExtraAccountMetaList` PDA and
/// the accounts that list names.
#[cfg(not(feature = "pinocchio"))]
pub struct TransferCheckedWithHookAccounts<'a, 'b> {
    pub from: CpiHandleMut<'b>,
    pub mint: CpiHandle<'b>,
    pub to: CpiHandleMut<'b>,
    pub authority: CpiHandle<'b>,
    pub extra_accounts: &'a [CpiHandle<'b>],
}

/// The hook program of the mint whose data is `mint`, `None` if the mint has no hook.
#[cfg(not(feature = "pinocchio"))]
pub(crate) fn mint_hook_program(
    mint: &[u8],
) -> core::result::Result<Option<Address>, NaclacError> {
    match get_extension::<TransferHook>(mint, 82) {
        Ok(hook) => Ok(hook.program_id()),
        Err(NaclacError::ConstraintAccountIsNone) => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(not(feature = "pinocchio"))]
#[inline(never)]
fn transfer_checked_with_hook_signed(
    program: CpiHandle<'_>,
    accounts: TransferCheckedWithHookAccounts<'_, '_>,
    amount: u64,
    decimals: u8,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    // SAFETY: only the bytes are read, and nothing keeps the slice past this statement.
    let hook_program = mint_hook_program(unsafe { accounts.mint.info.read_data() }?)?;

    let mut handles = vec![
        accounts.from.as_handle(),
        accounts.mint,
        accounts.to.as_handle(),
        accounts.authority,
    ];
    let mut instruction = solana_instruction::Instruction {
        program_id: program.address(),
        accounts: handles
            .iter()
            .zip(TRANSFER_CHECKED_ROLES)
            .map(|(handle, role)| {
                let (is_signer, is_writable) = role.flags();
                solana_instruction::AccountMeta {
                    pubkey: handle.address(),
                    is_signer,
                    is_writable,
                }
            })
            .collect(),
        data: transfer_checked_data(CheckedTransferParams { amount, decimals }).into(),
    };
    handles.extend_from_slice(accounts.extra_accounts);

    if let Some(hook_program) = hook_program {
        // SAFETY: the infos live only for this call, while the handles keep the accounts
        // borrowed.
        let infos: Vec<_> = handles
            .iter()
            .map(|handle| unsafe { handle.to_readable_info() })
            .collect();
        let (transfer_infos, additional_infos) = infos.split_at(4);

        ::spl_transfer_hook_interface::onchain::add_extra_accounts_for_execute_cpi(
            &mut instruction,
            &mut Vec::new(),
            &hook_program,
            transfer_infos[0].clone(),
            transfer_infos[1].clone(),
            transfer_infos[2].clone(),
            transfer_infos[3].clone(),
            amount,
            additional_infos,
        )?;
    }

    crate::cpi::invoke_signed(&instruction, &handles, signer_seeds)
}

pub trait TransferHookCpi: Token2022Program {
    /// Initializes `TransferHook` on a mint; call before `initialize_mint`.
    fn initialize_transfer_hook(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        hook_program_id: Option<&Address>,
    ) -> Result<()> {
        initialize_transfer_hook(self.token_2022_handle()?, mint, authority, hook_program_id)
    }

    /// Changes the mint's hook program, signed by the transfer-hook authority.
    fn transfer_hook_update(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        hook_program_id: Option<&Address>,
    ) -> Result<()> {
        self.transfer_hook_update_signed(mint, authority, hook_program_id, &[])
    }

    fn transfer_hook_update_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        hook_program_id: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        transfer_hook_update_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            hook_program_id,
            signer_seeds,
        )
    }

    /// `transfer_checked` that forwards the accounts the mint's hook needs. The hook program
    /// is read from the mint; a mint without one gets a plain `transfer_checked`.
    #[cfg(not(feature = "pinocchio"))]
    fn transfer_checked_with_hook(
        &self,
        accounts: TransferCheckedWithHookAccounts<'_, '_>,
        amount: u64,
        decimals: u8,
    ) -> Result<()> {
        self.transfer_checked_with_hook_signed(accounts, amount, decimals, &[])
    }

    #[cfg(not(feature = "pinocchio"))]
    fn transfer_checked_with_hook_signed(
        &self,
        accounts: TransferCheckedWithHookAccounts<'_, '_>,
        amount: u64,
        decimals: u8,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        transfer_checked_with_hook_signed(
            self.token_2022_handle()?,
            accounts,
            amount,
            decimals,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> TransferHookCpi for P {}
