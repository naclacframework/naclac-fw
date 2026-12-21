//! The owner check shared by every layout of `InterfaceAccount`.

/// Whether `info`'s owner is one of the programs `T::OWNERS` lists.
pub(super) fn check_interface_owner<T: crate::wrappers::ValidateInterfaceLayout>(
    info: &crate::prelude::UncheckedAccount,
) -> core::result::Result<(), crate::prelude::NaclacError> {
    if !T::OWNERS.contains(&crate::wrappers::Owner::program_owner(info)) {
        return Err(crate::prelude::NaclacError::ConstraintOwner);
    }
    Ok(())
}
