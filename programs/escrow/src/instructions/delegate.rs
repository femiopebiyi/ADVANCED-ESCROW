use anchor_lang::prelude::*;

use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        close_account, transfer_checked, CloseAccount, Mint, TokenAccount, TokenInterface,
        TransferChecked,
    },
};

use crate::error::EscrowError;
use crate::state::Escrow;

#[derive(Accounts)]
#[instruction(seed: u64)]

pub struct Delegate<'info> {
    #[account(mut)]
    pub old_maker: Signer<'info>,

    #[account(
        mut,
        close = old_maker,
        seeds = [b"escrow", old_maker.key().as_ref(), old_escrow.seed.to_le_bytes().as_ref()],
        bump = old_escrow.bump,
        constraint = old_escrow.maker == old_maker.key() @ EscrowError::InvalidMaker, // ← manual check
        has_one = mint_a @ EscrowError::InvalidMintA,
        has_one = mint_b @ EscrowError::InvalidMintB,
    )]
    pub old_escrow: Account<'info, Escrow>,

    #[account(
        mut,
        associated_token::mint = mint_a,
        associated_token::authority = old_escrow,
        associated_token::token_program = token_program
    )]
    pub old_vault: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(mut)]
    pub new_maker: SystemAccount<'info>,

    #[account(
        init,
        payer = old_maker,
        space = Escrow::INIT_SPACE + Escrow::DISCRIMINATOR.len(),
        seeds = [b"escrow", new_maker.key().as_ref(), old_escrow.seed.to_le_bytes().as_ref()],
        bump,
    )]
    pub new_escrow: Account<'info, Escrow>,

    #[account(
        init,
        payer = old_maker,
        associated_token::mint = mint_a,
        associated_token::authority = new_escrow,
        associated_token::token_program = token_program
    )]
    pub new_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(mint::token_program = token_program)]
    pub mint_a: InterfaceAccount<'info, Mint>,

    #[account(mint::token_program = token_program)]
    pub mint_b: InterfaceAccount<'info, Mint>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

impl<'info> Delegate<'info> {
    fn delegate_escrow_ownership(&mut self, new_owner: Pubkey, new_bump: u8) -> Result<()> {
        self.new_escrow.set_inner(Escrow {
            bump: new_bump,
            expiry_date: self.old_escrow.expiry_date,
            maker: new_owner,
            mint_a: self.old_escrow.mint_a,
            mint_b: self.old_escrow.mint_b,
            seed: self.old_escrow.seed,
            receive: self.old_escrow.receive,
        });

        Ok(())
    }

    fn transfer_tokens_to_new_owner(&mut self) -> Result<()> {
        let signer_seeds: [&[&[u8]]; 1] = [&[
            b"escrow",
            self.old_maker.to_account_info().key.as_ref(),
            &self.old_escrow.seed.to_le_bytes()[..],
            &[self.old_escrow.bump],
        ]];

        transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.old_vault.to_account_info(),
                    to: self.new_vault.to_account_info(),
                    mint: self.mint_a.to_account_info(),
                    authority: self.old_escrow.to_account_info(),
                },
                &signer_seeds,
            ),
            self.old_vault.amount,
            self.mint_a.decimals,
        )?;

        close_account(CpiContext::new_with_signer(
            self.token_program.to_account_info(),
            CloseAccount {
                account: self.old_vault.to_account_info(),
                authority: self.old_escrow.to_account_info(),
                destination: self.old_maker.to_account_info(),
            },
            &signer_seeds,
        ))?;

        Ok(())
    }
}

pub fn handler(ctx: Context<Delegate>, new_owner: Pubkey) -> Result<()> {
    let new_bump = ctx.bumps.new_escrow;

    ctx.accounts
        .delegate_escrow_ownership(new_owner, new_bump)?;

    ctx.accounts.transfer_tokens_to_new_owner()
}
