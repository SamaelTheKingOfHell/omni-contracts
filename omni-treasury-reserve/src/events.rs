use anchor_lang::prelude::*;

#[event]
pub struct ReserveInitialized {
    pub reserve: Pubkey,
    pub mint: Pubkey,
    pub vault: Pubkey,
    pub signers: Vec<Pubkey>,
    pub threshold: u8,
    pub minimum_delay_seconds: u64,
    pub maximum_lifetime_seconds: u64,
}
#[event]
pub struct CampaignProposed {
    pub reserve: Pubkey,
    pub proposal: Pubkey,
    pub campaign_id: [u8; 32],
    pub terms_hash: [u8; 32],
    pub nonce: u64,
    pub amount: u64,
    pub recipient: Pubkey,
    pub recipient_owner: Pubkey,
    pub not_before: i64,
    pub expires_at: i64,
}
#[event]
pub struct CampaignApproved {
    pub proposal: Pubkey,
    pub approver: Pubkey,
    pub approvals: u8,
    pub threshold_reached: bool,
    pub reserved_total: u64,
}
#[event]
pub struct CampaignExecuted {
    pub proposal: Pubkey,
    pub amount: u64,
    pub recipient: Pubkey,
    pub remaining_reserved: u64,
}
#[event]
pub struct CampaignExpired {
    pub proposal: Pubkey,
    pub remaining_reserved: u64,
}
