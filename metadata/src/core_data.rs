//! `CoreData`: a borrowed Metaplex Core account, which the zero-copy readers borrow their results
//! from.

#[cfg(not(feature = "pinocchio"))]
use core::cell::Ref;
#[cfg(feature = "pinocchio")]
use pinocchio::account::Ref;

use crate::prelude::{NaclacError, Owner, Result, UncheckedAccount};

pub struct CoreData<'a> {
    data: Ref<'a, [u8]>,
}

impl<'a> CoreData<'a> {
    /// Fails unless the Core program owns `info` and its data is not mutably borrowed.
    pub fn borrow(info: &'a UncheckedAccount) -> Result<Self> {
        if Owner::program_owner(info) != crate::ID {
            return Err(NaclacError::ConstraintOwner.into());
        }
        Ok(Self {
            data: info.try_borrow_data()?,
        })
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.data
    }
}
