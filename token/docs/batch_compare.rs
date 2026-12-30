//! `batch`: the old way first, then the new way. Not part of any crate, so nothing here is
//! compiled. The "OLD" code is copied from the repo; the "NEW" code is a draft.

// =================================================================================================
// 1. YOUR HANDLER, OLD
//    examples/escrow/programs/escrow/src/instructions/take.rs: three calls to the token program.
// =================================================================================================

pub fn take_old(ctx: Context<Take>, id: u64) -> Result {
    let decimals_b = ctx.accounts.mint_b.decimals();
    ctx.accounts.token_program.transfer_checked(
        TransferCheckedAccounts {
            from: &mut ctx.accounts.taker_token_account_b,
            mint: &ctx.accounts.mint_b,
            to: &mut ctx.accounts.maker_token_account_b,
            authority: &ctx.accounts.taker,
        },
        ctx.accounts.escrow_state.amount_b,
        decimals_b,
    )?;

    ctx.accounts
        .with_escrow_state_signer(id, ctx.bumps.escrow_state, |accounts, signer| {
            let decimals_a = accounts.mint_a.decimals();
            accounts.token_program.transfer_checked_signed(
                TransferCheckedAccounts {
                    from: &mut accounts.vault_token_account,
                    mint: &accounts.mint_a,
                    to: &mut accounts.taker_token_account_a,
                    authority: &accounts.escrow_state,
                },
                accounts.escrow_state.amount_a,
                decimals_a,
                signer,
            )?;

            accounts.token_program.close_account_signed(
                CloseAccountAccounts {
                    account: &mut accounts.vault_token_account,
                    destination: &mut accounts.maker,
                    authority: &accounts.escrow_state,
                },
                signer,
            )
        })?;

    emit!(EscrowExchanged {
        taker: ctx.accounts.taker.address(),
        amount_a: ctx.accounts.escrow_state.amount_a,
        amount_b: ctx.accounts.escrow_state.amount_b,
    });

    Ok(())
}

// =================================================================================================
// 1. YOUR HANDLER, NEW
//    The same three steps in one call. The `Take` accounts struct does not change.
// =================================================================================================

pub fn take_new(ctx: Context<Take>, id: u64) -> Result {
    let amount_a = ctx.accounts.escrow_state.amount_a;
    let amount_b = ctx.accounts.escrow_state.amount_b;

    ctx.accounts
        .with_escrow_state_signer(id, ctx.bumps.escrow_state, |accounts, signer| {
            let decimals_a = accounts.mint_a.decimals();
            let decimals_b = accounts.mint_b.decimals();

            let cpi = accounts.cpi_handles();
            cpi.token_program.batch_signed(
                (
                    TransferCheckedStep {
                        from: &cpi.taker_token_account_b,
                        mint: &cpi.mint_b,
                        to: &cpi.maker_token_account_b,
                        authority: &cpi.taker,
                        amount: amount_b,
                        decimals: decimals_b,
                    },
                    TransferCheckedStep {
                        from: &cpi.vault_token_account,
                        mint: &cpi.mint_a,
                        to: &cpi.taker_token_account_a,
                        authority: &cpi.escrow_state,
                        amount: amount_a,
                        decimals: decimals_a,
                    },
                    CloseAccountStep {
                        account: &cpi.vault_token_account,
                        destination: &cpi.maker,
                        authority: &cpi.escrow_state,
                    },
                ),
                signer,
            )
        })?;

    emit!(EscrowExchanged {
        taker: ctx.accounts.taker.address(),
        amount_a,
        amount_b,
    });

    Ok(())
}

// =================================================================================================
// 2. INSIDE THE FRAMEWORK, OLD
//    token/src/token/close_account.rs (`solana`): each instruction sends itself.
// =================================================================================================

fn close_account_old() -> Result<()> {
    invoke(
        program,
        [
            (CpiHandle::from(account), Role::Writable),
            (CpiHandle::from(destination), Role::Writable),
            (authority, Role::ReadonlySigner),
        ],
        &[CLOSE_ACCOUNT],
        signer_seeds,
    )
}

// =================================================================================================
// 2. INSIDE THE FRAMEWORK, NEW
//    The steps are plain values, so the compiler knows the account count.
//    Up to 64 accounts: stack. Above: heap on `solana`; heap on pinocchio with `cpi-heap`, and
//    a compile error there without it.
// =================================================================================================

