/***
 * Marcros
 */

/// Pay the node for its run time from the vault. The network fee is taken out of the
/// payout and sent to the rewards program, signed by the vault.
#[macro_export]
macro_rules! pay_node {
    ($accounts: expr, $amount: expr) => {{
        let (net, fee): (u64, u64) = $accounts.market.split_fee($amount);
        if net > 0 {
            transfer_tokens_from_vault!(
                $accounts,
                user,
                seeds!($accounts.market, $accounts.vault),
                net
            )?;
        }
        if fee > 0 {
            transfer_fee!(
                $accounts,
                vault,
                vault,
                seeds!($accounts.market, $accounts.vault),
                fee
            )?;
        }
        Ok::<(), Error>(())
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
