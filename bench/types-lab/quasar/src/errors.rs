use quasar_lang::prelude::*;

#[error_code]
pub enum LabError {
    WrongValue = 6000,
    Full,
    Empty,
    InvalidText,
    Overflow,
}
