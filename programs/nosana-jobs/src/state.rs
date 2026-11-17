use crate::{JobState, JobType, NosanaJobsError, QueueType};
use anchor_lang::prelude::*;
use mpl_token_metadata::accounts::Metadata;
use nosana_common::{id, pda, utils::create_account, writer::BpfWriter};
use std::{cmp::min, mem::size_of};

/***
 * Accounts
 */

/// The `MarketAccount` struct holds all the information about jobs and the nodes queue.
#[account]
pub struct MarketAccount {
    pub authority: Pubkey,
    pub job_expiration: i64,
    pub job_price: u64,
    pub job_timeout: i64,
    pub job_type: u8,
    pub vault: Pubkey,
    pub vault_bump: u8,
    pub node_access_key: Pubkey,
    pub node_xnos_minimum: u128,
    pub queue_type: u8,
    pub queue: Vec<Pubkey>,
}

impl MarketAccount {
    pub const SIZE: usize = 8 + size_of::<MarketAccount>() + size_of::<[Pubkey; 314]>();
    /// Flag in `job_type` marking a market as restricted to projects holding its access key.
    /// It is set and cleared together with the `MarketSettingsAccount`, the low bits keep the `JobType`.
    pub const RESTRICTED: u8 = 0x80;
    /// Divisor applied to a job's price over a duration to compute the network fee charged on top.
    /// A value of `0` disables the fee entirely.
    pub const JOB_FEE_FRACTION: u8 = 10;

    #[allow(clippy::too_many_arguments)]
    pub fn init(
        &mut self,
        authority: Pubkey,
        job_expiration: i64,
        job_price: u64,
        job_timeout: i64,
        job_type: u8,
        node_access_key: Pubkey,
        node_xnos_minimum: u128,
        vault: Pubkey,
        vault_bump: u8,
    ) -> Result<()> {
        self.authority = authority;
        self.job_expiration = job_expiration;
        self.job_price = job_price;
        self.job_timeout = job_timeout;
        self.job_type = job_type;
        self.node_access_key = node_access_key;
        self.node_xnos_minimum = node_xnos_minimum;
        self.vault = vault;
        self.vault_bump = vault_bump;
        self.queue = Vec::new();
        self.queue_type = QueueType::Empty as u8;
        Ok(())
    }

    pub fn update(
        &mut self,
        job_expiration: i64,
        job_price: u64,
        job_type: u8,
        node_access_key: Pubkey,
        node_stake_minimum: u128,
        job_timeout: i64,
    ) -> Result<()> {
        self.job_expiration = job_expiration;
        self.job_price = job_price;
        self.job_type = (self.job_type & MarketAccount::RESTRICTED) | JobType::from(job_type) as u8;
        self.node_access_key = node_access_key;
        self.node_xnos_minimum = node_stake_minimum;
        self.job_timeout = job_timeout;
        Ok(())
    }

    pub fn is_restricted(&self) -> bool {
        self.job_type & MarketAccount::RESTRICTED != 0
    }

    pub fn restrict(&mut self, restricted: bool) {
        if restricted {
            self.job_type |= MarketAccount::RESTRICTED;
        } else {
            self.job_type &= !MarketAccount::RESTRICTED;
        }
    }

    pub fn add_to_queue(&mut self, order: Pubkey, is_job: bool) -> Result<()> {
        if matches!(JobType::from(self.job_type), JobType::Unknown) {
            return Ok(());
        }
        if self.queue_type == QueueType::Empty as u8 {
            self.set_queue_type(if is_job {
                QueueType::Job
            } else {
                QueueType::Node
            })
        }
        self.queue.push(order);
        Ok(())
    }

    pub fn remove_from_queue(&mut self, pubkey: &Pubkey) -> Result<()> {
        match self.find_in_queue(pubkey) {
            Some(index) => {
                self.queue.remove(index);
                // we check if there are none left
                if self.queue.is_empty() {
                    self.set_queue_type(QueueType::Empty);
                }
                Ok(())
            }
            None => Err(NosanaJobsError::NotInMarketQueue.into()),
        }
    }

    pub fn pop_from_queue(&mut self) -> Pubkey {
        // we check if there is one left
        if self.queue.len() == 1 {
            self.set_queue_type(QueueType::Empty);
        }
        self.queue.remove(0)
    }

    pub fn get_deposit(&self, timeout: i64) -> u64 {
        self.job_price * u64::try_from(timeout).unwrap()
    }

