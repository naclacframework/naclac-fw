//! The wrapper traits for the solana runtime's `UncheckedAccount`.

use crate::{
    prelude::{Address, UncheckedAccount},
    wrappers::{Owner, ToAddress, ToUncheckedAccount, ToUncheckedAccounts},
};

impl ToUncheckedAccount for UncheckedAccount {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        *self
    }
}

impl ToUncheckedAccounts for UncheckedAccount {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![*self]
    }
}

impl ToAddress for UncheckedAccount {
    fn address(&self) -> Address {
        *self.key
    }
}

impl Owner for UncheckedAccount {
    fn program_owner(&self) -> Address {
        *self.owner
    }
}
