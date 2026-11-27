//! Forced graduation and wind-down rules: when it can be announced, its notice, and the team's earned share.
use crate::guard::*;

const T0: i64 = 1_800_000_000;
const DAY: i64 = 24 * 60 * 60;
const OMNI: u64 = 1_000_000;
const CAP: u64 = 100_000_000 * OMNI;
const TEAM: u64 = 100_000_000 * OMNI;

#[test]
fn it_can_be_announced_after_90_days_or_once_half_the_sale_sold() {
    // Before 90 days and under half sold: refused, including a launch with no buys at all.
    assert_eq!(admit_force_announcement(T0, CAP / 2 - 1, CAP, 60, T0 + 90 * DAY - 1), Err(GuardRefusal::ForceTooEarly));
    assert_eq!(admit_force_announcement(0, 0, CAP, 60, T0 + 1_000 * DAY), Err(GuardRefusal::ForceTooEarly));
    // Exactly 90 days after the first buy.
    assert!(admit_force_announcement(T0, 1, CAP, 60, T0 + 90 * DAY).is_ok());
    // Exactly half sold, on the first day.
    assert!(admit_force_announcement(T0, CAP / 2, CAP, 60, T0 + 1).is_ok());
}

#[cfg(not(feature = "rehearsal-timing"))]
#[test]
fn the_notice_is_at_least_seven_days_and_follows_a_longer_reserve_notice() {
    let now = T0 + 90 * DAY;
    assert_eq!(admit_force_announcement(T0, 1, CAP, 60, now), Ok(now + 7 * DAY));
    assert_eq!(admit_force_announcement(T0, 1, CAP, 604_800, now), Ok(now + 7 * DAY));
    assert_eq!(admit_force_announcement(T0, 1, CAP, 30 * 86_400, now), Ok(now + 30 * DAY));
    assert_eq!(admit_force_announcement(T0, 1, CAP, u64::MAX, now), Err(GuardRefusal::Arithmetic));
}

#[test]
fn the_team_keeps_only_the_share_that_matches_the_sale() {
    assert_eq!(earned_share(TEAM, CAP, CAP), TEAM);
    assert_eq!(earned_share(TEAM, CAP / 2, CAP), TEAM / 2);
    assert_eq!(earned_share(TEAM, 0, CAP), 0);
    assert_eq!(earned_share(TEAM, CAP + 5, CAP), TEAM);
    // Rounds down: the team never gets more than its share.
    assert_eq!(earned_share(3, 1, 2), 1);
}

#[test]
fn a_permanent_stop_refuses_every_buy_forever_and_the_one_time_stop_is_used_up() {
    for now in [T0, T0 + 365 * DAY, i64::MAX - 1] {
        assert_eq!(admit_buy(T0, PERMANENT_STOP, 0, 1, now), Err(GuardRefusal::BuyStopped));
    }
    // Sells stay open (outside the opening window's speed bump).
    assert!(admit_sell(T0, T0, T0 + 2 * DAY).is_ok());
    assert_eq!(start_stop(true, T0), Err(GuardRefusal::StopUsed));
}
