//! `NaclacReturnData`: how a handler's `Ok(value)` becomes return data, for each account-data
//! layout.

use crate::prelude::Vec;

/// Encodes handler `Result<T>` return data. `Option<T>` is handled in derive
/// because a blanket impl conflicts with `impl<T: Pod>`.
pub trait NaclacReturnData {
    fn to_return_data(&self) -> Vec<u8>;

    /// Passes the encoding to `send`. The generated dispatch calls this, so a layout that can
    /// encode without a `Vec` overrides it.
    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R
    where
        Self: Sized,
    {
        send(&self.to_return_data())
    }

    /// Passes the encoding of `Some(self)` to `send`: a `1` byte, then the value.
    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R
    where
        Self: Sized,
    {
        let encoded = self.to_return_data();
        let mut data = Vec::with_capacity(1 + encoded.len());
        data.push(1);
        data.extend_from_slice(&encoded);
        send(&data)
    }
}

#[cfg(feature = "bytemuck")]
impl<T: crate::bytemuck::Pod> NaclacReturnData for T {
    fn to_return_data(&self) -> Vec<u8> {
        crate::bytemuck::bytes_of(self).to_vec()
    }

    #[inline(always)]
    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send(crate::bytemuck::bytes_of(self))
    }

    #[inline(always)]
    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        #[repr(C, packed)]
        struct Tagged<T> {
            tag: u8,
            value: T,
        }
        let tagged = Tagged {
            tag: 1,
            value: *self,
        };
        // SAFETY: a packed struct has no padding and a `Pod` value has none inside it, so every
        // byte of `tagged` is initialized. It outlives the slice.
        send(unsafe {
            core::slice::from_raw_parts(
                (&tagged as *const Tagged<T>).cast::<u8>(),
                core::mem::size_of::<Tagged<T>>(),
            )
        })
    }
}

#[cfg(feature = "borsh")]
impl<T: crate::borsh::BorshSerialize> NaclacReturnData for T {
    fn to_return_data(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        T::serialize(self, &mut buf).unwrap_or_else(|_| panic!("return data serialization failed"));
        buf
    }

    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_borsh(&[], self, send)
    }

    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_borsh(&[1], self, send)
    }
}

/// The most return data the runtime accepts.
#[cfg(any(feature = "borsh", feature = "wincode"))]
const RETURN_DATA_LIMIT: usize = 1024;

#[cfg(any(feature = "borsh", feature = "wincode"))]
#[cold]
fn encode_failed() -> ! {
    panic!("return data serialization failed")
}

/// Passes `prefix`, then the Borsh encoding of `value`, to `send`.
#[cfg(feature = "borsh")]
fn send_borsh<T, R>(prefix: &[u8], value: &T, send: impl FnOnce(&[u8]) -> R) -> R
where
    T: crate::borsh::BorshSerialize,
{
    let value_len = crate::cpi::borsh_len(value).unwrap_or_else(|_| encode_failed());
    crate::cpi::with_data::<RETURN_DATA_LIMIT, R>(
        prefix.len().saturating_add(value_len),
        |writer| {
            writer.extend_from_slice(prefix);
            writer.write_borsh(value, value_len)
        },
        |data| Ok(send(data)),
    )
    .unwrap_or_else(|_| encode_failed())
}

#[cfg(feature = "wincode")]
impl<T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>> NaclacReturnData
    for T
{
    fn to_return_data(&self) -> Vec<u8> {
        let size = crate::wincode::config::serialized_size(self, crate::wincode_config::CONFIG)
            .unwrap_or_else(|_| encode_failed());
        let mut buf = Vec::with_capacity(size as usize);
        crate::wincode::config::serialize_into(&mut buf, self, crate::wincode_config::CONFIG)
            .unwrap_or_else(|_| encode_failed());
        buf
    }

    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_wincode(&[], self, send)
    }

    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_wincode(&[1], self, send)
    }
}

/// Passes `prefix`, then the wincode encoding of `value`, to `send`.
#[cfg(feature = "wincode")]
fn send_wincode<T, R>(prefix: &[u8], value: &T, send: impl FnOnce(&[u8]) -> R) -> R
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    let value_len = crate::cpi::wincode_len(value).unwrap_or_else(|_| encode_failed());
    crate::cpi::with_data::<RETURN_DATA_LIMIT, R>(
        prefix.len().saturating_add(value_len),
        |writer| {
            writer.extend_from_slice(prefix);
            writer.write_wincode(value, value_len)
        },
        |data| Ok(send(data)),
    )
    .unwrap_or_else(|_| encode_failed())
}

#[cfg(all(
    test,
    any(feature = "bytemuck", feature = "borsh", feature = "wincode")
))]
#[path = "../tests/unit/return_data.rs"]
mod tests;
