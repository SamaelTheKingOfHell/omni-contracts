use crate::errors::LaunchError;
use anchor_lang::prelude::*;

pub const GPU_NOTICE_SECONDS: u64 = 604_800;
pub const GPU_EXECUTION_WINDOW_SECONDS: u64 = 604_800;
pub const MAX_GPU_CODE_BYTES: u32 = 1_048_576;

#[derive(Debug, PartialEq)]
pub struct LaunchAllocation {
    pub gpu: u64,
    pub quests: u64,
    pub competitions: u64,
    pub community: u64,
    pub team: u64,
    pub sale_and_liquidity: u64,
}

/// Exact owner-selected supply fractions; donations and later governance cannot enlarge them.
pub fn allocation(supply: u64) -> Result<LaunchAllocation> {
    require!(supply > 0 && supply % 40 == 0, LaunchError::Configuration);
    let unit = supply / 40;
    Ok(LaunchAllocation {
        gpu: unit * 13,
        quests: unit * 11,
        competitions: unit * 4,
        community: unit * 15,
        team: unit * 4,
        sale_and_liquidity: unit * 8,
    })
}

/// Separate signer authority for the GPU vault; no generic withdrawal instruction exists.
#[account]
#[derive(InitSpace, Debug)]
pub struct GpuReserve {
    pub launch: Pubkey,
    pub mint: Pubkey,
    pub governance_reserve: Pubkey,
    pub original_allocation: u64,
    pub migrated_amount: u64,
    pub next_nonce: u64,
    pub notice_seconds: u64,
    pub execution_window_seconds: u64,
    pub bump: u8,
}

impl GpuReserve {
    pub fn create(
        launch: Pubkey,
        mint: Pubkey,
        treasury_owner: Pubkey,
        supply: u64,
        bump: u8,
    ) -> Result<Self> {
        let governance_reserve = Pubkey::find_program_address(
            &[b"reserve", treasury_owner.as_ref(), mint.as_ref()],
            &omni_treasury_reserve::ID,
        )
        .0;
        Ok(Self {
            launch,
            mint,
            governance_reserve,
            original_allocation: allocation(supply)?.gpu,
            migrated_amount: 0,
            next_nonce: 0,
            notice_seconds: GPU_NOTICE_SECONDS,
            execution_window_seconds: GPU_EXECUTION_WINDOW_SECONDS,
            bump,
        })
    }

    pub fn validate_locked(&self) -> Result<()> {
        require!(
            self.original_allocation > 0
                && self.migrated_amount == 0
                && self.notice_seconds == GPU_NOTICE_SECONDS
                && self.execution_window_seconds == GPU_EXECUTION_WINDOW_SECONDS,
            LaunchError::GpuCustody
        );
        Ok(())
    }

    pub fn window(&self, now: i64) -> Result<(i64, i64)> {
        self.validate_locked()?;
        let not_before = now
            .checked_add(self.notice_seconds as i64)
            .ok_or(LaunchError::Arithmetic)?;
        let expires_at = not_before
            .checked_add(self.execution_window_seconds as i64)
            .ok_or(LaunchError::Arithmetic)?;
        Ok((not_before, expires_at))
    }

    pub fn validate_backing(
        &self,
        supply: u64,
        community_balance: u64,
        gpu_balance: u64,
    ) -> Result<()> {
        self.validate_locked()?;
        let split = allocation(supply)?;
        require!(
            self.original_allocation == split.gpu,
            LaunchError::GpuCustody
        );
        require!(
            community_balance >= split.community && gpu_balance >= split.gpu,
            LaunchError::Insolvent
        );
        Ok(())
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace, Debug)]
pub struct GpuActivationTerms {
    pub nonce: u64,
    pub target_program: Pubkey,
    pub program_data: Pubkey,
    pub code_length: u32,
    pub code_sha256: [u8; 32],
    pub settlement_policy_digest: [u8; 32],
}

impl GpuActivationTerms {
    pub fn validate(&self) -> Result<()> {
        require!(
            self.target_program != Pubkey::default()
                && self.target_program != crate::ID
                && self.program_data != Pubkey::default()
                && (1..=MAX_GPU_CODE_BYTES).contains(&self.code_length)
                && self.code_sha256 != [0; 32]
                && self.settlement_policy_digest != [0; 32],
            LaunchError::GpuTarget
        );
        Ok(())
    }
}

#[account]
#[derive(InitSpace, Debug)]
pub struct GpuActivation {
    pub reserve: Pubkey,
    pub terms: GpuActivationTerms,
    pub not_before: i64,
    pub expires_at: i64,
    pub approvals: u8,
    pub executed: bool,
    pub bump: u8,
}

impl GpuActivation {
    pub fn validate_execution(&self, threshold: u8, signer_count: u8, now: i64) -> Result<()> {
        let count = u32::from(signer_count);
        require!(
            (2..=8).contains(&signer_count) && threshold >= 2 && threshold <= signer_count,
            LaunchError::GpuApproval
        );
        let valid = ((1u16 << count) - 1) as u8;
        require!(
            self.approvals & !valid == 0 && self.approvals.count_ones() >= u32::from(threshold),
            LaunchError::GpuApproval
        );
        require!(
            !self.executed
                && self.not_before <= now
                && now <= self.expires_at
                && self.expires_at > self.not_before,
            LaunchError::GpuWindow
        );
        Ok(())
    }
}
