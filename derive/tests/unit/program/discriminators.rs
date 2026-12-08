//! Unit tests for `src/program/discriminators.rs`.

use super::{disc_arm_literal, disc_read_tokens};

#[test]
fn the_arm_literal_has_the_type_and_value_the_read_produces() {
    let bytes = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
    for width in 1..=8 {
        let read = disc_read_tokens(width).to_string();
        let literal = disc_arm_literal(width, &bytes[..width]).to_string();
        let mut padded = [0u8; 8];
        padded[..width].copy_from_slice(&bytes[..width]);
        let expected = match width {
            1 => {
                assert_eq!(read, "instruction_data [0]");
                format!("{}u8", bytes[0])
            }
            2 => {
                assert!(read.starts_with("u16 :: from_le_bytes"), "{read}");
                format!("{}u16", u16::from_le_bytes([bytes[0], bytes[1]]))
            }
            4 => {
                assert!(read.starts_with("u32 :: from_le_bytes"), "{read}");
                let value = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                format!("{value}u32")
            }
            _ => {
                assert!(read.contains("u64 :: from_le_bytes"), "{read}");
                format!("{}u64", u64::from_le_bytes(padded))
            }
        };
        assert_eq!(literal, expected, "width {width}");
    }
}
