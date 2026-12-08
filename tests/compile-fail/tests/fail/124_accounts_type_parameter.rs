#![allow(unexpected_cfgs)]
// An Accounts struct takes no generic parameters.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Foo<T> {
    pub a: Signer,
    pub marker: core::marker::PhantomData<T>,
}

fn main() {}
