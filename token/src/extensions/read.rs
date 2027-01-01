//! Reading extensions off a loaded `InterfaceAccount`. Token-2022 ownership is checked again,
//! because `InterfaceAccount<T>` also accepts the legacy Token program.

use {
    super::{
        tlv::{find_entry, get_extension},
        Extension, GroupMemberPointer, GroupPointer, MetadataPointer, TokenGroup, TokenGroupMember,
    },
    crate::{
        prelude::{
            InterfaceAccount, NaclacAccount, NaclacError, Owner, Result, ToUncheckedAccount,
            TOKEN_2022_PROGRAM_ID,
        },
        token::{Mint, TokenAccount},
    },
};

/// Runs `read` on `account`'s data, through the wrapper itself when it holds the data's borrow.
fn with_account_data<A: NaclacAccount + ToUncheckedAccount, R>(
    account: &A,
    read: impl FnOnce(&[u8]) -> core::result::Result<R, NaclacError>,
) -> Result<R> {
    if let Some(data) = account.held_data() {
        return read(data).map_err(|e| e.into());
    }
    let info = account.to_unchecked_account();
    // SAFETY: `read` gets only the bytes, so it cannot write to the account.
    let data = unsafe { info.read_data() }?;
    read(data).map_err(|e| e.into())
}

fn read_extension<A: NaclacAccount + ToUncheckedAccount + Owner, Ext: Extension>(
    account: &A,
    base_len: usize,
) -> Result<Ext> {
    // Re-check Token-2022 because `InterfaceAccount<T>` also permits legacy Token accounts.
    if account.program_owner() != TOKEN_2022_PROGRAM_ID {
        return Err(NaclacError::ConstraintOwner.into());
    }
    with_account_data(account, |data| get_extension::<Ext>(data, base_len))
}

/// `ExtensionType::TokenMetadata`; variable-length, so it has no `Extension` impl.
pub const TOKEN_METADATA_EXTENSION_TYPE: u16 = 19;

/// Metadata and group-membership mint extensions that do not alter balances or transfer rules.
pub const INFORMATIONAL_MINT_EXTENSIONS: &[u16] = &[
    <MetadataPointer as Extension>::TYPE,
    TOKEN_METADATA_EXTENSION_TYPE,
    <GroupPointer as Extension>::TYPE,
    <TokenGroup as Extension>::TYPE,
    <GroupMemberPointer as Extension>::TYPE,
    <TokenGroupMember as Extension>::TYPE,
];

/// Returns the first TLV entry type not in `allowed`, or `Err` on a malformed region.
pub(super) fn first_extension_outside(
    data: &[u8],
    base_len: usize,
    account_type: u8,
    allowed: &[u16],
) -> core::result::Result<Option<u16>, NaclacError> {
    let found = find_entry(data, base_len, account_type, |entry_type| {
        !allowed.contains(&entry_type)
    })?;
    Ok(found.map(|(entry_type, _)| entry_type))
}

/// The first extension of a mint that is not in `allowed`.
pub(crate) fn first_mint_extension_outside(
    data: &[u8],
    allowed: &[u16],
) -> core::result::Result<Option<u16>, NaclacError> {
    first_extension_outside(data, 82, 1, allowed)
}

fn read_first_extension_outside<A: NaclacAccount + ToUncheckedAccount + Owner>(
    account: &A,
    base_len: usize,
    account_type: u8,
    allowed: &[u16],
) -> Result<Option<u16>> {
    if account.program_owner() != TOKEN_2022_PROGRAM_ID {
        return Ok(None);
    }
    with_account_data(account, |data| {
        first_extension_outside(data, base_len, account_type, allowed)
    })
}

/// Reads a Token-2022 extension off an already-loaded `InterfaceAccount`.
pub trait TokenInterfaceAccountExtensions {
    fn get_extension<Ext: Extension>(&self) -> Result<Ext>;

    /// First extension type not in `allowed`, or `None` (including legacy Token accounts).
    fn first_extension_outside(&self, allowed: &[u16]) -> Result<Option<u16>>;
}

impl TokenInterfaceAccountExtensions for InterfaceAccount<TokenAccount> {
    fn get_extension<Ext: Extension>(&self) -> Result<Ext> {
        read_extension(self, 165)
    }

    fn first_extension_outside(&self, allowed: &[u16]) -> Result<Option<u16>> {
        read_first_extension_outside(self, 165, 2, allowed)
    }
}

impl TokenInterfaceAccountExtensions for InterfaceAccount<Mint> {
    fn get_extension<Ext: Extension>(&self) -> Result<Ext> {
        read_extension(self, 82)
    }

    fn first_extension_outside(&self, allowed: &[u16]) -> Result<Option<u16>> {
        read_first_extension_outside(self, 82, 1, allowed)
    }
}
