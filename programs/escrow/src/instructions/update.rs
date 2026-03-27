use anchor_lang::prelude::*;



use crate::{error::EscrowError, state::Escrow};

#[derive(Accounts)]
pub struct Update<'info> {
    #[account(mut)]
    pub maker: Signer<'info>,

    #[account(
        mut,
        seeds = [b"escrow", maker.key().as_ref(), escrow.seed.to_le_bytes().as_ref()],
        bump = escrow.bump,
        has_one = maker @ EscrowError::InvalidMaker,
        

    )]
    pub escrow: Account<'info, Escrow>,

    

  
}

impl<'info> Update<'info> {
    fn update_ask(&mut self, new_amount: u64) -> Result<()> {
        self.escrow.receive = new_amount;

        Ok(())
    }
}

pub fn handler(ctx: Context<Update>, new_amount: u64) -> Result<()> {
    require_gt!(new_amount, 0, EscrowError::InvalidAmount);

    ctx.accounts.update_ask(new_amount)?;
    Ok(())
}
