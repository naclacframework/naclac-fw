use naclac_lang::prelude::*;

#[error_code]
pub enum CounterError {
    Unauthorized,
    Underflow,
    Overflow,
}
