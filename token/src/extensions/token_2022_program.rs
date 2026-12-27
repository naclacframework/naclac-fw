//! The account types the Token-2022 extension methods exist on.

use crate::{
    prelude::{CpiHandle, Interface, NaclacError, Program, Result, TOKEN_2022_PROGRAM_ID},
    wrappers::{ToAddress, ToCpiHandle, Token2022, TokenInterface},
};

mod sealed {
    pub trait Sealed {}
}

/// An account known to be, or checked to be, the Token-2022 program. Each extension file's
/// trait is implemented for every type that implements this one.
pub trait Token2022Program: sealed::Sealed {
    /// The handle an extension CPI is sent to.
    fn token_2022_handle(&self) -> Result<CpiHandle<'_>>;
}

impl sealed::Sealed for Program<Token2022> {}

impl Token2022Program for Program<Token2022> {
    #[inline(always)]
    fn token_2022_handle(&self) -> Result<CpiHandle<'_>> {
        Ok(self.to_cpi_handle())
    }
}

impl sealed::Sealed for Interface<TokenInterface> {}

impl Token2022Program for Interface<TokenInterface> {
    /// Fails with `ProgramIdMismatch` when the interface account is the legacy Token program.
    #[inline(always)]
    fn token_2022_handle(&self) -> Result<CpiHandle<'_>> {
        let handle = self.to_cpi_handle();
        if handle.address() != TOKEN_2022_PROGRAM_ID {
            return Err(NaclacError::ProgramIdMismatch.into());
        }
        Ok(handle)
    }
}
