//! Unit tests for `src/seeds.rs`.

use {super::SeedPart, crate::addr::Address};

#[test]
fn integers_are_little_endian_and_arrays_and_addresses_are_themselves() {
    fn bytes_of<T: SeedPart>(value: &T, expected: &[u8]) -> bool {
        AsRef::<[u8]>::as_ref(&value.hold()) == expected
    }
    assert!(bytes_of(&7u8, &[7]));
    assert!(bytes_of(&0x0102u16, &[2, 1]));
    assert!(bytes_of(&42u64, &42u64.to_le_bytes()));
    assert!(bytes_of(&-2i32, &(-2i32).to_le_bytes()));
    assert!(bytes_of(&[1u8, 2, 3], &[1, 2, 3]));
    assert!(bytes_of(&Address::default(), &[0u8; 32]));
}

#[repr(C, packed)]
struct Packed {
    tag: u8,
    id: u64,
    key: [u8; 16],
    owner: Address,
}

#[test]
fn a_packed_field_is_borrowed_or_read_out_without_a_reference_to_it() {
    let packed = Packed {
        tag: 9,
        id: 0x0102_0304_0506_0708,
        key: [5; 16],
        owner: Address::default(),
    };
    // SAFETY: pointers come from `addr_of!` on `packed`, which outlives every use below.
    unsafe {
        let id = <u64 as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.id));
        assert!(id.as_ref() == 0x0102_0304_0506_0708u64.to_le_bytes());
        let tag = <u8 as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.tag));
        assert!(tag.as_ref() == [9]);
        let key = <[u8; 16] as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.key));
        assert!(key.as_ref() == [5u8; 16]);
        let owner = <Address as SeedPart>::borrow_seed_part(core::ptr::addr_of!(packed.owner));
        assert!(owner.as_ref() == [0u8; 32]);
    }
}
