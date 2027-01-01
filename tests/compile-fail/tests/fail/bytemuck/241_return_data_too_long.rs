#![allow(unexpected_cfgs)]
// A zero-copy handler returns at most 1024 bytes.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Plain {}

#[program]
pub mod prog {
    pub fn get(_ctx: Context<Plain>) -> Result<[u8; 2048]> {
        Ok([0; 2048])
    }
}

fn main() {}
