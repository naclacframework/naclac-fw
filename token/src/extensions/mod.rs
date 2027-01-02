//! Token-2022 extensions: reading their TLV entries, sizing accounts for them and their CPIs,
//! in files named after each extension.

mod account_size;
mod instruction;
mod read;
mod tlv;

pub mod cpi_guard;
pub mod default_account_state;
pub mod extension_authority;
pub mod group_member_pointer;
pub mod group_pointer;
pub mod immutable_owner;
pub mod interest_bearing_mint;
pub mod memo_transfer;
pub mod metadata_pointer;
pub mod mint_close_authority;
pub mod non_transferable;
pub mod pausable;
pub mod permanent_delegate;
pub mod permissioned_burn;
pub mod reallocate;
pub mod scaled_ui_amount;
pub mod token_2022_program;
pub mod token_group;
pub mod token_metadata;
pub mod token_metadata_reader;
pub mod transfer_fee;
pub mod transfer_hook;

use tlv::{read_optional_address, read_u16, read_u64};
pub(crate) use {
    account_size::token_account_space,
    instruction::pointer_setup_data,
    tlv::{find_mint_entry, find_token_account_entry, EXTENSION_BASE_OFFSET},
};
pub use {
    cpi_guard::*, default_account_state::*, extension_authority::*, group_member_pointer::*,
    group_pointer::*, immutable_owner::*, interest_bearing_mint::*, memo_transfer::*,
    metadata_pointer::*, mint_close_authority::*, non_transferable::*, pausable::*,
    permanent_delegate::*, permissioned_burn::*, read::*, reallocate::*, scaled_ui_amount::*,
    tlv::Extension, token_2022_program::*, token_group::*, token_metadata::*,
    token_metadata_reader::*, transfer_fee::*, transfer_hook::*,
};

#[cfg(kani)]
#[path = "../../kani/extensions/mod.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/extensions/mod.rs"]
mod tests;
