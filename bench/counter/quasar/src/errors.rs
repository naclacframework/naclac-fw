use quasar_lang::prelude::*;

#[error_code]
pub enum CounterError {
    Unauthorized = 6000,
    Underflow,
    Overflow,
}
