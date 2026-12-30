//! `batch`: several token instructions sent to the token program in one CPI. The steps are a
//! type, so the room for their accounts and data is chosen when compiling.

mod list;
mod steps;

pub use steps::*;

use {
    super::invoke::BATCH,
    crate::{
        cpi::{HEAP_CPI, MAX_CPI_ACCOUNTS, STACK_DATA_LEN},
        prelude::{CpiHandle, CpiSigner, ProgramError, Result, Vec},
    },
    core::mem::MaybeUninit,
    list::{BatchAccount, List},
};

/// The most accounts the runtime takes in one instruction, whose accounts it numbers in a `u8`.
const MAX_INSTRUCTION_ACCOUNTS: usize = 255;

/// Room for instruction data that shares a stack frame with the batch's accounts.
const INLINE_DATA_LEN: usize = 1024;

/// The token instructions of one `batch` call: a `*Step`, an array of steps, an `Option` whose
/// `None` sends nothing, or a tuple of up to 12 of any of these.
#[diagnostic::on_unimplemented(
    message = "Naclac Error: `{Self}` is not a list of token batch steps. Pass `*Step` structs in \
               a tuple of up to 12, or in an array.",
    label = "not batch steps",
    note = "for more than 12 steps, put tuples inside the tuple"
)]
pub trait BatchSteps {
    /// The accounts of all the steps, counting a `None` as if it were sent.
    const ACCOUNTS: usize;

    /// The most bytes the steps take in the batch's instruction data.
    const DATA_LEN: usize;

    #[doc(hidden)]
    fn sends_nothing(&self) -> bool;

    #[doc(hidden)]
    fn write_accounts<'s>(&'s self, accounts: &mut List<'_, BatchAccount<'s>>) -> Result<()>;

    #[doc(hidden)]
    fn write_data(&self, data: &mut List<'_, u8>) -> Result<()>;

    /// Logs each step's name and sends it as a CPI of its own.
    #[doc(hidden)]
    fn send_each(&self, program: CpiHandle<'_>, signer_seeds: &[CpiSigner<'_, '_>]) -> Result<()>;
}

impl<S: BatchSteps> BatchSteps for Option<S> {
    const ACCOUNTS: usize = S::ACCOUNTS;
    const DATA_LEN: usize = S::DATA_LEN;

    #[inline(always)]
    fn sends_nothing(&self) -> bool {
        match self {
            Some(steps) => steps.sends_nothing(),
            None => true,
        }
    }

    #[inline(always)]
    fn write_accounts<'s>(&'s self, accounts: &mut List<'_, BatchAccount<'s>>) -> Result<()> {
        match self {
            Some(steps) => steps.write_accounts(accounts),
            None => Ok(()),
        }
    }

    #[inline(always)]
    fn write_data(&self, data: &mut List<'_, u8>) -> Result<()> {
        match self {
            Some(steps) => steps.write_data(data),
            None => Ok(()),
        }
    }

    fn send_each(&self, program: CpiHandle<'_>, signer_seeds: &[CpiSigner<'_, '_>]) -> Result<()> {
        match self {
            Some(steps) => steps.send_each(program, signer_seeds),
            None => Ok(()),
        }
    }
}

impl<S: BatchSteps, const N: usize> BatchSteps for [S; N] {
    const ACCOUNTS: usize = S::ACCOUNTS * N;
    const DATA_LEN: usize = S::DATA_LEN * N;

    #[inline(always)]
    fn sends_nothing(&self) -> bool {
        self.iter().all(S::sends_nothing)
    }

    #[inline(always)]
    fn write_accounts<'s>(&'s self, accounts: &mut List<'_, BatchAccount<'s>>) -> Result<()> {
        for steps in self {
            steps.write_accounts(accounts)?;
        }
        Ok(())
    }

    #[inline(always)]
    fn write_data(&self, data: &mut List<'_, u8>) -> Result<()> {
        for steps in self {
            steps.write_data(data)?;
        }
        Ok(())
    }

    fn send_each(&self, program: CpiHandle<'_>, signer_seeds: &[CpiSigner<'_, '_>]) -> Result<()> {
        for steps in self {
            steps.send_each(program, signer_seeds)?;
        }
        Ok(())
    }
}

const fn sum<const N: usize>(parts: [usize; N]) -> usize {
    let mut total = 0;
    let mut index = 0;
    while index < N {
        total += parts[index];
        index += 1;
    }
    total
}

macro_rules! impl_tuple {
    ($($steps:ident $index:tt),+) => {
        impl<$($steps: BatchSteps),+> BatchSteps for ($($steps,)+) {
            const ACCOUNTS: usize = sum([$($steps::ACCOUNTS),+]);
            const DATA_LEN: usize = sum([$($steps::DATA_LEN),+]);

            #[inline(always)]
            fn sends_nothing(&self) -> bool {
                $(self.$index.sends_nothing())&&+
            }

            #[inline(always)]
            fn write_accounts<'s>(
                &'s self,
                accounts: &mut List<'_, BatchAccount<'s>>,
            ) -> Result<()> {
                $(self.$index.write_accounts(accounts)?;)+
                Ok(())
            }

            #[inline(always)]
            fn write_data(&self, data: &mut List<'_, u8>) -> Result<()> {
                $(self.$index.write_data(data)?;)+
                Ok(())
            }

            fn send_each(
                &self,
                program: CpiHandle<'_>,
                signer_seeds: &[CpiSigner<'_, '_>],
            ) -> Result<()> {
                $(self.$index.send_each(program, signer_seeds)?;)+
                Ok(())
            }
        }
    };
}

