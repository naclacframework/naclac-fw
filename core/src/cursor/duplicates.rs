//! `DuplicateSlots`: the repeated accounts of an instruction, and the rejection of the ones a
//! mutable or unique field forbids.

use super::masks::AccountBitvec;

/// Tracks repeated account slots, excluding repeats of the program id sentinel.
#[derive(Default, Clone)]
pub struct DuplicateSlots {
    /// Both slots of every repeat.
    involved: AccountBitvec,
    /// The later slot of every repeat.
    repeats: AccountBitvec,
}

impl DuplicateSlots {
    #[inline]
    pub fn record(&mut self, later: u8, earlier: u8) {
        self.involved.set(later);
        self.involved.set(earlier);
        self.repeats.set(later);
    }

    /// Records a repeat in `duplicates`, which stays `None` until the first one.
    #[inline]
    pub fn record_in(duplicates: &mut Option<Self>, later: u8, earlier: u8) {
        match duplicates {
            Some(recorded) => recorded.record(later, earlier),
            None => {
                let mut first = Self::default();
                first.record(later, earlier);
                *duplicates = Some(first);
            }
        }
    }

    #[inline]
    pub fn involves(&self, slot: u8) -> bool {
        self.involved.get(slot)
    }

    /// Clears `slot`; only sound for a shared absent-optional sentinel, as peers stay set.
    #[inline]
    pub fn forget(&mut self, slot: u8) {
        self.involved.clear(slot);
        self.repeats.clear(slot);
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.involved.is_empty()
    }

    /// Reports the lowest slot in `involved & mut_mask` as `ConstraintDuplicateMutableAccount`,
    /// then the lowest in `repeats & unique_mask` as `ConstraintDuplicateAccount`.
    pub fn check(
        &self,
        mut_mask: &[u64; 4],
        unique_mask: &[u64; 4],
    ) -> Result<(), crate::prelude::ProgramError> {
        if let Some(slot) = self.involved.first_intersection(mut_mask) {
            return Err(crate::error::NaclacError::ConstraintDuplicateMutableAccount.err(slot));
        }
        if let Some(slot) = self.repeats.first_intersection(unique_mask) {
            return Err(crate::error::NaclacError::ConstraintDuplicateAccount.err(slot));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cursor/duplicates.rs"]
mod tests;
