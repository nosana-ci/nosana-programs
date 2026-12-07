use crate::*;
use anchor_spl::{
    associated_token::get_associated_token_address,
    token::{Token, TokenAccount},
};

#[derive(Accounts)]
pub struct Extend<'info> {
    #[account(
        mut,
        has_one = market @ NosanaJobsError::InvalidMarketAccount,
        constraint = job.project == authority.key() @ NosanaError::Unauthorized,
        constraint = job.price == 0 || job.payer == payer.key() @ NosanaError::Unauthorized,
        constraint = job.state == JobState::Queued as u8 @ NosanaJobsError::JobInWrongState,
    )]
    pub job: Box<Account<'info, JobAccount>>,
    #[account(has_one = vault @ NosanaError::InvalidVault)]
    pub market: Account<'info, MarketAccount>,
    #[account(
        mut,
        constraint = job.price == 0 ||
            user.key() == get_associated_token_address(payer.key, &id::NOS_TOKEN)
            @ NosanaError::InvalidATA
    )]
    pub user: Account<'info, TokenAccount>,
    #[account(mut)]
    pub vault: Account<'info, TokenAccount>,
    pub authority: Signer<'info>,
    pub payer: Signer<'info>,
    pub token_program: Program<'info, Token>,
}

impl<'info> Extend<'info> {
    pub fn handler(&mut self, timeout: i64) -> Result<()> {
        require_gt!(
            timeout,
            self.job.timeout,
            NosanaJobsError::JobTimeoutNotGreater
        );

        // escrow the difference between the timeouts, so the fee rounds as for one longer job
        let topup = self.job.get_escrow(timeout) - self.job.get_escrow(self.job.timeout);
        self.job.update_timeout(timeout);

        if self.job.price == 0 {
            return Ok(());
        }

        // deposit the extra job payment and the network fee on top
        transfer_tokens_to_vault_with_signer!(self, payer, topup)
    }
}
