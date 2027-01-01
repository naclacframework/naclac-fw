//! `When`: steps of a batch sent only under a condition known when the program runs.

use {
    super::{
        bytes::Bytes,
        cover::{Cover, Place},
        BatchSteps,
    },
    crate::{
        cpi::{Covered, CpiList},
        prelude::{CpiHandle, CpiSigner, Result},
    },
};

/// Made by [`BatchSteps::when`].
#[derive(Clone, Copy)]
pub struct When<S> {
    pub(super) steps: S,
    pub(super) condition: bool,
}

impl<S: BatchSteps> BatchSteps for When<S> {
    const ACCOUNTS: usize = S::ACCOUNTS;
    const DATA_LEN: usize = S::DATA_LEN;
    const TOKEN_2022_ONLY: bool = S::TOKEN_2022_ONLY;

    #[inline(always)]
    fn sends_nothing(&self) -> bool {
        !self.condition || self.steps.sends_nothing()
    }

    #[inline(always)]
    fn write_accounts<'s>(
        &'s self,
        place: Place,
        batch: &impl Cover,
        accounts: &mut CpiList<'_, 's>,
    ) -> Result<()> {
        if !self.condition {
            return Ok(());
        }
        self.steps
            .write_accounts(place.uncertain(), batch, accounts)
    }

    #[inline(always)]
    fn find(&self, _wanted: &CpiHandle<'_>, _place: Place, _before: usize) -> Covered {
        Covered::default()
    }

    #[inline(always)]
    fn write_data(&self, data: &mut Bytes<'_>) -> Result<()> {
        if !self.condition {
            return Ok(());
        }
        self.steps.write_data(data)
    }

    fn send_each(&self, program: CpiHandle<'_>, signer_seeds: &[CpiSigner<'_, '_>]) -> Result<()> {
        if !self.condition {
            return Ok(());
        }
        self.steps.send_each(program, signer_seeds)
    }
}
