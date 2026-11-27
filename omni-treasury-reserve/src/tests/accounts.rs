use super::*;
use anchor_lang::{
    solana_program::{program_option::COption, program_pack::Pack},
    AccountSerialize,
};
use anchor_spl::token::{spl_token, Token};
use std::collections::BTreeSet;

/// Leaked test-only buffers give generated Anchor validators their required shared lifetime.
fn info(
    key: Pubkey,
    owner: Pubkey,
    data: Vec<u8>,
    signer: bool,
    writable: bool,
    executable: bool,
) -> AccountInfo<'static> {
    AccountInfo::new(
        Box::leak(Box::new(key)),
        signer,
        writable,
        Box::leak(Box::new(1)),
        Box::leak(data.into_boxed_slice()),
        Box::leak(Box::new(owner)),
        executable,
        0,
    )
}
fn serialized<T: AccountSerialize>(value: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    value.try_serialize(&mut bytes).unwrap();
    bytes
}
fn mint_info(mint: Pubkey) -> AccountInfo<'static> {
    let mut data = vec![0; spl_token::state::Mint::LEN];
    spl_token::state::Mint::pack(
        spl_token::state::Mint {
            mint_authority: COption::None,
            supply: 1000,
            decimals: 6,
            is_initialized: true,
            freeze_authority: COption::None,
        },
        &mut data,
    )
    .unwrap();
    info(mint, spl_token::ID, data, false, false, false)
}
fn token_info(
    key: Pubkey,
    mint: Pubkey,
    authority: Pubkey,
    writable: bool,
) -> AccountInfo<'static> {
    let mut data = vec![0; spl_token::state::Account::LEN];
    spl_token::state::Account::pack(
        spl_token::state::Account {
            mint,
            owner: authority,
            amount: 100,
            delegate: COption::None,
            state: spl_token::state::AccountState::Initialized,
            is_native: COption::None,
            delegated_amount: 0,
            close_authority: COption::None,
        },
        &mut data,
    )
    .unwrap();
    info(key, spl_token::ID, data, false, writable, false)
}

pub struct Fixture {
    pub config: ReserveConfig,
    pub proposal: CampaignProposal,
    pub reserve_key: Pubkey,
    pub proposal_key: Pubkey,
}
impl Fixture {
    pub fn new() -> Self {
        let mint = key(9);
        let (reserve_key, reserve_bump) =
            Pubkey::find_program_address(&[b"reserve", key(1).as_ref(), mint.as_ref()], &crate::ID);
        let vault = anchor_spl::associated_token::get_associated_token_address(&reserve_key, &mint);
        let mut config = ReserveConfig::create(
            key(1),
            mint,
            vault,
            &[key(1), key(2)],
            2,
            10,
            1000,
            reserve_bump,
        )
        .unwrap();
        let (proposal_key, proposal_bump) = Pubkey::find_program_address(
            &[b"campaign", reserve_key.as_ref(), &0u64.to_le_bytes()],
            &crate::ID,
        );
        let proposal = CampaignProposal::create(
            &mut config,
            reserve_key,
            key(1),
            key(21),
            key(22),
            terms(0, 50),
            100,
            proposal_bump,
        )
        .unwrap();
        Self {
            config,
            proposal,
            reserve_key,
            proposal_key,
        }
    }
    pub fn approve_accounts(&self) -> Vec<AccountInfo<'static>> {
        vec![
            info(key(1), System::id(), vec![], true, false, false),
            info(
                self.reserve_key,
                crate::ID,
                serialized(&self.config),
                false,
                true,
                false,
            ),
            info(
                self.proposal_key,
                crate::ID,
                serialized(&self.proposal),
                false,
                true,
                false,
            ),
            mint_info(self.config.mint),
            token_info(self.config.vault, self.config.mint, self.reserve_key, false),
        ]
    }
    pub fn execute_accounts(&self) -> Vec<AccountInfo<'static>> {
        vec![
            info(
                self.reserve_key,
                crate::ID,
                serialized(&self.config),
                false,
                true,
                false,
            ),
            info(
                self.proposal_key,
                crate::ID,
                serialized(&self.proposal),
                false,
                true,
                false,
            ),
            mint_info(self.config.mint),
            token_info(self.config.vault, self.config.mint, self.reserve_key, true),
            info(
                self.proposal.recipient_owner,
                System::id(),
                vec![],
                false,
                false,
                false,
            ),
            token_info(
                self.proposal.recipient,
                self.config.mint,
                self.proposal.recipient_owner,
                true,
            ),
            info(Token::id(), System::id(), vec![], false, false, true),
        ]
    }
    pub fn reserve_with_owner(&self, owner: Pubkey) -> AccountInfo<'static> {
        info(
            self.reserve_key,
            owner,
            serialized(&self.config),
            false,
            true,
            false,
        )
    }
    pub fn replace_token(
        &self,
        account: Pubkey,
        mint: Pubkey,
        owner: Pubkey,
    ) -> AccountInfo<'static> {
        token_info(account, mint, owner, true)
    }
}

pub fn validate_approve(accounts: Vec<AccountInfo<'static>>) -> Result<()> {
    let mut remaining: &'static [_] = Box::leak(accounts.into_boxed_slice());
    Approve::try_accounts(
        &crate::ID,
        &mut remaining,
        &[],
        &mut crate::contexts::ApproveBumps::default(),
        &mut BTreeSet::new(),
    )
    .map(|_| ())
}
pub fn validate_execute(accounts: Vec<AccountInfo<'static>>) -> Result<()> {
    let mut remaining: &'static [_] = Box::leak(accounts.into_boxed_slice());
    Execute::try_accounts(
        &crate::ID,
        &mut remaining,
        &[],
        &mut crate::contexts::ExecuteBumps::default(),
        &mut BTreeSet::new(),
    )
    .map(|_| ())
}
