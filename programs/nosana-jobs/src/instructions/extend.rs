use crate::*;
use anchor_spl::{
    associated_token::get_associated_token_address,
    token::{Token, TokenAccount},
};
use std::cmp::min;

#[derive(Accounts)]
pub struct Extend<'info> {
    #[account(
        mut,
        has_one = market @ NosanaJobsError::InvalidMarketAccount,
        constraint = job.project == authority.key() @ NosanaError::Unauthorized,
        constraint = is_free(&job, &market) || job.payer == payer.key() @ NosanaError::Unauthorized,
        constraint = job.state == JobState::Queued as u8 @ NosanaJobsError::JobInWrongState,
        constraint = !job.extension_rejected @ NosanaJobsError::JobExtensionRejected,
    )]
    pub job: Box<Account<'info, JobAccount>>,
    #[account(has_one = vault @ NosanaError::InvalidVault)]
    pub market: Box<Account<'info, MarketAccount>>,
    #[account(
        mut,
        constraint = is_free(&job, &market) ||
            user.key() == get_associated_token_address(payer.key, &id::NOS_TOKEN)
            @ NosanaError::InvalidATA
    )]
    pub user: Account<'info, TokenAccount>,
    #[account(mut)]
    pub vault: Account<'info, TokenAccount>,
    pub authority: Signer<'info>,
    pub payer: Signer<'info>,
    pub token_program: Program<'info, Token>,
    #[account(has_one = job @ NosanaJobsError::InvalidJobAccount)]
    pub run: Account<'info, RunAccount>,
    #[account(
        mut,
        dup,
        constraint = is_free(&job, &market) ||
            node_user.key() == get_associated_token_address(&run.node, &id::NOS_TOKEN)
            @ NosanaError::InvalidATA
    )]
    pub node_user: Account<'info, TokenAccount>,
    #[account(
        mut,
        constraint = is_free(&job, &market) ||
            fee_vault.key() == get_associated_token_address(&id::FEE_WALLET, &id::NOS_TOKEN)
            @ NosanaError::InvalidATA
    )]
    pub fee_vault: Account<'info, TokenAccount>,
}

/// Nothing is paid when both the job and the market it is re-priced at are free.
fn is_free(job: &JobAccount, market: &MarketAccount) -> bool {
    job.price == 0 && market.job_price == 0
}

impl<'info> Extend<'info> {
    pub fn handler(&mut self, timeout: i64) -> Result<()> {
        // a job never has more than one market timeout of unworked time
        let worked = min(
            Clock::get()?.unix_timestamp - self.run.time,
            self.job.timeout,
        );
        let timeout = min(timeout, worked + self.market.job_timeout);
        require_gt!(
            timeout,
            self.job.timeout,
            NosanaJobsError::JobTimeoutNotGreater
        );

        let free = is_free(&self.job, &self.market);
        let settlement = self.job.get_settlement(worked);
        self.job.extend(timeout, worked, self.market.job_price);
        let escrow = self.job.get_escrow();

        if free {
            return Ok(());
        }

        // pay the node for the time worked, the rest of the old escrow counts towards the new one
        transfer_tokens_from_vault!(
            self,
            node_user,
            seeds!(self.market, self.vault),
            settlement.payout
        )?;
        transfer_tokens_from_vault!(
            self,
            fee_vault,
            seeds!(self.market, self.vault),
            settlement.fee
        )?;
        if escrow >= settlement.refund {
            transfer_tokens_to_vault_with_signer!(self, payer, escrow - settlement.refund)
        } else {
            transfer_tokens_from_vault!(
                self,
                user,
                seeds!(self.market, self.vault),
                settlement.refund - escrow
            )
        }
    }
}
