//! `emit_cpi`, which records an event by a self-CPI signed by the program's event authority,
//! and the `EventCpiPayload` trait every `#[event]` type implements for it.

/// Implemented by `#[event]`: passes `tag ++ discriminator ++ encoded fields` to `send`,
/// using the stack for fixed-size encodings and one heap buffer for dynamic ones.
pub trait EventCpiPayload {
    fn with_cpi_payload<R>(&self, tag: &[u8], send: impl FnOnce(&[u8]) -> R) -> R;
}

/// Emits `event` via self-CPI signed by the `event_authority` PDA.
/// Returns `()` because the runtime aborts the program on any CPI failure.
#[cfg(not(feature = "pinocchio"))]
pub fn emit_cpi<
    A: crate::prelude::EventCpiAuthority + crate::prelude::EventCpiTag,
    T: EventCpiPayload,
>(
    ctx: &crate::prelude::Context<A>,
    event: &T,
) {
    let event_authority = ctx.accounts.event_authority();
    let bump = A::event_authority_bump(&ctx.bumps);
    event.with_cpi_payload(A::EVENT_DISPATCH_TAG, |data| {
        use crate::cpi::stable::{invoke_signed_raw, StableAccountMeta, StableInstruction};
        // The sole account is read-only, so writable `RefCell` borrow checks are a no-op here.
        let accounts = [StableAccountMeta {
            pubkey: event_authority.address(),
            is_signer: true,
            is_writable: false,
        }];
        let instruction = StableInstruction::new(*ctx.program_id, &accounts, data);
        let unchecked_accounts = [unsafe { event_authority.to_lifetime() }];
        invoke_signed_raw(
            &instruction,
            &unchecked_accounts,
            &[&[b"__event_authority", &[bump]]],
        )
        .unwrap_or_else(|_| panic!("event self-CPI returned an error code"))
    })
}

#[cfg(feature = "pinocchio")]
pub fn emit_cpi<
    A: crate::prelude::EventCpiAuthority + crate::prelude::EventCpiTag,
    T: EventCpiPayload,
>(
    ctx: &crate::prelude::Context<A>,
    event: &T,
) {
    let event_authority = ctx.accounts.event_authority();
    let bump = A::event_authority_bump(&ctx.bumps);
    event.with_cpi_payload(A::EVENT_DISPATCH_TAG, |data| {
        let accounts = [
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                event_authority.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: ctx.program_id.as_address(),
            accounts: &accounts,
            data,
        };
        let bump_slice: &[u8] = core::slice::from_ref(&bump);
        let seeds = [
            ::pinocchio::cpi::Seed::from(b"__event_authority".as_ref()),
            ::pinocchio::cpi::Seed::from(bump_slice),
        ];
        let signer = [::pinocchio::cpi::Signer::from(seeds.as_ref())];
        let cpi_account = ::pinocchio::cpi::CpiAccount::from(&event_authority.view);
        unsafe {
            ::pinocchio::cpi::invoke_signed_unchecked(&instruction, &[cpi_account], &signer);
        }
    })
}