    pub fn find_in_queue(&mut self, pubkey: &Pubkey) -> Option<usize> {
        MarketAccount::find_in_queue_static(&self.queue, pubkey)
    }

    pub fn set_queue_type(&mut self, queue_type: QueueType) {
        self.queue_type = queue_type as u8;
    }

    /***
      This constraint verifies that:
       - if a node's access key is non-default (SystemProgram)
            - the collection should have the verified = true trait
            - the collection address should match the node access key
       - else it's always OK to enter
    */
    pub fn metadata_constraint(
        metadata_info: &AccountInfo,
        mint: &Pubkey,
        node_access_key: Pubkey,
    ) -> bool {
        if node_access_key == id::SYSTEM_PROGRAM {
            return true;
        }

        if metadata_info.key() == pda::metaplex_metadata(mint) {
            match Metadata::safe_deserialize(&metadata_info.data.borrow()) {
                Ok(metadata) => {
                    if let Some(collection) = metadata.collection {
                        collection.verified && collection.key.as_ref() == node_access_key.as_ref()
                    } else {
                        false
                    }
                }
                Err(_) => false,
            }
        } else {
            false
        }
    }

    pub fn find_in_queue_static(queue: &[Pubkey], pubkey: &Pubkey) -> Option<usize> {
        queue.iter().position(|order: &Pubkey| order == pubkey)
    }

    /***
     This constraint verifies that nodes can only enter the queue once
    */
    pub fn node_constraint(node: &Pubkey, queue: &[Pubkey], queue_type: u8) -> bool {
        if queue_type != QueueType::Job as u8 {
            MarketAccount::find_in_queue_static(queue, node).is_none()
        } else {
            true
        }
    }
}

/// The `MarketSettingsAccount` struct holds optional settings of a `MarketAccount`.
/// It lives at a PDA derived from the market, a market without one is open to all projects.
#[account]
pub struct MarketSettingsAccount {
    pub project_access_key: Pubkey,
}

impl MarketSettingsAccount {
    pub const SIZE: usize = 8 + size_of::<MarketSettingsAccount>();

    pub fn set(&mut self, project_access_key: Pubkey) -> Result<()> {
        self.project_access_key = project_access_key;
        Ok(())
    }

    /***
      Reads the project access key from the settings PDA of a market:
       - if the PDA is not initialized, the market is open to all projects
       - else the stored project access key applies
    */
    pub fn project_access_key(settings: &AccountInfo) -> Pubkey {
        if *settings.owner != id::JOBS_PROGRAM {
            return id::SYSTEM_PROGRAM;
        }
        let data = settings.data.borrow();
        MarketSettingsAccount::try_deserialize(&mut &data[..])
            .expect("market settings owned by the program must deserialize")
            .project_access_key
    }

    pub fn is_open(settings: &AccountInfo) -> bool {
        MarketSettingsAccount::project_access_key(settings) == id::SYSTEM_PROGRAM
    }

    /// Close the settings PDA when it is initialized, the rent goes to the destination
    pub fn close<'info>(
        settings: &AccountInfo<'info>,
        destination: &AccountInfo<'info>,
    ) -> Result<()> {
        if *settings.owner != id::JOBS_PROGRAM {
            return Ok(());
        }
        let rent = settings.lamports();
        **destination.try_borrow_mut_lamports()? =
            destination.lamports().checked_add(rent).unwrap();
        **settings.try_borrow_mut_lamports()? = 0;
        settings.assign(&id::SYSTEM_PROGRAM);
        settings.resize(0).map_err(Into::into)
    }
}

/// The `JobAccount` struct holds all the information about any individual jobs.
#[account]
pub struct JobAccount {
    pub ipfs_job: [u8; 32],
    pub ipfs_result: [u8; 32],
    pub market: Pubkey,
    pub node: Pubkey,
    pub payer: Pubkey,
    pub price: u64,
    pub project: Pubkey,
    pub state: u8,
    pub time_end: i64,
    pub time_start: i64,
    pub timeout: i64,
    /// The fields below take padding bytes of the account, jobs created before them read zero.
    pub fee_fraction: u8,
    pub extension_rejected: bool,
    pub time_paid: u32,
}

const _: () = assert!(JobAccount::SIZE == 240);

impl JobAccount {
    pub const SIZE: usize = 8 + size_of::<JobAccount>();
    pub const NULL_RESULT: [u8; 32] = [0; 32];

