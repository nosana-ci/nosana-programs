/***
 * Marcros
 */

/// Settle a job from the vault: pay the node for its run time, send the network fee over that
/// time to the fee vault and refund the rest of the escrow to the payer.
#[macro_export]
macro_rules! settle_job {
    ($accounts: expr) => {{
        let settlement = $accounts
            .job
            .get_settlement($accounts.job.time_end - $accounts.job.time_start);
        transfer_tokens_from_vault!(
            $accounts,
            user,
            seeds!($accounts.market, $accounts.vault),
            settlement.payout
        )?;
        transfer_tokens_from_vault!(
            $accounts,
            fee_vault,
            seeds!($accounts.market, $accounts.vault),
            settlement.fee
        )?;
        transfer_tokens_from_vault!(
            $accounts,
            deposit,
            seeds!($accounts.market, $accounts.vault),
            settlement.refund
        )
    }};
}

#[macro_export]
macro_rules! seeds {
    ($market: expr, $vault: expr) => {
        &[&[
            $market.key().as_ref(),
            $vault.mint.as_ref(),
            &[$market.vault_bump],
        ][..]][..]
    };
}
