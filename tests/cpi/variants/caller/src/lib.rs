#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod constants;
pub mod instructions;
pub mod state;

use instructions::*;

#[program]
pub mod cpi_caller {
    pub fn init_caller_authority(ctx: Context<InitCallerAuthority>) -> Result {
        init_caller_authority::init_caller_authority(ctx)
    }

    pub fn call_system_transfer(ctx: Context<CallSystemTransfer>, amount: u64) -> Result {
        call_system_transfer::call_system_transfer(ctx, amount)
    }

    pub fn call_setup_counter(ctx: Context<CallSetupCounter>) -> Result {
        call_setup_counter::call_setup_counter(ctx)
    }

    pub fn call_authorized_increment(ctx: Context<CallAuthorizedIncrement>) -> Result {
        call_authorized_increment::call_authorized_increment(ctx)
    }

    pub fn call_record_tail(ctx: Context<CallRecordTail>, tag: u64, payload: &[u8]) -> Result {
        call_record_tail::call_record_tail(ctx, tag, payload)
    }

    pub fn call_record_long_tail(ctx: Context<CallRecordTail>, tag: u64, len: u16) -> Result {
        call_record_tail::call_record_long_tail(ctx, tag, len)
    }

    pub fn call_record_list(ctx: Context<CallRecordList>) -> Result {
        call_record_list::call_record_list(ctx)
    }
}
