//! The steps a `batch` can have: one struct per token instruction, holding the instruction's
//! accounts and arguments. A slot the token program writes to takes a `CpiHandleMut`, which
//! `cpi_handles()` gives only for a `mut` account.

use {
    super::{
        bytes::Bytes,
        cover::{Cover, Place},
        BatchSteps,
    },
    crate::{
        cpi::{Covered, CpiList},
        prelude::{msg, Address, CpiHandle, CpiHandleMut, CpiSigner, Result},
        token::{
            initialize_account_data, initialize_mint_data,
            invoke::{
                amount_data, checked_amount_data, send, CheckedAmount, Role, APPROVE,
                APPROVE_CHECKED, BURN, BURN_CHECKED, CLOSE_ACCOUNT, FREEZE_ACCOUNT, MINT_TO,
                MINT_TO_CHECKED, REVOKE, SYNC_NATIVE, THAW_ACCOUNT, TRANSFER_CHECKED,
                WITHDRAW_EXCESS_LAMPORTS,
            },
            set_authority_data, unwrap_lamports_data, AuthorityType,
        },
    },
};

#[inline(always)]
pub(super) fn writable<'s>(handle: &'s CpiHandleMut<'_>) -> (&'s CpiHandle<'s>, Role) {
    let handle: &CpiHandle<'s> = handle;
    (handle, Role::Writable)
}

#[inline(always)]
pub(super) fn readonly<'s>(handle: &'s CpiHandle<'_>) -> (&'s CpiHandle<'s>, Role) {
    (handle, Role::Readonly)
}

#[inline(always)]
pub(super) fn signer<'s>(handle: &'s CpiHandle<'_>) -> (&'s CpiHandle<'s>, Role) {
    (handle, Role::ReadonlySigner)
}

/// `data` with its length, the form of the encoders whose length varies.
#[inline(always)]
pub(super) fn whole<const N: usize>(data: [u8; N]) -> ([u8; N], usize) {
    (data, N)
}

/// The instruction data of one step.
pub(super) trait StepData {
    /// Appends the number of accounts, the length of the data, then the data.
    fn write(&self, accounts: u8, bytes: &mut Bytes<'_>) -> Result<()>;

    /// Passes the data to `send`, for a step sent in a CPI of its own.
    fn with_bytes(&self, send: impl FnOnce(&[u8]) -> Result<()>) -> Result<()>;
}

impl<const N: usize> StepData for ([u8; N], usize) {
    #[inline(always)]
    fn write(&self, accounts: u8, bytes: &mut Bytes<'_>) -> Result<()> {
        let (data, len) = self;
        bytes.extend(&[accounts, *len as u8])?;
        bytes.extend(&data[..*len])
    }

    #[inline(always)]
    fn with_bytes(&self, send: impl FnOnce(&[u8]) -> Result<()>) -> Result<()> {
        let (data, len) = self;
        send(&data[..*len])
    }
}

/// Implements `BatchSteps` for one token instruction: its accounts in the instruction's order,
/// each after its role, then its longest data length and its [`StepData`]. `token_2022` before
/// the step marks an instruction the classic Token program does not have.
macro_rules! impl_step {
    (token_2022 $step:ident, $($rest:tt)+) => {
        impl_step!(@step true, $step, $($rest)+);
    };
    (
        @step $token_2022:literal,
        $step:ident,
        [$($role:ident $account:ident),+],
        $max_len:literal,
        |$this:ident| $data:expr
    ) => {
        impl BatchSteps for $step<'_> {
            const ACCOUNTS: usize = [$(stringify!($account)),+].len();
            const DATA_LEN: usize = $max_len + 2;
            const TOKEN_2022_ONLY: bool = $token_2022;

            #[inline(always)]
            fn sends_nothing(&self) -> bool {
                false
            }

            #[inline(always)]
            fn write_accounts<'s>(
                &'s self,
                mut place: Place,
                batch: &impl Cover,
                accounts: &mut CpiList<'_, 's>,
            ) -> Result<()> {
                $(
                    let (handle, role) = $role(self.$account);
                    let (is_signer, is_writable) = role.flags();
                    let covered = batch.cover(handle, place.take(1));
                    accounts.push(handle, is_writable, is_signer, covered)?;
                )+
                Ok(())
            }

            #[inline(always)]
            fn find(&self, wanted: &CpiHandle<'_>, mut place: Place, before: usize) -> Covered {
                let mut covered = Covered::default();
                $(
                    let (handle, role) = $role(self.$account);
                    if place.take(1).index < before && core::ptr::eq(handle, wanted) {
                        let (_, is_writable) = role.flags();
                        covered.info = true;
                        covered.borrow_check |= is_writable;
                    }
                )+
                covered
            }

            #[inline(always)]
            fn write_data(&self, bytes: &mut Bytes<'_>) -> Result<()> {
                let $this = self;
                StepData::write(&$data, Self::ACCOUNTS as u8, bytes)
            }

            fn send_each(
                &self,
                program: CpiHandle<'_>,
                signer_seeds: &[CpiSigner<'_, '_>],
            ) -> Result<()> {
                msg!(concat!("batch step: ", stringify!($step)));
                let $this = self;
                let accounts = [$($role(self.$account)),+];
                let accounts = accounts.map(|(handle, role)| (*handle, role));
                StepData::with_bytes(&$data, |data| {
                    send(program, accounts, data, signer_seeds)
                })
            }
        }
    };
    ($step:ident, $($rest:tt)+) => {
        impl_step!(@step false, $step, $($rest)+);
    };
}

