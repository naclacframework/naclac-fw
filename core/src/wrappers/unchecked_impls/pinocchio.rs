//! The wrapper traits for the pinocchio runtime's `UncheckedAccount`, `AccountView` and
//! `Address`.

use {
    crate::{
        prelude::{Address, PinocchioAddress, UncheckedAccount},
        wrappers::{Owner, ToAddress, ToRuntimeView, ToUncheckedAccount},
    },
    ::pinocchio::AccountView,
};

impl ToUncheckedAccount for AccountView {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        UncheckedAccount { view: *self }
    }
}

impl ToAddress for AccountView {
    fn address(&self) -> Address {
        Address::from_address(self.address())
    }
}

impl ToAddress for PinocchioAddress {
    fn address(&self) -> Address {
        Address::from_address(self)
    }
}

impl Owner for AccountView {
    fn program_owner(&self) -> Address {
        Address::from_address(self.owner())
    }
}

impl ToRuntimeView for UncheckedAccount {
    fn to_runtime_view(&self) -> AccountView {
        self.view
    }
}

impl ToAddress for UncheckedAccount {
    fn address(&self) -> Address {
        ToAddress::address(&self.view)
    }
}

impl Owner for UncheckedAccount {
    fn program_owner(&self) -> Address {
        Address::from_address(self.view.owner())
    }
}

impl ToUncheckedAccount for UncheckedAccount {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        *self
    }
}
