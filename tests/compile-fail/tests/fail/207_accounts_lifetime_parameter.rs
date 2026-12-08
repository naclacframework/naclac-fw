// An Accounts struct takes no lifetime parameter either.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Foo<'info> {
    pub a: Signer,
    pub marker: core::marker::PhantomData<&'info ()>,
}

fn main() {}
