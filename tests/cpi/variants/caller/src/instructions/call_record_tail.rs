//! `call_record_tail`: forwards a trailing `&[u8]` argument to `cpi_callee`
//! through its generated CPI helper, so the bytes cross two instruction
//! decoders and one CPI encoder.

use naclac_lang::prelude::*;
use cpi_callee_client::{CpiCallee, RecordTailCpi};

#[derive(Accounts)]
pub struct CallRecordTail {
    /// SAFETY: `cpi_callee`'s own PDA, validated by that program.
    #[account(mut)]
    pub counter: UncheckedAccount,

    pub callee_program: Program<CpiCallee>,
}

pub fn call_record_tail(ctx: Context<CallRecordTail>, tag: u64, payload: &[u8]) -> Result {
    ctx.accounts.callee_program.record_tail(
        cpi_callee_client::instructions::RecordTailCpiAccounts {
            counter: ctx.accounts.counter.to_cpi_handle_mut(),
        },
        tag,
        payload,
    )?;
    Ok(())
}
