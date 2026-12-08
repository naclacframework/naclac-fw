//! Unit tests for `src/system/scale.rs`.

use {super::ScaleTracker, std::collections::HashMap};

/// The mismatch count for `body` with `a` at scale 2 and `b` at scale 3.
fn mismatches(body: &str) -> usize {
    let block: syn::Block = syn::parse_str(body).unwrap();
    let scales = HashMap::from([("a".to_string(), 2), ("b".to_string(), 3)]);
    let mut tracker = ScaleTracker::new(scales);
    tracker.analyze_block(&block);
    tracker.errors.len()
}

#[test]
fn a_mismatch_is_reported_wherever_the_arithmetic_sits() {
    for body in [
        "{ let total = a + b; }",
        "{ let mut total = 0; total = a + b; }",
        "{ Ok(a + b) }",
        "{ return Ok(a + b); }",
        "{ f(1, a - b) }",
        "{ x.checked_add(a + b) }",
        "{ if a > 0 { let t = a + b; } }",
        "{ if a > 0 { a } else { a + b } }",
        "{ match a { 0 => a + b, _ => a } }",
        "{ for i in 0..3 { g(a + b); } }",
        "{ let total = { a + b }; }",
        "{ (a + b, a) }",
    ] {
        assert_eq!(mismatches(body), 1, "{body}");
    }
}

#[test]
fn matching_scales_and_scale_changing_operations_are_accepted() {
    for body in [
        "{ Ok(a + a) }",
        "{ let total = a * b; Ok(total - total) }",
        "{ if a > 0 { a + a } else { b + b } }",
    ] {
        assert_eq!(mismatches(body), 0, "{body}");
    }
}

#[test]
fn a_name_rebound_inside_a_block_keeps_its_outer_scale_after_it() {
    assert_eq!(mismatches("{ { let a = b; } let total = a + a; }"), 0);
    assert_eq!(mismatches("{ { let a = b; let t = a + b; } }"), 0);
}