impl_tuple!(A 0);
impl_tuple!(A 0, B 1);
impl_tuple!(A 0, B 1, C 2);
impl_tuple!(A 0, B 1, C 2, D 3);
impl_tuple!(A 0, B 1, C 2, D 3, E 4);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
impl_tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);

/// Sends `steps` to `program` in one CPI, or each in its own with the `debug-mode` feature. It
/// fails with `InvalidArgument` when there is no step to send.
#[inline(always)]
pub(super) fn send_batch<S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    const {
        assert!(
            S::ACCOUNTS <= MAX_INSTRUCTION_ACCOUNTS,
            "Naclac Error: this token batch has more than 255 accounts, the most one CPI takes. \
             Split it into two batches."
        );
        assert!(
            S::ACCOUNTS <= MAX_CPI_ACCOUNTS || HEAP_CPI,
            "Naclac Error: this token batch has more than 64 accounts. Enable the `cpi-heap` \
             feature of naclac-lang, or split it into two batches."
        );
    }
    if steps.sends_nothing() {
        return Err(ProgramError::InvalidArgument);
    }
    if cfg!(feature = "debug-mode") {
        return steps.send_each(program, signer_seeds);
    }
    if const { S::ACCOUNTS <= 16 } {
        send_on_stack::<S, 16>(program, steps, signer_seeds)
    } else if const { S::ACCOUNTS <= 32 } {
        send_on_stack::<S, 32>(program, steps, signer_seeds)
    } else if const { S::ACCOUNTS <= MAX_CPI_ACCOUNTS } {
        send_on_stack::<S, MAX_CPI_ACCOUNTS>(program, steps, signer_seeds)
    } else {
        send_on_heap(program, steps, signer_seeds)
    }
}

#[inline(never)]
fn send_on_stack<S: BatchSteps, const SLOTS: usize>(
    program: CpiHandle<'_>,
    steps: &S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut room = [const { MaybeUninit::uninit() }; SLOTS];
    send_with_room::<S, SLOTS>(program, steps, &mut room, signer_seeds)
}

#[inline(never)]
fn send_on_heap<S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut room = Vec::with_capacity(S::ACCOUNTS);
    send_with_room::<S, MAX_CPI_ACCOUNTS>(program, steps, room.spare_capacity_mut(), signer_seeds)
}

/// Lists the accounts in `room` and sends the batch. Its data is in the caller's frame, in a frame
/// of its own up to `STACK_DATA_LEN` bytes, and on the heap above that.
#[inline(always)]
fn send_with_room<'s, S: BatchSteps, const SLOTS: usize>(
    program: CpiHandle<'_>,
    steps: &'s S,
    room: &mut [MaybeUninit<BatchAccount<'s>>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut accounts = List::new(room);
    steps.write_accounts(&mut accounts)?;
    let accounts = accounts.written();
    if const { data_len::<S>() <= INLINE_DATA_LEN } {
        let mut data = [const { MaybeUninit::uninit() }; INLINE_DATA_LEN];
        send_data::<S, SLOTS>(program, steps, accounts, &mut data, signer_seeds)
    } else if const { data_len::<S>() <= STACK_DATA_LEN } {
        send_long_data::<S, SLOTS>(program, steps, accounts, signer_seeds)
    } else {
        send_heap_data::<S, SLOTS>(program, steps, accounts, signer_seeds)
    }
}

/// The most bytes of the whole instruction data: the discriminator, then the steps.
const fn data_len<S: BatchSteps>() -> usize {
    S::DATA_LEN + 1
}

#[inline(never)]
fn send_long_data<S: BatchSteps, const SLOTS: usize>(
    program: CpiHandle<'_>,
    steps: &S,
    accounts: &[BatchAccount<'_>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut data = [const { MaybeUninit::uninit() }; STACK_DATA_LEN];
    send_data::<S, SLOTS>(program, steps, accounts, &mut data, signer_seeds)
}

#[inline(never)]
fn send_heap_data<S: BatchSteps, const SLOTS: usize>(
    program: CpiHandle<'_>,
    steps: &S,
    accounts: &[BatchAccount<'_>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut data = Vec::with_capacity(data_len::<S>());
    let room = data.spare_capacity_mut();
    send_data::<S, SLOTS>(program, steps, accounts, room, signer_seeds)
}

#[inline(always)]
fn send_data<S: BatchSteps, const SLOTS: usize>(
    program: CpiHandle<'_>,
    steps: &S,
    accounts: &[BatchAccount<'_>],
    room: &mut [MaybeUninit<u8>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut data = List::new(room);
    data.push(BATCH)?;
    steps.write_data(&mut data)?;
    let data = data.written();

    #[cfg(not(feature = "pinocchio"))]
    {
        crate::cpi::invoke_signed_accounts::<SLOTS>(
            program.info.key,
            accounts,
            core::iter::empty(),
            data,
            signer_seeds,
        )
    }

    #[cfg(feature = "pinocchio")]
    {
        crate::cpi::invoke_signed_pinocchio_listed::<SLOTS>(
            &program,
            accounts.iter().copied(),
            data,
            signer_seeds,
        )
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/token/batch.rs"]
mod tests;
