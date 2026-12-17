use {
    crate::{
        events::{Logged, Recorded},
        EventAuthority, QuasarTypesLab,
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Signal {
    pub authority: Signer,
}

#[derive(Accounts)]
pub struct SignalCpi {
    pub authority: Signer,
    pub event_authority: EventAuthority,
    pub program: Program<QuasarTypesLab>,
}

pub fn noop(_accounts: &mut Signal) -> Result<(), ProgramError> {
    Ok(())
}

pub fn emit_log_event(
    _accounts: &mut Signal,
    value: u64,
    key: Address,
) -> Result<(), ProgramError> {
    emit!(Logged { value, key });
    Ok(())
}

pub fn emit_cpi_event(
    accounts: &mut SignalCpi,
    value: u64,
    key: Address,
) -> Result<(), ProgramError> {
    accounts.program.emit_event(
        &Recorded { value, key },
        &accounts.event_authority,
        crate::EventAuthority::BUMP,
    )?;
    Ok(())
}