pub(super) use impl_step;

#[derive(Clone, Copy)]
pub struct TransferCheckedStep<'a> {
    pub from: &'a CpiHandleMut<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub to: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
    pub decimals: u8,
}

impl_step!(
    TransferCheckedStep,
    [writable from, readonly mint, writable to, signer authority],
    10,
    |step| {
        let (amount, decimals) = (step.amount, step.decimals);
        whole(checked_amount_data(TRANSFER_CHECKED, CheckedAmount { amount, decimals }))
    }
);

#[derive(Clone, Copy)]
pub struct MintToStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub to: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
}

impl_step!(
    MintToStep,
    [writable mint, writable to, signer authority],
    9,
    |step| whole(amount_data(MINT_TO, step.amount))
);

/// [`MintToStep`], failing unless the mint has `decimals`.
#[derive(Clone, Copy)]
pub struct MintToCheckedStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub to: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
    pub decimals: u8,
}

impl_step!(
    MintToCheckedStep,
    [writable mint, writable to, signer authority],
    10,
    |step| {
        let (amount, decimals) = (step.amount, step.decimals);
        whole(checked_amount_data(MINT_TO_CHECKED, CheckedAmount { amount, decimals }))
    }
);

#[derive(Clone, Copy)]
pub struct BurnStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub from: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
}

impl_step!(
    BurnStep,
    [writable from, writable mint, signer authority],
    9,
    |step| whole(amount_data(BURN, step.amount))
);

/// [`BurnStep`], failing unless the mint has `decimals`.
#[derive(Clone, Copy)]
pub struct BurnCheckedStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub from: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
    pub decimals: u8,
}

impl_step!(
    BurnCheckedStep,
    [writable from, writable mint, signer authority],
    10,
    |step| {
        let (amount, decimals) = (step.amount, step.decimals);
        whole(checked_amount_data(BURN_CHECKED, CheckedAmount { amount, decimals }))
    }
);

#[derive(Clone, Copy)]
pub struct ApproveStep<'a> {
    pub to: &'a CpiHandleMut<'a>,
    pub delegate: &'a CpiHandle<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
}

impl_step!(
    ApproveStep,
    [writable to, readonly delegate, signer authority],
    9,
    |step| whole(amount_data(APPROVE, step.amount))
);

/// [`ApproveStep`], failing unless `mint` is the account's mint and has `decimals`.
#[derive(Clone, Copy)]
pub struct ApproveCheckedStep<'a> {
    pub to: &'a CpiHandleMut<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub delegate: &'a CpiHandle<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: u64,
    pub decimals: u8,
}

impl_step!(
    ApproveCheckedStep,
    [writable to, readonly mint, readonly delegate, signer authority],
    10,
    |step| {
        let (amount, decimals) = (step.amount, step.decimals);
        whole(checked_amount_data(APPROVE_CHECKED, CheckedAmount { amount, decimals }))
    }
);

