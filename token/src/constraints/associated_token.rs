//! The `associated_token::` constraint: address checks and creation through the Associated
//! Token Program.

use {
    super::{token_program_address, ConstraintTarget},
    crate::{
        associated_token::{
            check_associated_token_address, create, create_idempotent,
            create_idempotent_with_extra_accounts_signed, find_associated_token_bump,
            AtaCpiAccounts,
        },
        prelude::{
            Address, CpiHandle, CpiHandleMut, NaclacError, Owner, UncheckedAccount,
            ASSOCIATED_TOKEN_PROGRAM_ID,
        },
        token::TokenAccount,
        wrappers::{NaclacAccount, ToAddress, ToUncheckedAccount},
    },
    naclac_core::{
        constraint::{
            AccountConstraint, AccountConstraintCreate, ConstraintCreation, ConstraintRules,
        },
        constraint_args,
    },
};

#[constraint_args]
#[derive(Default)]
pub struct Args {
    pub mint: Option<UncheckedAccount>,
    pub authority: Option<UncheckedAccount>,
    pub bump: Option<u8>,
    pub token_program: Option<UncheckedAccount>,
    pub associated_token_program: Option<UncheckedAccount>,
}

pub struct Constraint;

pub const RULES: ConstraintRules = ConstraintRules { rules: &[] };

impl<A> AccountConstraint<A> for Constraint
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
{
    type Args<'a> = Args;

    #[inline(always)]
    fn check(account: &A, args: &Args) -> core::result::Result<(), NaclacError> {
        account_data!(account => info, data);
        let (Some(mint), Some(authority), Some(token_program)) =
            (&args.mint, &args.authority, &args.token_program)
        else {
            return Err(NaclacError::ConstraintAccountIsNone);
        };
        let mint = ToAddress::address(mint);
        let authority = ToAddress::address(authority);
        TokenAccount::check_mint(data, &mint)?;
        TokenAccount::check_authority(data, &authority)?;

        let token_program = ToAddress::address(token_program);
        if Owner::program_owner(&info) != token_program {
            return Err(NaclacError::ConstraintOwner);
        }

        #[cfg(feature = "pinocchio")]
        let actual: &Address = Address::from_address_ref(info.view.address());
        #[cfg(not(feature = "pinocchio"))]
        let actual_owned = ToAddress::address(&info);
        #[cfg(not(feature = "pinocchio"))]
        let actual: &Address = &actual_owned;
        if let Some(bump) = args.bump {
            return check_associated_token_address(
                actual,
                &authority,
                &token_program,
                &mint,
                bump,
            );
        }
        if find_associated_token_bump(actual, &authority, &token_program, &mint).is_none() {
            return Err(NaclacError::ConstraintSeeds);
        }
        Ok(())
    }
}

impl<A> AccountConstraintCreate<A> for Constraint
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
{
    #[inline(always)]
    fn create(args: &Args, creation: ConstraintCreation<'_>) -> crate::prelude::Result<()> {
        let index = creation.index;
        let (Some(mint), Some(authority), Some(token_program), Some(program)) = (
            args.mint,
            args.authority,
            args.token_program,
            args.associated_token_program,
        ) else {
            return Err(NaclacError::ConstraintAccountIsNone.err(index));
        };
        token_program_address(Some(&token_program)).map_err(|e| e.err(index))?;
        if ToAddress::address(&program) != ASSOCIATED_TOKEN_PROGRAM_ID {
            return Err(NaclacError::ProgramIdMismatch.err(index));
        }

        let program = CpiHandle::new(program);
        let accounts = AtaCpiAccounts {
            payer: CpiHandleMut::new(creation.payer),
            associated_token: CpiHandleMut::new(creation.account),
            authority: CpiHandle::new(authority),
            mint: CpiHandle::new(mint),
            system_program: CpiHandle::new(creation.system_program),
            token_program: CpiHandle::new(token_program),
        };
        match creation.extra_accounts {
            Some(extra_accounts) => create_idempotent_with_extra_accounts_signed(
                program,
                accounts,
                extra_accounts,
                creation.payer_signer_seeds,
            ),
            None if creation.idempotent => create_idempotent(program, accounts),
            None => create(program, accounts),
        }
    }
}
