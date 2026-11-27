use super::*;

fn key(value: u8) -> Pubkey {
    Pubkey::new_from_array([value; 32])
}
fn config() -> ReserveConfig {
    ReserveConfig::create(
        key(1),
        key(9),
        key(10),
        &[key(1), key(2), key(3)],
        2,
        10,
        1000,
        200,
    )
    .unwrap()
}
fn terms(nonce: u64, amount: u64) -> CampaignTerms {
    CampaignTerms {
        nonce,
        campaign_id: [11; 32],
        terms_hash: [12; 32],
        amount,
        not_before: 110,
        expires_at: 400,
    }
}
fn proposal(config: &mut ReserveConfig, amount: u64) -> CampaignProposal {
    let args = terms(config.next_nonce, amount);
    CampaignProposal::create(config, key(20), key(1), key(21), key(22), args, 100, 201).unwrap()
}
fn approve(config: &mut ReserveConfig, proposal: &mut CampaignProposal, balance: u64) {
    proposal.approve(config, key(1), balance, 101).unwrap();
    proposal.approve(config, key(2), balance, 102).unwrap();
}

#[path = "tests/governance.rs"]
mod governance;
#[path = "tests/lifecycle.rs"]
mod lifecycle;

#[path = "tests/accounts.rs"]
mod accounts;
#[path = "tests/constraints.rs"]
mod constraints;
