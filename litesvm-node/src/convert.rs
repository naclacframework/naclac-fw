//! Conversions between JavaScript arguments and the Rust values handed to
//! litesvm. Every conversion that could lose information (a negative or
//! oversized BigInt, a malformed base58 string) returns an error naming the
//! offending argument instead of truncating or substituting a value.

use {
    napi::bindgen_prelude::{BigInt, Error, Result, Status},
    solana_address::Address,
    solana_hash::Hash,
    solana_signature::Signature,
    std::{fmt::Display, str::FromStr},
};

pub(crate) fn to_napi_err<E: Display>(error: E) -> Error {
    Error::from_reason(error.to_string())
}

fn invalid(message: String) -> Error {
    Error::new(Status::InvalidArg, message)
}

pub(crate) fn bigint_to_u64(value: &BigInt, name: &str) -> Result<u64> {
    let (negative, word, lossless) = value.get_u64();
    if negative {
        return Err(invalid(format!("`{name}` must not be negative.")));
    }
    if !lossless {
        return Err(invalid(format!("`{name}` is too large for a u64.")));
    }
    Ok(word)
}

pub(crate) fn bigint_to_u128(value: &BigInt, name: &str) -> Result<u128> {
    let (negative, word, lossless) = value.get_u128();
    if negative {
        return Err(invalid(format!("`{name}` must not be negative.")));
    }
    if !lossless {
        return Err(invalid(format!("`{name}` is too large for a u128.")));
    }
    Ok(word)
}

pub(crate) fn bigint_to_i64(value: &BigInt, name: &str) -> Result<i64> {
    let (word, lossless) = value.get_i64();
    if !lossless {
        return Err(invalid(format!("`{name}` does not fit in an i64.")));
    }
    Ok(word)
}

pub(crate) fn number_to_i64(value: f64, name: &str) -> Result<i64> {
    if !value.is_finite() || value.fract() != 0.0 {
        return Err(invalid(format!("`{name}` must be a whole number.")));
    }
    if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&value) {
        return Err(invalid(format!("`{name}` does not fit in an i64.")));
    }
    Ok(value as i64)
}

pub(crate) fn bigint_to_usize(value: &BigInt, name: &str) -> Result<usize> {
    let word = bigint_to_u64(value, name)?;
    usize::try_from(word)
        .map_err(|_| invalid(format!("`{name}` is too large for a usize.")))
}

pub(crate) fn bigint_to_u32(value: &BigInt, name: &str) -> Result<u32> {
    let word = bigint_to_u64(value, name)?;
    u32::try_from(word)
        .map_err(|_| invalid(format!("`{name}` is too large for a u32.")))
}

pub(crate) fn parse_address(text: &str) -> Result<Address> {
    Address::from_str(text)
        .map_err(|e| invalid(format!("Invalid address '{text}': {e}")))
}

pub(crate) fn parse_signature(text: &str) -> Result<Signature> {
    Signature::from_str(text)
        .map_err(|e| invalid(format!("Invalid signature '{text}': {e}")))
}

pub(crate) fn parse_hash(text: &str, name: &str) -> Result<Hash> {
    Hash::from_str(text)
        .map_err(|e| invalid(format!("Invalid hash in `{name}`: {e}")))
}
