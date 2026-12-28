//! Design sketch, not compiled: the handler of `examples/escrow/programs/escrow/src/instructions/
//! take.rs` with its three token calls sent as one batch. The `Take` accounts struct is unchanged.

pub fn take(ctx: Context<Take>, id: u64) -> Result {
    let amount_a = ctx.accounts.escrow_state.amount_a;
    let amount_b = ctx.accounts.escrow_state.amount_b;

    ctx.accounts
        .with_escrow_state_signer(id, ctx.bumps.escrow_state, |accounts, signer| {
            let decimals_a = accounts.mint_a.decimals();
            let decimals_b = accounts.mint_b.decimals();

            let mint_a = accounts.mint_a.to_cpi_handle();
            let mint_b = accounts.mint_b.to_cpi_handle();
            let taker = accounts.taker.to_cpi_handle();
            let escrow = accounts.escrow_state.to_cpi_handle();
            let vault = accounts.vault_token_account.to_cpi_handle_mut();
            let taker_a = accounts.taker_token_account_a.to_cpi_handle_mut();
            let taker_b = accounts.taker_token_account_b.to_cpi_handle_mut();
            let maker_b = accounts.maker_token_account_b.to_cpi_handle_mut();
            let maker = accounts.maker.to_cpi_handle_mut();

            accounts.token_program.batch_signed(signer, |batch| {
                batch.transfer_checked(&taker_b, mint_b, &maker_b, taker, amount_b, decimals_b);
                batch.transfer_checked(&vault, mint_a, &taker_a, escrow, amount_a, decimals_a);
                batch.close_account(&vault, &maker, escrow);
            })
        })?;

    emit!(EscrowExchanged {
        taker: ctx.accounts.taker.address(),
        amount_a,
        amount_b,
    });

    Ok(())
}
