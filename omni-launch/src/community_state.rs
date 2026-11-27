use crate::errors::LaunchError;
use anchor_lang::prelude::*;

pub const QUEST: u8 = 0;
pub const COMPETITION: u8 = 1;
pub const MAX_AWARDS: u32 = 1024;
pub const MAX_POINTS_PER_AWARD: u64 = 1000;

/// Immutable spendable V1 community budgets; the separate GPU reserve is never available here.
#[account]
#[derive(InitSpace, Debug)]
pub struct CommunityConfig {
    pub launch: Pubkey,
    pub reserve: Pubkey,
    pub quest_budget: u64,
    pub competition_budget: u64,
    pub quest_committed: u64,
    pub competition_committed: u64,
    pub quest_paid: u64,
    pub competition_paid: u64,
    pub next_nonce: u64,
    pub bump: u8,
}

/// Explicit amounts must match the approved 27.5% quest and 10% competition fractions.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct CommunityArgs {
    pub quest_budget: u64,
    pub competition_budget: u64,
}

/// Exact immutable terms approved by transaction signatures, not an editable server response.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace, Debug)]
pub struct DistributionTerms {
    pub nonce: u64,
    pub category: u8,
    pub root: [u8; 32],
    pub amount: u64,
    pub points: u64,
    pub leaf_count: u32,
    pub reserve_before: u64,
    pub policy_digest: [u8; 32],
    pub calculation_digest: [u8; 32],
}

/// Pending proposals reserve nothing; activated awards cannot be cancelled, repriced or swept.
#[account]
#[derive(InitSpace, Debug)]
pub struct CommunityDistribution {
    pub config: Pubkey,
    pub terms: DistributionTerms,
    pub not_before: i64,
    pub expires_at: i64,
    pub paid: u64,
    pub claimed_count: u32,
    pub approvals: u8,
    pub activated: bool,
    pub bump: u8,
}

/// This account is never closed; replay identity spans every distribution and category.
#[account]
#[derive(InitSpace)]
pub struct CommunityReceipt {
    pub config: Pubkey,
    pub distribution: Pubkey,
    pub owner: Pubkey,
    pub receipt_id: [u8; 32],
    pub amount: u64,
    pub points: u64,
    pub claimed_slot: u64,
    pub bump: u8,
}

impl CommunityConfig {
    /// V1 awards exclude the separately locked GPU allocation and preserve the exact approved split.
    pub fn validate_partition(original_supply: u64, args: &CommunityArgs) -> Result<()> {
        let allocation = crate::gpu_state::allocation(original_supply)?;
        require!(
            args.quest_budget == allocation.quests
                && args.competition_budget == allocation.competitions
                && args.quest_budget.checked_add(args.competition_budget) == Some(allocation.community),
            LaunchError::CommunityTerms
        );
        Ok(())
    }

    /// Exclude every activated but still unclaimed obligation from future award quotes.
    pub fn available(&self, category: u8) -> Result<u64> {
        let (budget, committed) = match category {
            QUEST => (self.quest_budget, self.quest_committed),
            COMPETITION => (self.competition_budget, self.competition_committed),
            _ => return err!(LaunchError::CommunityTerms),
        };
        budget
            .checked_sub(committed)
            .ok_or_else(|| error!(LaunchError::Insolvent))
    }

    /// Check total custody, including uncommitted inventory and all unpaid awards.
    pub fn liability(&self) -> Result<u64> {
        self.quest_budget
            .checked_add(self.competition_budget)
            .and_then(|n| n.checked_sub(self.quest_paid))
            .and_then(|n| n.checked_sub(self.competition_paid))
            .ok_or_else(|| error!(LaunchError::Insolvent))
    }

    /// Bind approval to the available reserve snapshot; stale concurrent quotes fail closed.
    pub fn validate_terms(&self, terms: &DistributionTerms) -> Result<()> {
        require!(
            terms.root != [0; 32]
                && terms.policy_digest != [0; 32]
                && terms.calculation_digest != [0; 32]
                && terms.amount > 0
                && (1..=MAX_AWARDS).contains(&terms.leaf_count),
            LaunchError::CommunityTerms
        );
        let available = self.available(terms.category)?;
        require!(
            terms.reserve_before == available && terms.amount <= available,
            LaunchError::CommunityBudget
        );
        let count = u64::from(terms.leaf_count);
        require!(
            match terms.category {
                QUEST => terms.points >= count && terms.points <= count * MAX_POINTS_PER_AWARD,
                COMPETITION => terms.points == 0,
                _ => false,
            },
            LaunchError::CommunityTerms
        );
        Ok(())
    }

    /// Commit once on activation; redemption never returns this budget to availability.
    pub fn commit(&mut self, terms: &DistributionTerms) -> Result<()> {
        self.validate_terms(terms)?;
        let target = if terms.category == QUEST {
            &mut self.quest_committed
        } else {
            &mut self.competition_committed
        };
        *target = target
            .checked_add(terms.amount)
            .ok_or(LaunchError::Arithmetic)?;
        Ok(())
    }

    /// Settle within the original category's existing obligations, never another category.
    pub fn record_payment(&mut self, category: u8, amount: u64) -> Result<()> {
        let (paid, committed) = match category {
            QUEST => (&mut self.quest_paid, self.quest_committed),
            COMPETITION => (&mut self.competition_paid, self.competition_committed),
            _ => return err!(LaunchError::CommunityTerms),
        };
        let next = paid.checked_add(amount).ok_or(LaunchError::Arithmetic)?;
        require!(
            amount > 0 && next <= committed,
            LaunchError::CommunityBudget
        );
        *paid = next;
        Ok(())
    }
}

impl CommunityDistribution {
    /// Only the pending activation window expires; an activated user's award never expires.
    pub fn validate_activation(&self, threshold: u8, now: i64) -> Result<()> {
        require!(
            !self.activated && now >= self.not_before && now <= self.expires_at,
            LaunchError::CommunityWindow
        );
        require!(
            threshold >= 2 && self.approvals.count_ones() >= u32::from(threshold),
            LaunchError::CommunityApproval
        );
        Ok(())
    }

    /// A valid proof is additionally bounded by the original immutable batch totals.
    pub fn record_payment(&mut self, amount: u64) -> Result<()> {
        require!(self.activated, LaunchError::CommunityWindow);
        let paid = self
            .paid
            .checked_add(amount)
            .ok_or(LaunchError::Arithmetic)?;
        let count = self
            .claimed_count
            .checked_add(1)
            .ok_or(LaunchError::Arithmetic)?;
        require!(
            amount > 0 && paid <= self.terms.amount && count <= self.terms.leaf_count,
            LaunchError::CommunityBudget
        );
        self.paid = paid;
        self.claimed_count = count;
        Ok(())
    }
}
