//! `NaclacReturnData`: how a handler's `Ok(value)` becomes return data, for each account-data
//! layout.

use crate::prelude::Vec;

/// Encodes handler `Result<T>` return data. `Option<T>` is handled in derive
/// because a blanket impl conflicts with `impl<T: Pod>`.
pub trait NaclacReturnData {
    fn to_return_data(&self) -> Vec<u8>;
}

#[cfg(feature = "bytemuck")]
impl<T: crate::bytemuck::Pod> NaclacReturnData for T {
    fn to_return_data(&self) -> Vec<u8> {
        crate::bytemuck::bytes_of(self).to_vec()
    }
}

#[cfg(feature = "borsh")]
impl<T: crate::borsh::BorshSerialize> NaclacReturnData for T {
    fn to_return_data(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        T::serialize(self, &mut buf).unwrap_or_else(|_| panic!("return data serialization failed"));
        buf
    }
}

#[cfg(feature = "wincode")]
impl<T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>> NaclacReturnData
    for T
{
    fn to_return_data(&self) -> Vec<u8> {
        let size = crate::wincode::config::serialized_size(self, crate::wincode_config::CONFIG)
            .unwrap_or_else(|_| panic!("return data serialization failed"));
        let mut buf = Vec::with_capacity(size as usize);
        crate::wincode::config::serialize_into(&mut buf, self, crate::wincode_config::CONFIG)
            .unwrap_or_else(|_| panic!("return data serialization failed"));
        buf
    }
}
