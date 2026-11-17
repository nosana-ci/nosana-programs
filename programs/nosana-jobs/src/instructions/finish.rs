use crate::*;
use anchor_spl::{
    associated_token::get_associated_token_address,
    token::{Token, TokenAccount},
};

#[derive(Accounts)]
pub struct Finish<'info> {
    #[account(
        mut,
        has_one = market @ NosanaJobsError::InvalidMarketAccount,
        constraint = job.payer == payer_job.key() @ NosanaError::InvalidPayer,
        constraint = job.state == JobState::Queued as u8 @ NosanaJobsError::JobInWrongState,
    )]
    pub job: Box<Account<'info, JobAccount>>,
    #[account(
        mut,
        close = payer_run,
        constraint = run.payer == payer_run.key() @ NosanaError::InvalidPayer,
        has_one = job @ NosanaJobsError::InvalidJobAccount,
        constraint = run.node == authority.key() @ NosanaError::Unauthorized,
    )]
    pub run: Box<Account<'info, RunAccount>>,
    #[account(has_one = vault @ NosanaError::InvalidVault)]
    pub market: Account<'info, MarketAccount>,
    #[account(mut)]
    pub vault: Account<'info, TokenAccount>,
    #[account(
        mut,
        dup,
        constraint = job.price == 0 ||
            deposit.key() == get_associated_token_address(payer_job.key, &id::NOS_TOKEN)
            @ NosanaError::InvalidATA
    )]
    pub deposit: Account<'info, TokenAccount>,
    #[account(
        mut,
        constraint = job.price == 0 || user.mint == id::NOS_TOKEN @ NosanaError::InvalidATA
    )]
    pub user: Account<'info, TokenAccount>,
    /// CHECK: this account is verified as the original payer for the run account
    #[account(mut)]
    pub payer_run: UncheckedAccount<'info>,
    /// CHECK: this account is verified as the original payer for the job account
    #[account(mut)]
    pub payer_job: UncheckedAccount<'info>,
    pub authority: Signer<'info>,
    pub token_program: Program<'info, Token>,
    #[account(
        mut,
        constraint = job.price == 0 ||
            fee_vault.key() == get_associated_token_address(&id::FEE_WALLET, &id::NOS_TOKEN)
            @ NosanaError::InvalidATA
    )]
    pub fee_vault: Account<'info, TokenAccount>,
}

impl<'info> Finish<'info> {
    pub fn handler(&mut self, ipfs_result: [u8; 32]) -> Result<()> {
        require!(
            ipfs_result != JobAccount::NULL_RESULT,
            NosanaJobsError::JobResultNull
        );

        self.job.finish(
            ipfs_result,
            self.authority.key(),
            Clock::get()?.unix_timestamp,
            self.run.time,
        );

        if self.job.price == 0 {
            return Ok(());
        }

        settle_job!(self)
    }
}
