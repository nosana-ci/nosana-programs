use crate::*;

#[derive(Accounts)]
pub struct RejectExtension<'info> {
    #[account(mut)]
    pub job: Account<'info, JobAccount>,
    #[account(
        has_one = job @ NosanaJobsError::InvalidJobAccount,
        constraint = run.node == authority.key() @ NosanaError::Unauthorized,
    )]
    pub run: Account<'info, RunAccount>,
    pub authority: Signer<'info>,
}

impl<'info> RejectExtension<'info> {
    pub fn handler(&mut self) -> Result<()> {
        self.job.extension_rejected = true;
        Ok(())
    }
}
