//! Account-data layout variants emitted behind `#[cfg(feature = ...)]`.

use {crate::common::cfg_gates, proc_macro2::TokenStream};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    ZeroCopy,
    Borsh,
    Wincode,
}

impl Layout {
    pub(super) fn cfg(self) -> TokenStream {
        match self {
            Layout::ZeroCopy => cfg_gates::zero_copy(),
            Layout::Borsh => cfg_gates::borsh(),
            Layout::Wincode => cfg_gates::wincode(),
        }
    }
}
