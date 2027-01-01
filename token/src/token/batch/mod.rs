//! `batch`: several token instructions sent to the token program in one CPI. The steps are a
//! type, so the room for their accounts and data is chosen when compiling.

mod bytes;
mod cover;
mod extension_steps;
mod steps;
mod when;

pub use {extension_steps::*, steps::*, when::When};

use {
    super::invoke::BATCH,
    crate::{
        cpi::{Covered, CpiInfo, CpiList, CpiMeta, HEAP_CPI, MAX_CPI_ACCOUNTS, STACK_DATA_LEN},
        extensions::Token2022Program,
        prelude::{CpiHandle, CpiSigner, Interface, Program, ProgramError, Result, Vec},
        wrappers::{ToCpiHandle, Token, Token2022, TokenInterface},
    },
    bytes::Bytes,
    core::mem::MaybeUninit,
    cover::{Cover, Place, Unmatched, Whole},
};

/// The most accounts the runtime takes in one instruction, whose accounts it numbers in a `u8`.
const MAX_INSTRUCTION_ACCOUNTS: usize = 255;

/// The most accounts and the most data of a batch built in its caller's own stack frame, where the
/// compiler sees the handles.
const INLINE_ACCOUNTS: usize = 16;
const INLINE_DATA_LEN: usize = 128;

/// Room for the data of a batch that shares one stack frame with all of its accounts.
const SMALL_DATA_LEN: usize = 512;

