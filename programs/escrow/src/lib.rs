use anchor_lang::prelude::*;

mod error;
mod instructions;
mod state;

use instructions::*;

declare_id!("BSopgtZQ94BWpmjbeez4C2GuCBunGdATrYTzr3iiGJje");

#[program]
pub mod escrow {
    use super::*;

    #[instruction(discriminator = 0)]
    pub fn make(
        ctx: Context<Make>,
        seed: u64,
        receive: u64,
        amount: u64,
        expiry_date: i64,
    ) -> Result<()> {
        instructions::make::handler(ctx, seed, receive, amount, expiry_date)
    }

    #[instruction(discriminator = 1)]
    pub fn take(ctx: Context<Take>) -> Result<()> {
        instructions::take::handler(ctx)
    }

    #[instruction(discriminator = 2)]
    pub fn refund(ctx: Context<Refund>) -> Result<()> {
        instructions::refund::handler(ctx)
    }
    #[instruction(discriminator = 3)]
    pub fn update(ctx: Context<Update>, new_amount: u64) -> Result<()> {
        instructions::update::handler(ctx, new_amount)
    }

    // taker pays some Token B, receives proportional Token A
    #[instruction(discriminator = 4)]
    pub fn partial_take(ctx: Context<PartialTake>, amount: u64) -> Result<()> {
        instructions::partial_take::handler(ctx, amount)
    }

    #[instruction(discriminator = 5)]
    pub fn expire(ctx: Context<Expire>) -> Result<()> {
        instructions::expire::handler(ctx)
    }
    #[instruction(discriminator = 6)]
    pub fn delegate(ctx: Context<Delegate>, new_owner: Pubkey) -> Result<()> {
        instructions::delegate::handler(ctx, new_owner)
    }
    pub fn fee_take(ctx: Context<FeeTake>) -> Result<()> {
        instructions::fee_take::handler(ctx)
    }
}
