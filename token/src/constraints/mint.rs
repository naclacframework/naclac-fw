//! The `mint::` constraint: checks and `init` for a mint.

use {
    super::{
        require_owned_by, require_token_program_owner, token_program_address, ConstraintTarget,
    },
    crate::{
        prelude::{
            Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, UncheckedAccount,
            ValidateInterfaceLayout,
        },
        token::{initialize_mint, Mint},
        wrappers::{NaclacAccount, ToUncheckedAccount},
    },
    naclac_core::{
        constraint::{AccountConstraint, AccountConstraintInit, ConstraintRules},
        constraint_args,
    },
};

#[constraint_args]
#[derive(Default)]
pub struct Args {
    pub decimals: Option<u8>,
    /// `Some(None)` is a mint without a mint authority.
    pub authority: Option<Option<Address>>,
    /// `Some(None)` is a mint without a freeze authority.
    pub freeze_authority: Option<Option<Address>>,
    pub token_program: Option<UncheckedAccount>,
}

pub struct Constraint;

pub const RULES: ConstraintRules = ConstraintRules { rules: &[] };

impl<A> AccountConstraint<A> for Constraint
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<Mint>,
{
    type Args<'a> = Args;

    #[inline(always)]
    fn check(account: &A, args: &Args) -> core::result::Result<(), NaclacError> {
        account_data!(account => info, data);
        require_owned_by(&info, args.token_program.as_ref())?;
        if !A::OWNER_VALIDATED {
            require_token_program_owner(&info)?;
        }
        if let Some(decimals) = args.decimals {
            Mint::check_decimals(data, decimals)?;
        }
        match &args.authority {
            Some(Some(authority)) => Mint::check_authority(data, authority)?,
            Some(None) => Mint::check_no_authority(data)?,
            None => {}
        }
        match &args.freeze_authority {
            Some(Some(authority)) => Mint::check_freeze_authority(data, authority)?,
            Some(None) => Mint::check_no_freeze_authority(data)?,
            None => {}
        }
        // The typed wrappers `ConstraintTarget` allows validated the layout when they loaded.
        if !A::OWNER_VALIDATED {
            Mint::validate_interface_layout(data)?;
        }
        Ok(())
    }
}

impl<A> AccountConstraintInit<A> for Constraint
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<Mint>,
{
    #[inline(always)]
    unsafe fn space(_args: &Args) -> core::result::Result<usize, NaclacError> {
        Ok(82)
    }

    #[inline(always)]
    fn owner(args: &Args) -> core::result::Result<Address, NaclacError> {
        token_program_address(args.token_program.as_ref())
    }

    #[inline(always)]
    fn initialize(
        account: &UncheckedAccount,
        index: usize,
        args: &Args,
        _signer_seeds: &[CpiSigner<'_, '_>],
    ) -> crate::prelude::Result<()> {
        let (Some(token_program), Some(decimals), Some(Some(authority))) =
            (args.token_program, args.decimals, &args.authority)
        else {
            return Err(NaclacError::ConstraintAccountIsNone.err(index));
        };
        // `InitializeMint2` takes no signer, so the account's seeds are not forwarded.
        initialize_mint(
            CpiHandle::new(token_program),
            CpiHandleMut::new(*account),
            decimals,
            authority,
            args.freeze_authority.as_ref().and_then(Option::as_ref),
        )
    }
}
