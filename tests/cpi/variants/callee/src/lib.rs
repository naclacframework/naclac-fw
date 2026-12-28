#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod cpi_callee {
    pub fn init_counter(ctx: Context<InitCounter>) -> Result {
        init_counter::init_counter(ctx)
    }

    pub fn authorized_increment(ctx: Context<AuthorizedIncrement>) -> Result {
        authorized_increment::authorized_increment(ctx)
    }

    pub fn record_tail(ctx: Context<RecordTail>, tag: u64, payload: &[u8]) -> Result {
        record_tail::record_tail(ctx, tag, payload)
    }

    pub fn record_list(ctx: Context<RecordList>) -> Result {
        record_list::record_list(ctx)
    }
}