#[derive(Clone, Copy)]
pub struct RevokeStep<'a> {
    pub source: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
}

impl_step!(
    RevokeStep,
    [writable source, signer authority],
    1,
    |_step| whole([REVOKE])
);

#[derive(Clone, Copy)]
pub struct CloseAccountStep<'a> {
    pub account: &'a CpiHandleMut<'a>,
    pub destination: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
}

impl_step!(
    CloseAccountStep,
    [writable account, writable destination, signer authority],
    1,
    |_step| whole([CLOSE_ACCOUNT])
);

#[derive(Clone, Copy)]
pub struct SyncNativeStep<'a> {
    pub native_token: &'a CpiHandleMut<'a>,
}

impl_step!(
    SyncNativeStep,
    [writable native_token],
    1,
    |_step| whole([SYNC_NATIVE])
);

#[derive(Clone, Copy)]
pub struct InitializeMintStep<'a> {
    pub mint: &'a CpiHandleMut<'a>,
    pub decimals: u8,
    pub mint_authority: &'a Address,
    pub freeze_authority: Option<&'a Address>,
}

impl_step!(
    InitializeMintStep,
    [writable mint],
    67,
    |step| {
        let (mint_authority, freeze_authority) = (step.mint_authority, step.freeze_authority);
        whole(initialize_mint_data(step.decimals, mint_authority, freeze_authority))
    }
);

/// Initializes `account` as a token account of `mint` held by `owner`.
#[derive(Clone, Copy)]
pub struct InitializeAccountStep<'a> {
    pub account: &'a CpiHandleMut<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub owner: &'a Address,
}

impl_step!(
    InitializeAccountStep,
    [writable account, readonly mint],
    33,
    |step| whole(initialize_account_data(step.owner))
);

#[derive(Clone, Copy)]
pub struct FreezeAccountStep<'a> {
    pub account: &'a CpiHandleMut<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub authority: &'a CpiHandle<'a>,
}

impl_step!(
    FreezeAccountStep,
    [writable account, readonly mint, signer authority],
    1,
    |_step| whole([FREEZE_ACCOUNT])
);

#[derive(Clone, Copy)]
pub struct ThawAccountStep<'a> {
    pub account: &'a CpiHandleMut<'a>,
    pub mint: &'a CpiHandle<'a>,
    pub authority: &'a CpiHandle<'a>,
}

impl_step!(
    ThawAccountStep,
    [writable account, readonly mint, signer authority],
    1,
    |_step| whole([THAW_ACCOUNT])
);

/// Sets one authority of `account_or_mint` to `new_authority`, or clears it when that is `None`.
#[derive(Clone, Copy)]
pub struct SetAuthorityStep<'a> {
    pub account_or_mint: &'a CpiHandleMut<'a>,
    pub current_authority: &'a CpiHandle<'a>,
    pub authority_type: AuthorityType,
    pub new_authority: Option<&'a Address>,
}

impl_step!(
    SetAuthorityStep,
    [writable account_or_mint, signer current_authority],
    35,
    |step| set_authority_data(step.authority_type as u8, step.new_authority)
);

/// Moves the lamports above rent out of a mint, token account or multisig. A wrapped SOL
/// account is refused: use [`UnwrapLamportsStep`].
#[derive(Clone, Copy)]
pub struct WithdrawExcessLamportsStep<'a> {
    pub source: &'a CpiHandleMut<'a>,
    pub destination: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
}

impl_step!(
    WithdrawExcessLamportsStep,
    [writable source, writable destination, signer authority],
    1,
    |_step| whole([WITHDRAW_EXCESS_LAMPORTS])
);

/// Moves `amount` lamports out of a wrapped SOL account, or its whole token balance when
/// `amount` is `None`, leaving the account open.
#[derive(Clone, Copy)]
pub struct UnwrapLamportsStep<'a> {
    pub source: &'a CpiHandleMut<'a>,
    pub destination: &'a CpiHandleMut<'a>,
    pub authority: &'a CpiHandle<'a>,
    pub amount: Option<u64>,
}

impl_step!(
    UnwrapLamportsStep,
    [writable source, writable destination, signer authority],
    10,
    |step| unwrap_lamports_data(step.amount)
);