    pub fn create(
        &mut self,
        ipfs_job: [u8; 32],
        market: Pubkey,
        payer: Pubkey,
        price: u64,
        project: Pubkey,
        timeout: i64,
    ) {
        self.ipfs_job = ipfs_job;
        self.market = market;
        self.payer = payer;
        self.price = price;
        self.project = project;
        self.state = JobState::Queued as u8;
        self.timeout = timeout;
        self.fee_fraction = MarketAccount::JOB_FEE_FRACTION;
    }

    pub fn quit(&mut self) -> Result<()> {
        self.state = JobState::Stopped as u8;
        Ok(())
    }

    pub fn end(&mut self, time_start: i64, time_end: i64, node: Pubkey) {
        self.state = JobState::Done as u8;
        self.time_start = time_start;
        self.time_end = time_end;
        self.node = node;
    }

    pub fn complete(&mut self, ipfs_result: [u8; 32]) -> Result<()> {
        self.ipfs_result = ipfs_result;
        Ok(())
    }

    pub fn finish(&mut self, ipfs_result: [u8; 32], node: Pubkey, time_end: i64, time_start: i64) {
        self.ipfs_result = ipfs_result;
        self.node = node;
        self.state = JobState::Done as u8;
        self.time_end = time_end;
        self.time_start = time_start;
    }

    pub fn get_deposit(&self, timeout: i64) -> u64 {
        self.price * u64::try_from(timeout).unwrap()
    }

    /// Network fee over a duration, charged to the payer on top of the job price.
    pub fn get_fee(&self, timeout: i64) -> u64 {
        self.get_deposit(timeout)
            .checked_div(u64::from(self.fee_fraction))
            .unwrap_or(0)
    }

    /// What the vault holds for the unpaid time of the job: the job price plus the network fee.
    pub fn get_escrow(&self) -> u64 {
        let unpaid = self.timeout - i64::from(self.time_paid);
        self.get_deposit(unpaid) + self.get_fee(unpaid)
    }

    /// Split the escrow after `worked` seconds: the node is paid the full price for its unpaid
    /// time, the network fee is charged over that same time and the rest goes back to the payer.
    pub fn get_settlement(&self, worked: i64) -> Settlement {
        let unpaid = min(worked, self.timeout) - i64::from(self.time_paid);
        let (payout, fee) = (self.get_deposit(unpaid), self.get_fee(unpaid));
        let refund = self.get_escrow() - payout - fee;
        Settlement {
            payout,
            fee,
            refund,
        }
    }

    /// Start a new period at the market price, the `worked` seconds before it are paid.
    pub fn extend(&mut self, timeout: i64, worked: i64, price: u64) {
        self.timeout = timeout;
        self.time_paid = u32::try_from(worked).unwrap();
        self.price = price;
        self.fee_fraction = MarketAccount::JOB_FEE_FRACTION;
    }
}

/// How the escrow of a job is paid out when it is settled.
pub struct Settlement {
    pub payout: u64,
    pub fee: u64,
    pub refund: u64,
}

/// The `RunAccount` struct holds temporary information that matches nodes to jobs.
#[account]
pub struct RunAccount {
    pub job: Pubkey,
    pub node: Pubkey,
    pub payer: Pubkey,
    pub state: u8,
    pub time: i64,
}

impl RunAccount {
    pub const SIZE: usize = 8 + size_of::<RunAccount>();

    pub fn create(&mut self, job: Pubkey, node: Pubkey, payer: Pubkey, time: i64) -> Result<()> {
        self.job = job;
        self.node = node;
        self.payer = payer;
        self.time = time;
        Ok(())
    }

    pub fn initialize<'info>(
        payer: AccountInfo<'info>,
        run_account: AccountInfo<'info>,
        system_program: Pubkey,
        job: Pubkey,
        node: Pubkey,
    ) -> Result<()> {
        create_account(
            system_program,
            payer.clone(),
            run_account.clone(),
            RunAccount::SIZE,
            &id::JOBS_PROGRAM,
        )?;

        // a freshly created account has an all-zero discriminator, so skip the check
        let mut run: RunAccount = {
            let data = run_account.try_borrow_data()?;
            let byte_data: &[u8] = &data;
            let mut byte_slice = byte_data;
            RunAccount::try_deserialize_unchecked(&mut byte_slice)?
        };

        run.create(job, node, payer.key(), Clock::get()?.unix_timestamp)?;

        // serialize back
        {
            let mut dst = run_account.try_borrow_mut_data()?;
            let mut writer: BpfWriter<&mut [u8]> = BpfWriter::new(&mut dst);
            RunAccount::try_serialize(&run, &mut writer)?;
        }

        Ok(())
    }
}
