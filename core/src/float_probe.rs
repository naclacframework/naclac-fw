//! `FloatProbe`, which tells at compile time whether a type is `f32` or `f64` under any name.

/// True when `T` is `f32` or `f64` (including aliases); import [`NotFloat`] to query.
pub struct FloatProbe<T: ?Sized>(core::marker::PhantomData<T>);

pub trait NotFloat {
    const IS_FLOAT: bool = false;
}

impl<T: ?Sized> NotFloat for FloatProbe<T> {}

impl FloatProbe<f32> {
    pub const IS_FLOAT: bool = true;
}

impl FloatProbe<f64> {
    pub const IS_FLOAT: bool = true;
}

#[cfg(test)]
#[path = "../tests/unit/float_probe.rs"]
mod tests;
