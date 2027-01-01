//! `call_record_tail`: forwards a trailing `&[u8]` argument to `cpi_callee`
//! through its generated CPI helper, so the bytes cross two instruction
//! decoders and one CPI encoder. `call_record_long_tail`: sends bytes of its
//! own, more than a transaction could carry to it.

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

static LONG_TAIL: [u8; 4096] = [7; 4096];

pub fn call_record_long_tail(ctx: Context<CallRecordTail>, tag: u64, len: u16) -> Result {
    let Some(payload) = LONG_TAIL.get(..usize::from(len)) else {
        return Err(ProgramError::InvalidArgument);
    };
    call_record_tail(ctx, tag, payload)
}
