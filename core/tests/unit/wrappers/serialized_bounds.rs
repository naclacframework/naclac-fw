//! Unit tests for `src/wrappers/serialized_bounds.rs`.

use {
    super::*,
    alloc::{string::String, vec, vec::Vec},
};

type Label = String;

#[test]
fn sizes_match_the_literal_shapes() {
    const {
        assert!(<String as MaxLen1<8>>::MAX_SIZE == 4 + 8);
        assert!(<Label as MaxLen1<8>>::MAX_SIZE == 4 + 8);
        assert!(<Vec<u16> as MaxLen1<3>>::MAX_SIZE == 4 + 3 * 2);
        assert!(<Option<String> as MaxLen1<3>>::MAX_SIZE == 1 + 4 + 3);
        assert!(<Vec<String> as MaxLen2<2, 5>>::MAX_SIZE == 4 + 2 * (4 + 5));
        assert!(<Vec<Vec<String>> as MaxLen3<2, 3, 4>>::MAX_SIZE == 4 + 2 * (4 + 3 * (4 + 4)));
    }
}

#[test]
fn limits_are_checked_at_every_level() {
    assert!(<Label as MaxLen1<3>>::within_limits(&String::from("abc")));
    assert!(!<Label as MaxLen1<3>>::within_limits(&String::from("abcd")));
    let names: Vec<String> = vec![String::from("ab"), String::from("abc")];
    assert!(<Vec<String> as MaxLen2<2, 3>>::within_limits(&names));
    assert!(!<Vec<String> as MaxLen2<1, 3>>::within_limits(&names));
    assert!(!<Vec<String> as MaxLen2<2, 2>>::within_limits(&names));
    assert!(<Option<String> as MaxLen1<1>>::within_limits(&None));
}

#[test]
fn primitives_are_their_serialized_size() {
    assert_eq!(<u8 as SerializedBounds>::MAX_SIZE, 1);
    assert_eq!(<bool as SerializedBounds>::MAX_SIZE, 1);
    assert_eq!(<u16 as SerializedBounds>::MAX_SIZE, 2);
    assert_eq!(<f32 as SerializedBounds>::MAX_SIZE, 4);
    assert_eq!(<i64 as SerializedBounds>::MAX_SIZE, 8);
    assert_eq!(<u128 as SerializedBounds>::MAX_SIZE, 16);
    assert_eq!(<Address as SerializedBounds>::MAX_SIZE, 32);
}

#[test]
fn an_option_adds_its_tag_byte() {
    assert_eq!(<Option<u64> as SerializedBounds>::MAX_SIZE, 9);
    assert_eq!(<Option<Option<u8>> as SerializedBounds>::MAX_SIZE, 3);
}

#[test]
fn an_array_is_its_length_times_the_element() {
    assert_eq!(<[u16; 5] as SerializedBounds>::MAX_SIZE, 10);
    assert_eq!(<[Option<u8>; 3] as SerializedBounds>::MAX_SIZE, 6);
    assert_eq!(<[[u8; 4]; 2] as SerializedBounds>::MAX_SIZE, 8);
}

#[test]
fn a_type_alias_has_the_size_of_the_type_it_names() {
    type Amount = u64;
    assert_eq!(<Amount as SerializedBounds>::MAX_SIZE, 8);
}

#[test]
fn plain_values_are_always_within_bounds() {
    assert!(7u64.within_bounds());
    assert!(Some([1u8, 2, 3]).within_bounds());
    assert!(None::<u32>.within_bounds());
}
