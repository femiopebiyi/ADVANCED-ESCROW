use anchor_lang::prelude::*;

use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        transfer_checked,

        Mint,
        TokenAccount,
        TokenInterface,
        TransferChecked, // ← all from token_interface
    },
};

use crate::error::EscrowError;
use crate::state::Escrow;

#[derive(Accounts)]
pub struct PartialTake<'info> {
    #[account(mut)]
    pub taker: Signer<'info>,
    #[account(mut)]
    pub maker: SystemAccount<'info>,

    #[account(
      mut,
      seeds = [b"escrow", maker.key().as_ref(), escrow.seed.to_le_bytes().as_ref()],
      bump = escrow.bump,
      has_one = maker @ EscrowError::InvalidMaker,
      has_one = mint_a @ EscrowError::InvalidMintA,
      has_one = mint_b @ EscrowError::InvalidMintB,
  )]
    pub escrow: Box<Account<'info, Escrow>>,

    /// Token Accounts
    pub mint_a: Box<InterfaceAccount<'info, Mint>>,
    pub mint_b: Box<InterfaceAccount<'info, Mint>>,
    #[account(
      mut,
      associated_token::mint = mint_a,
      associated_token::authority = escrow,
      associated_token::token_program = token_program
  )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
      init_if_needed,
      payer = taker,
      associated_token::mint = mint_a,
      associated_token::authority = taker,
      associated_token::token_program = token_program
  )]
    pub taker_ata_a: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
      mut,
      associated_token::mint = mint_b,
      associated_token::authority = taker,
      associated_token::token_program = token_program
  )]
    pub taker_ata_b: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
      init_if_needed,
      payer = taker,
      associated_token::mint = mint_b,
      associated_token::authority = maker,
      associated_token::token_program = token_program
  )]
    pub maker_ata_b: Box<InterfaceAccount<'info, TokenAccount>>,

    /// Programs
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

impl<'info> PartialTake<'info> {
    fn transfer_part(&mut self, part_amount: u64) -> Result<()> {
        require_gt!(part_amount, 0, EscrowError::InvalidAmount);

        let signer_seeds: [&[&[u8]]; 1] = [&[
            b"escrow",
            self.maker.to_account_info().key.as_ref(),
            &self.escrow.seed.to_le_bytes()[..],
            &[self.escrow.bump],
        ]];

        // calculate proportional Token A amount
        let token_a_amount = (part_amount as u128)
            .checked_mul(self.vault.amount as u128)
            .unwrap()
            .checked_div(self.escrow.receive as u128)
            .unwrap() as u64;

        // transfer proportional Token A from vault to taker
        transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.vault.to_account_info(),
                    to: self.taker_ata_a.to_account_info(),
                    mint: self.mint_a.to_account_info(),
                    authority: self.escrow.to_account_info(),
                },
                &signer_seeds,
            ),
            token_a_amount,
            self.mint_a.decimals,
        )?;

        // transfer Token B from taker to maker
        transfer_checked(
            CpiContext::new(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.taker_ata_b.to_account_info(),
                    to: self.maker_ata_b.to_account_info(),
                    mint: self.mint_b.to_account_info(),
                    authority: self.taker.to_account_info(),
                },
            ),
            part_amount,
            self.mint_b.decimals,
        )?;

        // update remaining Token B needed
        self.escrow.receive = self
            .escrow
            .receive
            .checked_sub(part_amount)
            .ok_or(EscrowError::InvalidAmount)?;

        Ok(())
    }
}

pub fn handler(ctx: Context<PartialTake>, part_amount: u64) -> Result<()> {
    // enforce partial only — full takes must use the take instruction
    require!(
        part_amount < ctx.accounts.escrow.receive,
        EscrowError::InvalidAmount
    );

    ctx.accounts.transfer_part(part_amount)?;
    Ok(())
}
