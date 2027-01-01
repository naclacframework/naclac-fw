//! `NaclacReturnData`: how a handler's `Ok(value)` becomes return data, for each account-data
//! layout.

/// The most return data the runtime accepts.
pub const RETURN_DATA_LIMIT: usize = 1024;

/// Encodes handler `Result<T>` return data. `Option<T>` is handled in derive
/// because a blanket impl conflicts with `impl<T: Pod>`.
pub trait NaclacReturnData {
    /// Passes the encoding to `send`.
    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R;

    /// Passes the encoding of `Some(self)` to `send`: a `1` byte, then the value.
    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R;
}

#[cfg(feature = "bytemuck")]
impl<T: crate::bytemuck::Pod> NaclacReturnData for T {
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
    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_borsh(&[], self, send)
    }

    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_borsh(&[1], self, send)
    }
}

#[cfg(any(feature = "borsh", feature = "wincode"))]
#[cold]
fn encode_failed() -> ! {
    panic!("return data is longer than 1024 bytes, or failed to serialize")
}

/// Passes `prefix`, then the Borsh encoding of `value`, to `send`.
#[cfg(feature = "borsh")]
#[inline(never)]
fn send_borsh<T, R>(prefix: &[u8], value: &T, send: impl FnOnce(&[u8]) -> R) -> R
where
    T: crate::borsh::BorshSerialize,
{
    let mut data = crate::cpi::DataBuf::<RETURN_DATA_LIMIT>::new();
    data.extend_from_slice(prefix);
    match data.write_borsh(value).and_then(|()| data.bytes()) {
        Ok(data) => send(data),
        Err(_) => encode_failed(),
    }
}

#[cfg(feature = "wincode")]
impl<T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>> NaclacReturnData
    for T
{
    fn with_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_wincode(&[], self, send)
    }

    fn with_some_return_data<R>(&self, send: impl FnOnce(&[u8]) -> R) -> R {
        send_wincode(&[1], self, send)
    }
}

/// Passes `prefix`, then the wincode encoding of `value`, to `send`.
#[cfg(feature = "wincode")]
#[inline(never)]
fn send_wincode<T, R>(prefix: &[u8], value: &T, send: impl FnOnce(&[u8]) -> R) -> R
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    let send = |data: &[u8]| Ok(send(data));
    crate::cpi::with_wincode_data::<RETURN_DATA_LIMIT, T, R>(&[], prefix, value, send)
        .unwrap_or_else(|_| encode_failed())
}

#[cfg(all(
    test,
    any(feature = "bytemuck", feature = "borsh", feature = "wincode")
))]
#[path = "../tests/unit/return_data.rs"]
mod tests;
