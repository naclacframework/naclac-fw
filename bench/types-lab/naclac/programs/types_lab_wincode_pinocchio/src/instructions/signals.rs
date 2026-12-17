use {
    crate::events::{Logged, Recorded},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Signal {
    pub authority: Signer,
}

#[event_cpi]
#[derive(Accounts)]
pub struct SignalCpi {
    pub authority: Signer,
}

pub fn noop(_ctx: Context<Signal>) -> Result {
    Ok(())
}

pub fn emit_log_event(_ctx: Context<Signal>, value: u64, key: Address) -> Result {
    emit!(Logged { value, key });
    Ok(())
}

pub fn emit_cpi_event(ctx: Context<SignalCpi>, value: u64, key: Address) -> Result {
    emit_cpi!(Recorded { value, key });
    Ok(())
}