/// The token instructions of one `batch` call: a `*Step`, an array of steps, an `Option` whose
/// `None` sends nothing, steps with a condition from [`when`](Self::when), or a tuple of up to 12
/// of any of these.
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

    /// Whether any of the steps is an instruction only Token-2022 has.
    const TOKEN_2022_ONLY: bool;

    /// These steps, sent only if `condition` is true. It costs less than an `Option` of them,
    /// which hides from the compiler which accounts they name.
    #[inline(always)]
    fn when(self, condition: bool) -> When<Self>
    where
        Self: Sized,
    {
        When {
            steps: self,
            condition,
        }
    }

    #[doc(hidden)]
    fn sends_nothing(&self) -> bool;

    /// Appends the accounts, the first of them at `place`. `batch` tells which of them another
    /// step describes.
    #[doc(hidden)]
    fn write_accounts<'s>(
        &'s self,
        place: Place,
        batch: &impl Cover,
        accounts: &mut CpiList<'_, 's>,
    ) -> Result<()>;

    /// What the accounts that are certain to be sent, and are before the index `before`, do for
    /// `wanted`. The first account of these steps is at `place`.
    #[doc(hidden)]
    fn find(&self, wanted: &CpiHandle<'_>, place: Place, before: usize) -> Covered;

    #[doc(hidden)]
    fn write_data(&self, data: &mut Bytes<'_>) -> Result<()>;

    /// Logs each step's name and sends it as a CPI of its own.
    #[doc(hidden)]
    fn send_each(&self, program: CpiHandle<'_>, signer_seeds: &[CpiSigner<'_, '_>]) -> Result<()>;
}

impl<S: BatchSteps> BatchSteps for Option<S> {
    const ACCOUNTS: usize = S::ACCOUNTS;
    const DATA_LEN: usize = S::DATA_LEN;
    const TOKEN_2022_ONLY: bool = S::TOKEN_2022_ONLY;

    #[inline(always)]
    fn sends_nothing(&self) -> bool {
        match self {
            Some(steps) => steps.sends_nothing(),
            None => true,
        }
    }

    #[inline(always)]
    fn write_accounts<'s>(
        &'s self,
        place: Place,
        batch: &impl Cover,
        accounts: &mut CpiList<'_, 's>,
    ) -> Result<()> {
        match self {
            Some(steps) => steps.write_accounts(place.uncertain(), batch, accounts),
            None => Ok(()),
        }
    }

    #[inline(always)]
    fn find(&self, _wanted: &CpiHandle<'_>, _place: Place, _before: usize) -> Covered {
        Covered::default()
    }

    #[inline(always)]
    fn write_data(&self, data: &mut Bytes<'_>) -> Result<()> {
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
    const TOKEN_2022_ONLY: bool = S::TOKEN_2022_ONLY;

    #[inline(always)]
    fn sends_nothing(&self) -> bool {
        self.iter().all(S::sends_nothing)
    }

    #[inline(always)]
    fn write_accounts<'s>(
        &'s self,
        place: Place,
        batch: &impl Cover,
        accounts: &mut CpiList<'_, 's>,
    ) -> Result<()> {
        for steps in self {
            steps.write_accounts(place.uncertain(), batch, accounts)?;
        }
        Ok(())
    }

    /// No other step relies on an array, whose accounts are not matched one by one.
    #[inline(always)]
    fn find(&self, _wanted: &CpiHandle<'_>, _place: Place, _before: usize) -> Covered {
        Covered::default()
    }

    #[inline(always)]
    fn write_data(&self, data: &mut Bytes<'_>) -> Result<()> {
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
            const TOKEN_2022_ONLY: bool = $($steps::TOKEN_2022_ONLY)||+;

            #[inline(always)]
            fn sends_nothing(&self) -> bool {
                $(self.$index.sends_nothing())&&+
            }

            #[inline(always)]
            fn write_accounts<'s>(
                &'s self,
                mut place: Place,
                batch: &impl Cover,
                accounts: &mut CpiList<'_, 's>,
            ) -> Result<()> {
                $(
                    let steps = place.take($steps::ACCOUNTS);
                    self.$index.write_accounts(steps, batch, accounts)?;
                )+
                Ok(())
            }

            #[inline(always)]
            fn find(&self, wanted: &CpiHandle<'_>, mut place: Place, before: usize) -> Covered {
                let mut covered = Covered::default();
                $(
                    let steps = place.take($steps::ACCOUNTS);
                    let found = self.$index.find(wanted, steps, before);
                    covered.info |= found.info;
                    covered.borrow_check |= found.borrow_check;
                )+
                covered
            }

            #[inline(always)]
            fn write_data(&self, data: &mut Bytes<'_>) -> Result<()> {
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

/// A token program account, which gives the handle a batch is sent to.
pub(super) trait BatchProgram {
    /// Refuses steps of Token-2022 on a program that is not it: while compiling where the type
    /// tells, and with `ProgramIdMismatch` where only the address does.
    fn batch_handle<S: BatchSteps>(&self) -> Result<CpiHandle<'_>>;
}

impl BatchProgram for Program<Token> {
    #[inline(always)]
    fn batch_handle<S: BatchSteps>(&self) -> Result<CpiHandle<'_>> {
        const {
            assert!(
                !S::TOKEN_2022_ONLY,
                "Naclac Error: this token batch has an extension step, which only Token-2022 has. \
                 Send it to a `Program<Token2022>`."
            );
        }
        Ok(self.to_cpi_handle())
    }
}

impl BatchProgram for Program<Token2022> {
    #[inline(always)]
    fn batch_handle<S: BatchSteps>(&self) -> Result<CpiHandle<'_>> {
        Ok(self.to_cpi_handle())
    }
}

impl BatchProgram for Interface<TokenInterface> {
    #[inline(always)]
    fn batch_handle<S: BatchSteps>(&self) -> Result<CpiHandle<'_>> {
        if const { S::TOKEN_2022_ONLY } {
            return self.token_2022_handle();
        }
        Ok(self.to_cpi_handle())
    }
}

/// Sends `steps` to `program` in one CPI, or each in its own with the `debug-mode` feature. It
/// fails with `InvalidArgument` when there is no step to send.
#[inline(always)]
pub(crate) fn send_batch<S: BatchSteps>(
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
        assert!(
            data_len::<S>() <= STACK_DATA_LEN,
            "Naclac Error: this token batch may take more than 3072 bytes of instruction data. \
             Split it into two batches."
        );
    }
    if steps.sends_nothing() {
        return Err(ProgramError::InvalidArgument);
    }
    if cfg!(feature = "debug-mode") {
        return steps.send_each(program, signer_seeds);
    }
    if const { S::ACCOUNTS <= 8 && data_len::<S>() <= INLINE_DATA_LEN } {
        build_and_send::<S, 8, INLINE_DATA_LEN>(program, steps, &Whole(steps), signer_seeds)
    } else if const { S::ACCOUNTS <= INLINE_ACCOUNTS && data_len::<S>() <= INLINE_DATA_LEN } {
        let batch = Whole(steps);
        build_and_send::<S, INLINE_ACCOUNTS, INLINE_DATA_LEN>(program, steps, &batch, signer_seeds)
    } else if const { S::ACCOUNTS <= 32 && data_len::<S>() <= SMALL_DATA_LEN } {
        send_small(program, steps, signer_seeds)
    } else {
        send_large(program, steps, signer_seeds)
    }
}

