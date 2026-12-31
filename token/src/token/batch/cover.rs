//! Which accounts of a batch need describing once: an account that several steps name has one
//! place that writes its info and checks its borrow for all of them.
//!
//! Accounts are matched by the handle a step refers to. In a batch built in the handler's own
//! frame the compiler knows every handle, so it answers while compiling and the matching leaves no
//! instruction behind.

use {
    super::BatchSteps,
    crate::{cpi::Covered, prelude::CpiHandle},
};

/// Where the accounts of a step are among all the accounts of its batch.
#[derive(Clone, Copy)]
pub struct Place {
    pub(super) index: usize,
    /// False for a step that may be left out, which no other step can rely on.
    pub(super) is_certain: bool,
}

impl Place {
    /// The place of the next `accounts` accounts, moving `self` past them.
    #[inline(always)]
    pub(super) fn take(&mut self, accounts: usize) -> Place {
        let taken = *self;
        self.index = self.index.wrapping_add(accounts);
        taken
    }

    #[inline(always)]
    pub(super) fn uncertain(self) -> Place {
        Place {
            is_certain: false,
            ..self
        }
    }
}

pub trait Cover {
    /// What the other places of `handle` do for the one at `place`.
    fn cover(&self, handle: &CpiHandle<'_>, place: Place) -> Covered;
}

/// Matches the accounts of a whole batch.
pub(super) struct Whole<'s, S>(pub(super) &'s S);

impl<S: BatchSteps> Cover for Whole<'_, S> {
    /// A certain place relies on the certain ones before it, and an uncertain place on every
    /// certain one, so two places never rely on each other.
    #[inline(always)]
    fn cover(&self, handle: &CpiHandle<'_>, place: Place) -> Covered {
        let before = if place.is_certain {
            place.index
        } else {
            usize::MAX
        };
        let start = Place {
            index: 0,
            is_certain: true,
        };
        self.0.find(handle, start, before)
    }
}

/// Matches nothing, for a batch whose handles the compiler does not see.
pub(super) struct Unmatched;

impl Cover for Unmatched {
    #[inline(always)]
    fn cover(&self, _handle: &CpiHandle<'_>, _place: Place) -> Covered {
        Covered::default()
    }
}
