//! `record_list`: folds the accounts of a `Remaining` list into the counter's
//! value, so any missing or reordered account changes the stored result.

use naclac_lang::prelude::*;
use crate::state::Counter;
use crate::constants::SEED_COUNTER;

#[derive(Accounts)]
pub struct RecordList {
    #[account(mut, seeds = [SEED_COUNTER], bump)]
    pub counter: Account<Counter>,

    /// SAFETY: only each account's address is read.
    #[account(slots = 70)]
    pub listed: Remaining<UncheckedAccount>,
}

pub fn record_list(ctx: Context<RecordList>) -> Result {
    let listed = ctx.accounts.listed.as_slice();
    let mut digest = listed.len() as u64;
    for info in listed {
        digest = digest
            .wrapping_mul(31)
            .wrapping_add(u64::from(info.address().as_ref()[0]));
    }
    ctx.accounts.counter.value = digest;
    Ok(())
}
