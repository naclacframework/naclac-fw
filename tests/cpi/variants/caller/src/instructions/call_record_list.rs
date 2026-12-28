//! `call_record_list`: forwards its own `Remaining` list to `cpi_callee`
//! through the generated CPI helper.

use naclac_lang::prelude::*;
use cpi_callee_client::{CpiCallee, RecordListCpi};

#[derive(Accounts)]
pub struct CallRecordList {
    /// SAFETY: `cpi_callee`'s own PDA, validated by that program.
    #[account(mut)]
    pub counter: UncheckedAccount,

    pub callee_program: Program<CpiCallee>,

    /// SAFETY: only forwarded to `cpi_callee`, read-only.
    #[account(slots = 70)]
    pub listed: Remaining<UncheckedAccount>,
}

pub fn call_record_list(ctx: Context<CallRecordList>) -> Result {
    let listed: Vec<(UncheckedAccount, bool, bool)> = ctx
        .accounts
        .listed
        .as_slice()
        .iter()
        .map(|&info| (info, false, false))
        .collect();
    ctx.accounts
        .callee_program
        .record_list_with_remaining_accounts(cpi_callee_client::instructions::RecordListCpiCall {
            accounts: cpi_callee_client::instructions::RecordListCpiAccounts {
                counter: ctx.accounts.counter.to_cpi_handle_mut(),
            },
            signer_seeds: &[],
            remaining_accounts: &listed,
        })?;
    Ok(())
}
