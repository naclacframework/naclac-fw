//! Base58 text encoding of 32-byte addresses, backed by `five8`.

/// Encodes `bytes` as base58 into `out`; returns byte count written (at most 44).
pub fn encode_32(bytes: &[u8; 32], out: &mut [u8; 44]) -> u8 {
    five8::encode_32(bytes, out)
}

#[cfg(feature = "idl-build")]
pub fn encode_32_to_string(bytes: &[u8; 32]) -> alloc::string::String {
    let mut buf = [0u8; 44];
    let len = encode_32(bytes, &mut buf);
    alloc::string::String::from(
        core::str::from_utf8(&buf[..len as usize])
            .expect("naclac base58 encoder always produces valid ASCII"),
    )
}

#[cfg(feature = "idl-build")]
pub fn encode_address_to_string<A: AsRef<[u8]>>(addr: &A) -> alloc::string::String {
    let bytes: [u8; 32] = addr
        .as_ref()
        .try_into()
        .expect("naclac address types are always exactly 32 bytes");
    encode_32_to_string(&bytes)
}
