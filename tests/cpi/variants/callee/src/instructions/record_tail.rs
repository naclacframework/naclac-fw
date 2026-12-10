//! `record_tail`: folds a trailing `&[u8]` argument into the counter's value, so
//! any extra, missing or reordered byte on the wire changes the stored result.

use naclac_lang::prelude::*;
use crate::state::Counter;
use crate::constants::SEED_COUNTER;

#[derive(Accounts)]
pub struct RecordTail {
    #[account(mut, seeds = [SEED_COUNTER], bump)]
    pub counter: Account<Counter>,
}

pub fn record_tail(ctx: Context<RecordTail>, tag: u64, payload: &[u8]) -> Result {
    let mut digest = tag.wrapping_add((payload.len() as u64) << 32);
    for byte in payload {
        digest = digest.wrapping_mul(31).wrapping_add(u64::from(*byte));
    }
    ctx.accounts.counter.value = digest;
    Ok(())
}
