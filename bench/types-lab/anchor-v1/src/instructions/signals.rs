use {
    crate::events::{Logged, Recorded},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Signal<'info> {
    pub authority: Signer<'info>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct SignalCpi<'info> {
    pub authority: Signer<'info>,
}

pub fn noop(_ctx: Context<Signal>) -> Result<()> {
    Ok(())
}

pub fn emit_log_event(_ctx: Context<Signal>, value: u64, key: Pubkey) -> Result<()> {
    emit!(Logged { value, key });
    Ok(())
}

pub fn emit_cpi_event(ctx: Context<SignalCpi>, value: u64, key: Pubkey) -> Result<()> {
    emit_cpi!(Recorded { value, key });
    Ok(())
}
