use super::*;
use anchor_lang::AccountSerialize;
use std::collections::BTreeSet;

/// Test-only static buffers feed real generated Anchor constraints without a token-CPI simulation.
pub fn info(
    key: Pubkey,
    owner: Pubkey,
    data: Vec<u8>,
    signer: bool,
    writable: bool,
) -> AccountInfo<'static> {
    AccountInfo::new(
        Box::leak(Box::new(key)),
        signer,
        writable,
        Box::leak(Box::new(1)),
        Box::leak(data.into_boxed_slice()),
        Box::leak(Box::new(owner)),
        false,
        0,
    )
}
pub fn serialized<T: AccountSerialize>(value: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    value.try_serialize(&mut bytes).unwrap();
    bytes
}
pub struct Fixture {
    pub config: StakingConfig,
    pub epoch: RewardEpoch,
    pub position: StakePosition,
    pub receipt: PositionEpoch,
    pub config_key: Pubkey,
    pub epoch_key: Pubkey,
    pub position_key: Pubkey,
    pub receipt_key: Pubkey,
    pub vault_key: Pubkey,
}
impl Fixture {
    pub fn new() -> Self {
        let genesis = key(1);
        let owner = key(30);
        let (config_key, cb) =
            Pubkey::find_program_address(&[b"staking", genesis.as_ref()], &crate::ID);
        let (vault_key, vb) =
            Pubkey::find_program_address(&[b"staking-rewards", genesis.as_ref()], &crate::ID);
        let mut config = config();
        config.bump = cb;
        config.reward_bump = vb;
        let (epoch_key, eb) = Pubkey::find_program_address(
            &[b"epoch", config_key.as_ref(), &0u64.to_le_bytes()],
            &crate::ID,
        );
        let mut epoch = epoch(&config, 0);
        epoch.config = config_key;
        epoch.bump = eb;
        let (position_key, pb) = Pubkey::find_program_address(
            &[b"position", config_key.as_ref(), owner.as_ref()],
            &crate::ID,
        );
        let mut position = position(&config, 30, ORIGIN);
        position.config = config_key;
        position.bump = pb;
        let (receipt_key, rb) = Pubkey::find_program_address(
            &[b"weight", position_key.as_ref(), &0u64.to_le_bytes()],
            &crate::ID,
        );
        let mut receipt = receipt(&position);
        receipt.position = position_key;
        receipt.bump = rb;
        Self {
            config,
            epoch,
            position,
            receipt,
            config_key,
            epoch_key,
            position_key,
            receipt_key,
            vault_key,
        }
    }
    pub fn record_accounts(&self) -> Vec<AccountInfo<'static>> {
        let vault = RewardVault {
            config: self.config_key,
            bump: self.config.reward_bump,
        };
        vec![
            info(self.config.collector, System::id(), vec![], true, false),
            info(
                self.config_key,
                crate::ID,
                serialized(&self.config),
                false,
                true,
            ),
            info(
                self.epoch_key,
                crate::ID,
                serialized(&self.epoch),
                false,
                true,
            ),
            info(self.vault_key, crate::ID, serialized(&vault), false, true),
        ]
    }
    pub fn claim_accounts(&self) -> Vec<AccountInfo<'static>> {
        let vault = RewardVault {
            config: self.config_key,
            bump: self.config.reward_bump,
        };
        vec![
            info(self.position.owner, System::id(), vec![], true, true),
            info(
                self.config_key,
                crate::ID,
                serialized(&self.config),
                false,
                true,
            ),
            info(
                self.position_key,
                crate::ID,
                serialized(&self.position),
                false,
                false,
            ),
            info(
                self.epoch_key,
                crate::ID,
                serialized(&self.epoch),
                false,
                true,
            ),
            info(
                self.receipt_key,
                crate::ID,
                serialized(&self.receipt),
                false,
                true,
            ),
            info(self.vault_key, crate::ID, serialized(&vault), false, true),
        ]
    }
}
pub fn validate_record(accounts: Vec<AccountInfo<'static>>) -> Result<()> {
    let mut remaining: &'static [_] = Box::leak(accounts.into_boxed_slice());
    RecordRewards::try_accounts(
        &crate::ID,
        &mut remaining,
        &[],
        &mut crate::reward_contexts::RecordRewardsBumps::default(),
        &mut BTreeSet::new(),
    )
    .map(|_| ())
}
pub fn validate_claim(accounts: Vec<AccountInfo<'static>>) -> Result<()> {
    let mut remaining: &'static [_] = Box::leak(accounts.into_boxed_slice());
    ClaimRewards::try_accounts(
        &crate::ID,
        &mut remaining,
        &[],
        &mut crate::reward_contexts::ClaimRewardsBumps::default(),
        &mut BTreeSet::new(),
    )
    .map(|_| ())
}
