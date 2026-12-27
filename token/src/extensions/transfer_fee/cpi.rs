//! `TransferFeeCpi`: the transfer fee instructions as methods on the token program.

use {
    super::instructions::*,
    super::super::Token2022Program,
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result},
};

pub trait TransferFeeCpi: Token2022Program {
    /// Initializes `TransferFeeConfig` on a mint; call before `initialize_mint`.
    fn initialize_transfer_fee_config(
        &self,
        mint: CpiHandleMut<'_>,
        transfer_fee_config_authority: Option<&Address>,
        withdraw_withheld_authority: Option<&Address>,
        transfer_fee_basis_points: u16,
        maximum_fee: u64,
    ) -> Result<()> {
        initialize_transfer_fee_config(
            self.token_2022_handle()?,
            mint,
            transfer_fee_config_authority,
            withdraw_withheld_authority,
            transfer_fee_basis_points,
            maximum_fee,
        )
    }

    /// Changes the fee rate and cap, signed by the fee config authority.
    fn set_transfer_fee(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        transfer_fee_basis_points: u16,
        maximum_fee: u64,
    ) -> Result<()> {
        self.set_transfer_fee_signed(
            mint,
            authority,
            transfer_fee_basis_points,
            maximum_fee,
            &[],
        )
    }

    fn set_transfer_fee_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        transfer_fee_basis_points: u16,
        maximum_fee: u64,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        set_transfer_fee_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            transfer_fee_basis_points,
            maximum_fee,
            signer_seeds,
        )
    }

    /// `transfer_checked` that states the fee the sender expects to pay.
    fn transfer_checked_with_fee(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        params: TransferCheckedWithFeeParams,
    ) -> Result<()> {
        self.transfer_checked_with_fee_signed(source, mint, destination, authority, params, &[])
    }

    fn transfer_checked_with_fee_signed(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        params: TransferCheckedWithFeeParams,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        transfer_checked_with_fee_signed(
            self.token_2022_handle()?,
            source,
            mint,
            destination,
            authority,
            params,
            signer_seeds,
        )
    }

    /// Sweeps withheld fees from `sources` into `mint`; no signature is needed.
    fn harvest_withheld_tokens_to_mint(
        &self,
        mint: CpiHandleMut<'_>,
        sources: &[CpiHandle<'_>],
    ) -> Result<()> {
        harvest_withheld_tokens_to_mint(self.token_2022_handle()?, mint, sources)
    }

    /// Moves the fees held on `mint` to `destination`, signed by the withdraw authority.
    fn withdraw_withheld_tokens_from_mint(
        &self,
        mint: CpiHandleMut<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
    ) -> Result<()> {
        self.withdraw_withheld_tokens_from_mint_signed(mint, destination, authority, &[])
    }

    fn withdraw_withheld_tokens_from_mint_signed(
        &self,
        mint: CpiHandleMut<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        withdraw_withheld_tokens_from_mint_signed(
            self.token_2022_handle()?,
            mint,
            destination,
            authority,
            signer_seeds,
        )
    }

    /// Moves the fees held on `sources` to `destination`, signed by the withdraw authority.
    fn withdraw_withheld_tokens_from_accounts(
        &self,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        sources: &[CpiHandle<'_>],
    ) -> Result<()> {
        self.withdraw_withheld_tokens_from_accounts_signed(
            mint,
            destination,
            authority,
            sources,
            &[],
        )
    }

    fn withdraw_withheld_tokens_from_accounts_signed(
        &self,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        sources: &[CpiHandle<'_>],
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        withdraw_withheld_tokens_from_accounts_signed(
            self.token_2022_handle()?,
            mint,
            destination,
            authority,
            sources,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> TransferFeeCpi for P {}
