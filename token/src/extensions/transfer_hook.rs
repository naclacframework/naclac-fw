//! `TransferHook` (mint) and `TransferHookAccount` (token-account) extensions and their CPIs.

use {
    super::{
        instruction::{pointer_setup_data, pointer_update_data, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::{
        cpi::MAX_CPI_ACCOUNTS,
        prelude::{
            Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Pod, Result, Zeroable,
        },
        token::{
            invoke::{send_counted, CheckedAmount, Role},
            transfer_checked_data, TRANSFER_CHECKED_ROLES,
        },
    },
};

/// The most `extra_accounts` `transfer_checked_with_hook` takes, after the transfer's four.
pub const MAX_TRANSFER_HOOK_EXTRA_ACCOUNTS: usize = MAX_CPI_ACCOUNTS - 4;

/// Raw 64-byte `TransferHook` mint extension (`authority`, `program_id`).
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

/// Accounts for `transfer_checked_with_hook(_signed)`. `extra_accounts` must include the
/// mint's hook program, its `ExtraAccountMetaList` PDA and the accounts that list names.
/// Token-2022 picks the hook's accounts out of these. Each is passed as writable if it is
/// writable in the transaction, and never as a signer. An account whose data the program is
/// holding is passed read-only through `to_cpi_handle()`; for a hook that writes to it, pass
/// `to_cpi_handle_mut()`'s `as_handle()`.
pub struct TransferCheckedWithHookAccounts<'a, 'b> {
    pub from: CpiHandleMut<'b>,
    pub mint: CpiHandle<'b>,
    pub to: CpiHandleMut<'b>,
    pub authority: CpiHandle<'b>,
    pub extra_accounts: &'a [CpiHandle<'b>],
}

#[inline(never)]
fn transfer_checked_with_hook_signed(
    program: CpiHandle<'_>,
    accounts: TransferCheckedWithHookAccounts<'_, '_>,
    amount: u64,
    decimals: u8,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    if accounts.extra_accounts.len() > MAX_TRANSFER_HOOK_EXTRA_ACCOUNTS {
        return Err(NaclacError::TooManyExtraAccounts.into());
    }
    let transfer: [CpiHandle<'_>; 4] = [
        accounts.from.into(),
        accounts.mint,
        accounts.to.into(),
        accounts.authority,
    ];
    let mut metas = [(accounts.mint, Role::Readonly); MAX_CPI_ACCOUNTS];
    let (base, extra) = metas.split_at_mut(4);
    for (slot, account) in base
        .iter_mut()
        .zip(transfer.into_iter().zip(TRANSFER_CHECKED_ROLES))
    {
        *slot = account;
    }
    for (slot, account) in extra.iter_mut().zip(accounts.extra_accounts) {
        let role = if account.can_write() {
            Role::Writable
        } else {
            Role::Readonly
        };
        *slot = (*account, role);
    }
    send_counted(
        program,
        &metas,
        4 + accounts.extra_accounts.len(),
        &transfer_checked_data(CheckedAmount { amount, decimals }),
        signer_seeds,
    )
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

    /// `transfer_checked` that also passes `extra_accounts`, for a mint whose transfer hook
    /// needs them.
    fn transfer_checked_with_hook(
        &self,
        accounts: TransferCheckedWithHookAccounts<'_, '_>,
        amount: u64,
        decimals: u8,
    ) -> Result<()> {
        self.transfer_checked_with_hook_signed(accounts, amount, decimals, &[])
    }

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
