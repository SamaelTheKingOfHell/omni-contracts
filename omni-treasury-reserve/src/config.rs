use crate::errors::ReserveError;
use anchor_lang::prelude::*;

pub const MAX_SIGNERS: usize = 8;

/// Fixed authorization policy; this program exposes no signer/threshold update instruction.
#[account]
#[derive(InitSpace, Debug)]
pub struct ReserveConfig {
    pub namespace: Pubkey,
    pub mint: Pubkey,
    pub vault: Pubkey,
    pub signers: [Pubkey; MAX_SIGNERS],
    pub signer_count: u8,
    pub threshold: u8,
    pub minimum_delay_seconds: u64,
    pub maximum_lifetime_seconds: u64,
    pub next_nonce: u64,
    pub reserved: u64,
    pub bump: u8,
}

impl ReserveConfig {
    /// Bootstrap an isolated custody namespace before any treasury tokens are deposited.
    pub fn create(
        namespace: Pubkey,
        mint: Pubkey,
        vault: Pubkey,
        signers: &[Pubkey],
        threshold: u8,
        minimum_delay_seconds: u64,
        maximum_lifetime_seconds: u64,
        bump: u8,
    ) -> Result<Self> {
        require!(
            (2..=MAX_SIGNERS).contains(&signers.len()),
            ReserveError::InvalidGovernance
        );
        require!(
            threshold >= 2 && usize::from(threshold) <= signers.len(),
            ReserveError::InvalidGovernance
        );
        require!(signers.contains(&namespace), ReserveError::Unauthorized);
        for (i, signer) in signers.iter().enumerate() {
            require!(
                *signer != Pubkey::default() && !signers[..i].contains(signer),
                ReserveError::InvalidGovernance
            );
        }
        require!(
            minimum_delay_seconds > 0 && maximum_lifetime_seconds > minimum_delay_seconds,
            ReserveError::InvalidTerms
        );
        require!(
            maximum_lifetime_seconds <= i64::MAX as u64,
            ReserveError::InvalidTerms
        );
        let mut fixed = [Pubkey::default(); MAX_SIGNERS];
        fixed[..signers.len()].copy_from_slice(signers);
        Ok(Self {
            namespace,
            mint,
            vault,
            signers: fixed,
            signer_count: signers.len() as u8,
            threshold,
            minimum_delay_seconds,
            maximum_lifetime_seconds,
            next_nonce: 0,
            reserved: 0,
            bump,
        })
    }

    /// A signer contributes one immutable bit regardless of repeated transactions.
    pub fn signer_bit(&self, signer: &Pubkey) -> Result<u8> {
        self.signers[..usize::from(self.signer_count)]
            .iter()
            .position(|key| key == signer)
            .map(|index| 1u8 << index)
            .ok_or_else(|| error!(ReserveError::Unauthorized))
    }

    /// Only actual balance in this program's ATA is usable; existing reservations stay senior.
    pub fn available(&self, vault_balance: u64) -> Result<u64> {
        vault_balance
            .checked_sub(self.reserved)
            .ok_or_else(|| error!(ReserveError::Insolvent))
    }
}
