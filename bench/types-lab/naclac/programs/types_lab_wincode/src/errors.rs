use naclac_lang::prelude::*;

#[error_code]
pub enum LabError {
    WrongValue,
    Full,
    Empty,
    InvalidText,
    Overflow,
}
