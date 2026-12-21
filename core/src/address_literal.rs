//! Compile-time canonical base58 check for 32-byte program addresses used by
//! `declare_id!` (the decoder behind `address!` accepts non-canonical strings).

const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

const fn digit_of(character: u8) -> u8 {
    let mut index = 0;
    while index < ALPHABET.len() {
        if ALPHABET[index] == character {
            return index as u8;
        }
        index += 1;
    }
    panic!("`declare_id!`: the address contains a character that is not base58");
}

/// Panics unless `address` is canonical 32-byte base58 (matching leading `1`s
/// and leading zero bytes).
pub const fn assert_program_address(address: &str) {
    let characters = address.as_bytes();
    // `value[0]` stays zero unless the number needs more than 32 bytes.
    let mut value = [0u8; 33];

    let mut position = 0;
    while position < characters.len() {
        let mut carry = digit_of(characters[position]) as u32;
        let mut index = 32;
        loop {
            let product = value[index] as u32 * 58 + carry;
            value[index] = (product & 0xff) as u8;
            carry = product >> 8;
            if index == 0 {
                break;
            }
            index -= 1;
        }
        assert!(
            carry == 0 && value[0] == 0,
            "`declare_id!`: the address is longer than 32 bytes"
        );
        position += 1;
    }

    let mut leading_ones = 0;
    while leading_ones < characters.len() && characters[leading_ones] == b'1' {
        leading_ones += 1;
    }
    let mut leading_zeros = 0;
    while leading_zeros < 32 && value[1 + leading_zeros] == 0 {
        leading_zeros += 1;
    }
    assert!(
        leading_ones == leading_zeros,
        "`declare_id!`: the address is not the canonical base58 encoding of 32 bytes (its \
         leading `1` characters must match its leading zero bytes)"
    );
}

#[cfg(test)]
#[path = "../tests/unit/address_literal.rs"]
mod tests;
