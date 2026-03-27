use crate::state::Escrow;
use anchor_lang::{ prelude::*};
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        close_account, transfer_checked, CloseAccount, Mint, TokenAccount, TokenInterface,
        TransferChecked,
    },
};
use crate::error::EscrowError;

#[derive(Accounts)]
pub struct Expire<'info> {
    #[account(mut)]
    pub caller: Signer<'info>,

    #[account(mut)]
pub maker: SystemAccount<'info>, // ← receives rent, doesn't need to sign

    #[account(
        mut,
        close = maker,
        seeds = [b"escrow", escrow.maker.as_ref(), escrow.seed.to_le_bytes().as_ref()],
        bump = escrow.bump,
        has_one = maker,
        has_one = mint_a
        
    )]
    pub escrow: Account<'info, Escrow>,

    #[account(mint::token_program = token_program)]
    pub mint_a: InterfaceAccount<'info, Mint>,

    // ← vault before maker_ata_a
    #[account(
        mut,
        associated_token::mint = mint_a,
        associated_token::authority = escrow,
        associated_token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
    
    init_if_needed,          // ← create if it doesn't exist
    payer = caller,
    associated_token::mint = mint_a,
    associated_token::authority = maker,
    associated_token::token_program = token_program
)]
    pub maker_ata_a: InterfaceAccount<'info, TokenAccount>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

impl <'info> Expire<'info> {
    
        
    fn refund_after_expiration(&mut self) -> Result<()> {
        require!(Clock::get()?.unix_timestamp >= self.escrow.expiry_date, EscrowError::NotExpiredYet);
        let signer_seeds: [&[&[u8]]; 1] = [&[
            b"escrow",
            self.escrow.maker.as_ref(),
            &self.escrow.seed.to_le_bytes()[..],
            &[self.escrow.bump],
        ]];
  
            transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.vault.to_account_info(),
                    to: self.maker_ata_a.to_account_info(),
                    mint: self.mint_a.to_account_info(),
                    authority: self.escrow.to_account_info(),
                },
                &signer_seeds,
            ),
            self.vault.amount,
            self.mint_a.decimals,
        )?;

        close_account(CpiContext::new_with_signer(
            self.token_program.to_account_info(),
            CloseAccount {
                account: self.vault.to_account_info(),
                authority: self.escrow.to_account_info(),
                destination: self.maker.to_account_info()
            },
            &signer_seeds,
        ))?;

        Ok(())
        
    }
}

pub fn handler(ctx: Context<Expire>) -> Result<()> {
    
    ctx.accounts.refund_after_expiration()
}
