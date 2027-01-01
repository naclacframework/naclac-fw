#![allow(unexpected_cfgs)]
// Return data of exactly 1024 bytes is valid.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Plain {}

#[program]
pub mod prog {
    pub fn get(_ctx: Context<Plain>) -> Result<[u8; 1024]> {
        Ok([0; 1024])
    }
}

fn main() {}
