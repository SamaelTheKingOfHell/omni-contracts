use crate::{config::ReserveConfig, errors::ReserveError};
use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, InitSpace, PartialEq, Eq)]
pub enum CampaignStatus {
    Pending,
    Approved,
    Executed,
    Expired,
}

/// Additional campaign terms are content-addressed; amount/receiver/window are stored explicitly.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct CampaignTerms {
    pub nonce: u64,
    pub campaign_id: [u8; 32],
    pub terms_hash: [u8; 32],
    pub amount: u64,
    pub not_before: i64,
    pub expires_at: i64,
}

#[account]
#[derive(InitSpace, Debug)]
pub struct CampaignProposal {
    pub reserve: Pubkey,
    pub mint: Pubkey,
    pub recipient: Pubkey,
    pub recipient_owner: Pubkey,
    pub campaign_id: [u8; 32],
    pub terms_hash: [u8; 32],
    pub amount: u64,
    pub nonce: u64,
    pub created_at: i64,
    pub not_before: i64,
    pub expires_at: i64,
    pub approved_at: i64,
    pub execute_after: i64,
    pub approvals: u8,
    pub status: CampaignStatus,
    pub bump: u8,
}

impl CampaignProposal {
    /// Drafts consume a nonce, never funds; exact terms cannot be edited by any instruction.
    pub fn create(
        config: &mut ReserveConfig,
        reserve: Pubkey,
        proposer: Pubkey,
        recipient: Pubkey,
        recipient_owner: Pubkey,
        terms: CampaignTerms,
        now: i64,
        bump: u8,
    ) -> Result<Self> {
        config.signer_bit(&proposer)?;
        require!(terms.nonce == config.next_nonce, ReserveError::StaleNonce);
        let next = config
            .next_nonce
            .checked_add(1)
            .ok_or(ReserveError::ArithmeticOverflow)?;
        let earliest = now
            .checked_add(config.minimum_delay_seconds as i64)
            .ok_or(ReserveError::ArithmeticOverflow)?;
        let latest = now
            .checked_add(config.maximum_lifetime_seconds as i64)
            .ok_or(ReserveError::ArithmeticOverflow)?;
        require!(
            now >= 0
                && terms.amount > 0
                && terms.campaign_id != [0; 32]
                && terms.terms_hash != [0; 32]
                && terms.not_before >= earliest
                && terms.expires_at > terms.not_before
                && terms.expires_at <= latest,
            ReserveError::InvalidTerms
        );
        require!(
            recipient != Pubkey::default()
                && recipient != config.vault
                && recipient_owner != Pubkey::default()
                && recipient_owner != reserve,
            ReserveError::InvalidTerms
        );
        let result = Self {
            reserve,
            mint: config.mint,
            recipient,
            recipient_owner,
            campaign_id: terms.campaign_id,
            terms_hash: terms.terms_hash,
            amount: terms.amount,
            nonce: terms.nonce,
            created_at: now,
            not_before: terms.not_before,
            expires_at: terms.expires_at,
            approved_at: 0,
            execute_after: 0,
            approvals: 0,
            status: CampaignStatus::Pending,
            bump,
        };
        config.next_nonce = next;
        Ok(result)
    }

    /// Crossing the threshold reserves this exact campaign atomically against other approvals.
    pub fn approve(
        &mut self,
        config: &mut ReserveConfig,
        signer: Pubkey,
        vault_balance: u64,
        now: i64,
    ) -> Result<bool> {
        let bit = config.signer_bit(&signer)?;
        require!(
            now >= self.created_at && now < self.expires_at,
            ReserveError::InvalidExecutionTime
        );
        if self.approvals & bit != 0
            && matches!(
                self.status,
                CampaignStatus::Pending | CampaignStatus::Approved
            )
        {
            return Ok(false);
        }
        require!(
            self.status == CampaignStatus::Pending,
            ReserveError::NotPending
        );
        let approvals = self.approvals | bit;
        if approvals.count_ones() >= u32::from(config.threshold) {
            let execute_after = now
                .checked_add(config.minimum_delay_seconds as i64)
                .ok_or(ReserveError::ArithmeticOverflow)?
                .max(self.not_before);
            require!(
                execute_after < self.expires_at,
                ReserveError::InvalidExecutionTime
            );
            require!(
                config.available(vault_balance)? >= self.amount,
                ReserveError::InsufficientReserve
            );
            let reserved = config
                .reserved
                .checked_add(self.amount)
                .ok_or(ReserveError::ArithmeticOverflow)?;
            config.reserved = reserved;
            self.approved_at = now;
            self.execute_after = execute_after;
            self.status = CampaignStatus::Approved;
        }
        self.approvals = approvals;
        Ok(true)
    }

    /// Validate before the sole token CPI; execution cannot consume another campaign's reservation.
    pub fn execution_budget(
        &self,
        config: &ReserveConfig,
        vault_balance: u64,
        now: i64,
    ) -> Result<u64> {
        require!(
            self.status == CampaignStatus::Approved,
            ReserveError::NotApproved
        );
        require!(
            now >= self.execute_after && now < self.expires_at,
            ReserveError::InvalidExecutionTime
        );
        config.available(vault_balance)?;
        config
            .reserved
            .checked_sub(self.amount)
            .ok_or_else(|| error!(ReserveError::Insolvent))
    }

    /// Expiry cannot confiscate spent tokens and releases an approved reservation only once.
    pub fn expire(&mut self, config: &mut ReserveConfig, now: i64) -> Result<()> {
        require!(
            now >= self.expires_at
                && matches!(
                    self.status,
                    CampaignStatus::Pending | CampaignStatus::Approved
                ),
            ReserveError::NotExpirable
        );
        let reserved = if self.status == CampaignStatus::Approved {
            config
                .reserved
                .checked_sub(self.amount)
                .ok_or(ReserveError::Insolvent)?
        } else {
            config.reserved
        };
        config.reserved = reserved;
        self.status = CampaignStatus::Expired;
        Ok(())
    }
}
