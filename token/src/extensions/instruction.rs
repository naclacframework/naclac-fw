//! What the extension instructions share: their account shapes and the encodings several of
//! them use. Each instruction's data is built on the stack and sent with one body for both
//! runtimes.

use crate::{
    prelude::{Address, NaclacError, Result},
    token::invoke::Role,
};

pub(crate) use crate::token::invoke::send_as;

/// `[target]`: how an extension is set up, before the account is initialized.
pub(crate) const SETUP: [Role; 1] = [Role::Writable];

/// `[target, authority]`: how an extension is changed by its authority or owner.
pub(crate) const AUTHORIZED: [Role; 2] = [Role::Writable, Role::ReadonlySigner];

/// The 32 bytes of an optional address, all zeros for `None`. `Some` of the zero address is
/// refused: Token-2022 cannot tell the two apart.
pub(crate) fn optional_address(address: Option<&Address>) -> Result<[u8; 32]> {
    let mut bytes = [0u8; 32];
    if let Some(address) = address {
        bytes.copy_from_slice(address.as_ref());
        if bytes == [0u8; 32] {
            return Err(NaclacError::InvalidInstructionData.into());
        }
    }
    Ok(bytes)
}

/// `[discriminator, 0, authority, address]`: the setup of a pointer or hook extension.
pub(crate) fn pointer_setup_data(
    discriminator: u8,
    authority: Option<&Address>,
    address: Option<&Address>,
) -> Result<[u8; 66]> {
    let mut data = [0u8; 66];
    data[0] = discriminator;
    data[2..34].copy_from_slice(&optional_address(authority)?);
    data[34..66].copy_from_slice(&optional_address(address)?);
    Ok(data)
}

/// `[discriminator, 1, address]`: the change of a pointer or hook extension.
pub(crate) fn pointer_update_data(
    discriminator: u8,
    address: Option<&Address>,
) -> Result<[u8; 34]> {
    let mut data = [0u8; 34];
    data[0] = discriminator;
    data[1] = 1;
    data[2..34].copy_from_slice(&optional_address(address)?);
    Ok(data)
}
