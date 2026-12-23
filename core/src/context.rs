//! The traits `#[derive(Accounts)]`, `#[program]` and `#[event_cpi]` implement, and the
//! `Context` a handler receives.

use crate::prelude::{AccountType, Address};

pub trait Bumps {
    type BumpsStruct: Clone + Copy;
}

/// `NEEDS_EVENT_CPI` is ORed in const-eval by `#[program]` to enable event-CPI dispatch.
pub trait EventCpiAccounts {
    const NEEDS_EVENT_CPI: bool;
}

/// Supplies the reserved self-CPI dispatch tag at the program's discriminator width.
pub trait EventCpiTag {
    const EVENT_DISPATCH_TAG: &'static [u8];
}

/// Accessor for `#[event_cpi]`-injected fields so `emit_cpi!` avoids naming them.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: `emit_cpi!` needs the handler's accounts struct to carry \
               `#[event_cpi]`",
    label = "`{Self}` is not annotated with `#[event_cpi]`",
    note = "put `#[event_cpi]` directly above `#[derive(Accounts)]` on `{Self}`; it injects the \
            `event_authority` and `program` accounts the self-CPI needs"
)]
pub trait EventCpiAuthority: Bumps + 'static {
    fn event_authority(&self) -> &crate::prelude::UncheckedAccount;
    fn event_authority_bump(bumps: &Self::BumpsStruct) -> u8;
}

pub type ValidationResult<P, B> = core::result::Result<(P, B), crate::prelude::ProgramError>;

/// Runs one step of `load_and_validate`. The step's own `?` returns from here, so the caller can
/// forget the accounts it already loaded: a failed load ends the instruction, and releasing their
/// borrows would only add code to the program.
#[doc(hidden)]
#[inline(always)]
pub fn load_step<T>(
    step: impl FnOnce() -> core::result::Result<T, crate::prelude::ProgramError>,
) -> core::result::Result<T, crate::prelude::ProgramError> {
    step()
}

pub trait LoadableAccounts<'a>: Bumps {
    type Payload;

    /// `__NACLAC_IX_DISC_LEN` is the offset where instruction arguments begin.
    fn load_and_validate<const __NACLAC_IX_DISC_LEN: usize>(
        program_id: &Address,
        accounts: &'a [AccountType],
        instruction_data: &[u8],
        __duplicates: Option<&crate::prelude::DuplicateSlots>,
    ) -> ValidationResult<Self::Payload, Self::BumpsStruct>;

    fn as_mut_payload(payload: &mut Self::Payload) -> &mut Self;

    /// Runs after handler success: `realloc`, bump write-back, saves, and `close`.
    fn teardown_payload(
        payload: &mut Self::Payload,
        program_id: &Address,
        bumps: &Self::BumpsStruct,
    ) -> Result<(), crate::prelude::ProgramError>;
}

/// Handler context borrowing the accounts struct only for the handler call.
pub struct Context<'a, T: Bumps> {
    pub program_id: &'a Address,
    pub accounts: &'a mut T,
    pub bumps: T::BumpsStruct,
}

impl<'a, T: Bumps> Context<'a, T> {
    #[inline(always)]
    pub fn new(program_id: &'a Address, accounts: &'a mut T, bumps: T::BumpsStruct) -> Self {
        Self {
            program_id,
            accounts,
            bumps,
        }
    }
}
