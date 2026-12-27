use {crate::state::Receipt, naclac_lang::prelude::*};

#[derive(Accounts)]
pub struct Audit {
    #[account(mut)]
    pub receipt: Option<Account<Receipt>>,
}