/// The most bytes of the whole instruction data: the discriminator, then the steps.
const fn data_len<S: BatchSteps>() -> usize {
    S::DATA_LEN + 1
}

/// Builds and sends a batch of at most `SLOTS` accounts and `DATA` bytes in the frame of the
/// function it is inlined into.
#[inline(always)]
fn build_and_send<S: BatchSteps, const SLOTS: usize, const DATA: usize>(
    program: CpiHandle<'_>,
    steps: &S,
    batch: &impl Cover,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut metas = [const { MaybeUninit::uninit() }; SLOTS];
    let mut infos = [const { MaybeUninit::uninit() }; SLOTS];
    let mut data = [const { MaybeUninit::uninit() }; DATA];
    let accounts = CpiList::new(&mut metas, &mut infos);
    fill_and_send(program, steps, batch, accounts, &mut data, signer_seeds)
}

#[inline(never)]
fn send_small<S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    build_and_send::<S, 32, SMALL_DATA_LEN>(program, steps, &Unmatched, signer_seeds)
}

/// Sends a batch whose accounts are on the stack up to `MAX_CPI_ACCOUNTS`, and on the heap above.
#[inline(never)]
fn send_large<S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut data = [const { MaybeUninit::uninit() }; STACK_DATA_LEN];
    if const { S::ACCOUNTS <= MAX_CPI_ACCOUNTS } {
        return send_with_stack_metas(program, steps, &mut data, signer_seeds);
    }
    let mut metas = Vec::with_capacity(S::ACCOUNTS);
    let mut infos = Vec::with_capacity(S::ACCOUNTS);
    let accounts = CpiList::new(metas.spare_capacity_mut(), infos.spare_capacity_mut());
    fill_and_send(
        program,
        steps,
        &Unmatched,
        accounts,
        &mut data,
        signer_seeds,
    )
}

#[inline(never)]
fn send_with_stack_metas<S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &S,
    data: &mut [MaybeUninit<u8>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut metas = [const { MaybeUninit::uninit() }; MAX_CPI_ACCOUNTS];
    send_with_stack_infos(program, steps, &mut metas, data, signer_seeds)
}

/// Holds the infos of `MAX_CPI_ACCOUNTS` accounts, which do not fit one frame with their metas.
#[inline(never)]
fn send_with_stack_infos<'s, S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &'s S,
    metas: &mut [MaybeUninit<CpiMeta<'s>>],
    data: &mut [MaybeUninit<u8>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut infos = [const { MaybeUninit::<CpiInfo<'s>>::uninit() }; MAX_CPI_ACCOUNTS];
    let accounts = CpiList::new(metas, &mut infos);
    fill_and_send(program, steps, &Unmatched, accounts, data, signer_seeds)
}

#[inline(always)]
fn fill_and_send<'s, S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: &'s S,
    batch: &impl Cover,
    mut accounts: CpiList<'_, 's>,
    data: &mut [MaybeUninit<u8>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut data = Bytes::new(data);
    data.push(BATCH)?;
    steps.write_data(&mut data)?;
    let place = Place {
        index: 0,
        is_certain: true,
    };
    steps.write_accounts(place, batch, &mut accounts)?;
    // SAFETY: the line above checked every account sent writable, as `Cover` leaves out a check
    // only where another place makes it, and nothing borrows an account after it.
    unsafe { accounts.invoke(&program, data.written(), signer_seeds) }
}

#[cfg(test)]
#[path = "../../../tests/unit/token/batch.rs"]
mod tests;
