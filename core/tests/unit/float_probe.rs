//! Unit tests for `src/float_probe.rs`.

use super::{FloatProbe, NotFloat as _};

type Price = f64;

#[test]
fn only_floats_are_floats_under_any_name() {
    const {
        assert!(FloatProbe::<f32>::IS_FLOAT);
        assert!(FloatProbe::<Price>::IS_FLOAT);
        assert!(!FloatProbe::<u64>::IS_FLOAT);
        assert!(!FloatProbe::<[f64; 2]>::IS_FLOAT);
    }
}
