use super::*;
use crate::{
    epoch::RewardEpoch,
    operations::{claim_transition, principal_change},
    position::{PositionEpoch, StakePosition},
};

const ORIGIN: i64 = 1000;
fn key(n: u8) -> Pubkey {
    Pubkey::new_from_array([n; 32])
}
fn config() -> StakingConfig {
    StakingConfig::create(key(1), key(2), key(3), WEEK, ORIGIN, 1, 2).unwrap()
}
fn epoch(config: &StakingConfig, index: u64) -> RewardEpoch {
    let (start, end) = config.bounds(index).unwrap();
    RewardEpoch {
        config: key(9),
        index,
        start,
        end,
        total_weight: 0,
        budget: 0,
        claimed_total: 0,
        finalized: false,
        bump: 3,
    }
}
fn position(config: &StakingConfig, owner: u8, now: i64) -> StakePosition {
    StakePosition {
        config: key(9),
        owner: key(owner),
        amount: 0,
        checkpoint_epoch: config.current_epoch(now).unwrap(),
        checkpoint_at: now,
        bump: 4,
    }
}
fn receipt(position: &StakePosition) -> PositionEpoch {
    PositionEpoch {
        config: position.config,
        position: key(20),
        owner: position.owner,
        index: position.checkpoint_epoch,
        weight: 0,
        finished: false,
        claimed: false,
        claimed_amount: 0,
        bump: 5,
    }
}
fn end() -> i64 {
    ORIGIN + WEEK as i64
}
fn close(c: &mut StakingConfig, e: &mut RewardEpoch, p: &mut StakePosition, r: &mut PositionEpoch) {
    e.checkpoint(c, e.end).unwrap();
    r.checkpoint(p, c, e.end).unwrap();
    let mut next = epoch(c, e.index + 1);
    e.finalize(c, &mut next, e.end).unwrap();
}

#[path = "tests/accounts.rs"]
mod accounts;
#[path = "tests/constraints.rs"]
mod constraints;
#[path = "tests/epochs.rs"]
mod epochs;
#[path = "tests/rewards.rs"]
mod rewards;
