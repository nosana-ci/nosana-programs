mod errors;
mod instructions;
mod macros;
mod security;
mod state;
mod types;

use anchor_lang::prelude::*;
use errors::*;
use instructions::*;
use nosana_common::*;
use state::*;
use types::*;

declare_id!(id::JOBS_PROGRAM);

/// Owner of the NOS token account the network fee is paid into. It is published in the IDL, so
/// clients derive the fee vault from the program rather than keep their own copy of the address.
#[constant]
pub const FEE_WALLET: Pubkey = id::FEE_WALLET;

#[program]
pub mod nosana_jobs {
    use super::*;

    /***
     Admin Instructions
    */

    /// Initialize a [MarketAccount](#market-account) and [VaultAccount](#vault-account).
    pub fn open(
        ctx: Context<Open>,
        job_expiration: i64,
        job_price: u64,
        job_timeout: i64,
        job_type: u8,
        node_xnos_minimum: u128,
    ) -> Result<()> {
        ctx.accounts.handler(
            job_expiration,
            job_price,
            job_timeout,
            job_type,
            node_xnos_minimum,
            ctx.bumps.vault,
        )
    }

    /// Update a [MarketAccount](#market-account)'s configurations.
    pub fn update(
        ctx: Context<Update>,
        job_expiration: i64,
        job_price: u64,
        job_type: u8,
        node_stake_minimum: u128,
        job_timeout: i64,
    ) -> Result<()> {
        ctx.accounts.handler(
            job_expiration,
            job_price,
            job_type,
            node_stake_minimum,
            job_timeout,
        )
    }

    /// Close a [MarketAccount](#market-account), the associated [VaultAccount](#vault-account)
    /// and the [MarketSettingsAccount](#market-settings-account) when the market has one.
    pub fn close(ctx: Context<Close>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Close a [MarketAccount](#market-account), the associated [VaultAccount](#vault-account)
    /// and the [MarketSettingsAccount](#market-settings-account) when the market has one.
    pub fn close_admin(ctx: Context<CloseAdmin>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Create or update the [MarketSettingsAccount](#market-settings-account) of a market.
    pub fn set_settings(ctx: Context<SetSettings>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Close the [MarketSettingsAccount](#market-settings-account) of a market.
    pub fn close_settings(ctx: Context<CloseSettings>) -> Result<()> {
        ctx.accounts.handler()
    }

    /***
     Project Instructions
    */

    /// Create a [JobAccount](#job-account) and optional [RunAccount](#run-account) with node assigned.
    pub fn assign(ctx: Context<Assign>, ipfs_job: [u8; 32], timeout: i64) -> Result<()> {
        ctx.accounts.handler(ipfs_job, timeout)
    }

    /// Create a [JobAccount](#job-account) and optional [RunAccount](#run-account).
    pub fn list(ctx: Context<List>, ipfs_job: [u8; 32], timeout: i64) -> Result<()> {
        ctx.accounts.handler(ipfs_job, timeout)
    }

    /// Remove a [JobAccount](#job-account) from the market job queue.
    pub fn delist(ctx: Context<Delist>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Recover funds from a [JobAccount](#job-account) that has been [quit](#quit).
    pub fn recover(ctx: Context<Recover>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Extend a running job: pay the node for the time worked and start a new period.
    pub fn extend(ctx: Context<Extend>, timeout: i64) -> Result<()> {
        ctx.accounts.handler(timeout)
    }

    /// Reject further extensions of a running job, as the node.
    pub fn reject_extension(ctx: Context<RejectExtension>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// End a running [JobAccount](#job-account) and close [RunAccount](#run-account).
    pub fn end(ctx: Context<End>) -> Result<()> {
        ctx.accounts.handler()
    }

    /***
     Node Instructions
    */

    /// Enters the [MarketAccount](#market-account) queue, or create a [RunAccount](#run-account).
    pub fn work(ctx: Context<Work>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Exit the node queue from [MarketAccount](#market-account).
    pub fn stop(ctx: Context<Stop>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Complete a job that has been [stopped](#stop).
    pub fn complete(ctx: Context<Complete>, ipfs_result: [u8; 32]) -> Result<()> {
        ctx.accounts.handler(ipfs_result)
    }

    /// Post the result for a [JobAccount](#job-account) to finish it and get paid.
    pub fn finish(ctx: Context<Finish>, ipfs_result: [u8; 32]) -> Result<()> {
        ctx.accounts.handler(ipfs_result)
    }

    /// Quit a [JobAccount](#job-account) that you have started.
    pub fn quit(ctx: Context<Quit>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Quit a [JobAccount](#job-account) that you have started.
    pub fn quit_admin(ctx: Context<QuitAdmin>) -> Result<()> {
        ctx.accounts.handler()
    }

    /***
     Other Instructions
    */

    /// Close an [JobAccount](#job-account).
    pub fn clean(ctx: Context<Clean>) -> Result<()> {
        ctx.accounts.handler()
    }

    /// Close an [JobAccount](#job-account) as an admin.
    pub fn clean_admin(ctx: Context<CleanAdmin>) -> Result<()> {
        ctx.accounts.handler()
    }
}