/// What `#[derive(Accounts)]` would generate for `Take`: a `mut` field gives a `CpiHandleMut`, a
/// program field stays a program, and any other field gives a `CpiHandle`. It holds the accounts
/// exclusively, so no reference into their data can be alive when the batch is sent.
pub struct TakeCpiHandles<'a> {
    pub taker: CpiHandleMut<'a>,
    pub maker: CpiHandleMut<'a>,
    pub mint_a: CpiHandle<'a>,
    pub mint_b: CpiHandle<'a>,
    pub escrow_state: CpiHandleMut<'a>,
    pub vault_token_account: CpiHandleMut<'a>,
    pub taker_token_account_a: CpiHandleMut<'a>,
    pub taker_token_account_b: CpiHandleMut<'a>,
    pub maker_token_account_b: CpiHandleMut<'a>,
    pub token_program: &'a Program<Token>,
    pub system_program: &'a Program<System>,
}

/// Implemented by `CpiHandle` and `CpiHandleMut`, so a slot that is only read takes either.
pub trait AsCpiHandle {
    fn as_handle(&self) -> CpiHandle<'_>;
}

/// One step, or several: a tuple of steps, an array of them, or an `Option` of one.
pub trait BatchSteps {
    /// The most accounts these steps send, known when compiling.
    const ACCOUNTS: usize;

    /// Each account with whether it is sent writable and as a signer.
    fn accounts(&self) -> impl Iterator<Item = (CpiHandle<'_>, bool, bool)> + Clone;

    /// Appends each step's account count, data length and data.
    fn write_data(&self, data: &mut DataBuf<BATCH_DATA>);
}

/// A slot the token program writes takes only a `CpiHandleMut`, so an account that is not `mut`
/// does not compile there.
pub struct CloseAccountStep<'a, A> {
    pub account: &'a CpiHandleMut<'a>,
    pub destination: &'a CpiHandleMut<'a>,
    pub authority: &'a A,
}

impl<A: AsCpiHandle> BatchSteps for CloseAccountStep<'_, A> {
    const ACCOUNTS: usize = 3;

    fn accounts(&self) -> impl Iterator<Item = (CpiHandle<'_>, bool, bool)> + Clone {
        [
            (self.account.as_handle(), true, false),
            (self.destination.as_handle(), true, false),
            (self.authority.as_handle(), false, true),
        ]
        .into_iter()
    }

    fn write_data(&self, data: &mut DataBuf<BATCH_DATA>) {
        data.extend_from_slice(&[3, 1, CLOSE_ACCOUNT]);
    }
}

/// A macro writes this for tuples of 1 to 12 steps.
impl<A: BatchSteps, B: BatchSteps> BatchSteps for (A, B) {
    const ACCOUNTS: usize = A::ACCOUNTS + B::ACCOUNTS;

    fn accounts(&self) -> impl Iterator<Item = (CpiHandle<'_>, bool, bool)> + Clone {
        self.0.accounts().chain(self.1.accounts())
    }

    fn write_data(&self, data: &mut DataBuf<BATCH_DATA>) {
        self.0.write_data(data);
        self.1.write_data(data);
    }
}

/// The method behind `token_program.batch_signed(steps, signer)`.
fn batch_signed<S: BatchSteps>(
    program: CpiHandle<'_>,
    steps: S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    const {
        assert!(
            S::ACCOUNTS <= MAX_CPI_ACCOUNTS || HEAP_CALLS,
            "Naclac Error: this batch sends more than 64 accounts. Enable `cpi-heap`, or split it."
        )
    };
    if const { S::ACCOUNTS <= 16 } {
        send_batch::<S, 16>(program, &steps, signer_seeds)
    } else if const { S::ACCOUNTS <= 32 } {
        send_batch::<S, 32>(program, &steps, signer_seeds)
    } else {
        send_batch::<S, MAX_CPI_ACCOUNTS>(program, &steps, signer_seeds)
    }
}

/// `SLOTS` is the stack room for accounts. Only the accounts and bytes sent are written. A batch
/// whose optional steps are all `None` is refused.
#[inline(never)]
fn send_batch<S: BatchSteps, const SLOTS: usize>(
    program: CpiHandle<'_>,
    steps: &S,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut data = DataBuf::<BATCH_DATA>::new();
    data.push(BATCH);
    steps.write_data(&mut data);
    if data.as_slice().len() == 1 {
        return Err(NaclacError::EmptyBatch.into());
    }
    // `solana` calls `invoke_signed_accounts::<SLOTS>` here with the same accounts.
    invoke_signed_pinocchio_listed::<SLOTS>(
        &program,
        steps.accounts(),
        data.as_slice(),
        signer_seeds,
    )
}
