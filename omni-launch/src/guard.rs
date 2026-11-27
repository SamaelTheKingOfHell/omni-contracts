//! Funding-only launch guards (docs/OMNI_FUNDING_ONLY_HARDENING.md, owner decision 21 November 2026).
//! The limits are compile-time constants: the mainnet program is immutable, so nobody can change them later.
use anchor_lang::prelude::*;

const ATOMIC: u64 = 1_000_000; // six decimals
/// Largest curve or pool buy, in OMNI received (1% of the 100,000,000 OMNI sale).
pub const MAX_BUY_TOKENS: u64 = 1_000_000 * ATOMIC;
/// Most OMNI one wallet may buy during the opening window (2% of the sale).
pub const WALLET_WINDOW_CAP_TOKENS: u64 = 2_000_000 * ATOMIC;
/// The opening window, counted from the launch's first buy.
pub const OPENING_WINDOW_SECONDS: i64 = 24 * 60 * 60;
/// During the opening window a wallet can't sell until this long after its last buy.
pub const SELL_DELAY_SECONDS: i64 = 10 * 60;
/// An emergency stop halts new buys for at most this long; sells always stay open.
pub const BUY_STOP_SECONDS: i64 = 72 * 60 * 60;
/// `buy_stop_until` of a permanent buy stop (a wind-down or an announced forced graduation); sells stay open.
pub const PERMANENT_STOP: i64 = i64::MAX;
/// A forced graduation can be announced only after a fair run: this long after the first buy, or once half the sale sold.
pub const FORCE_MIN_SECONDS: i64 = 90 * 24 * 60 * 60;
/// The least notice between announcing a forced graduation and carrying it out; buys stay stopped, sells open.
#[cfg(not(feature = "rehearsal-timing"))]
pub const FORCE_NOTICE_SECONDS: i64 = 7 * 24 * 60 * 60;
/// Rehearsal builds only (local validator, Devnet): one minute, so the whole flow can run in a test.
#[cfg(feature = "rehearsal-timing")]
pub const FORCE_NOTICE_SECONDS: i64 = 60;
/// Community (quest, competition) payouts and the GPU activation are the only ways those tokens ever move,
/// and they open only after graduation, so awarded OMNI can never be sold into the curve.
pub fn payouts_open(phase: u8) -> bool {
    phase == crate::state::GRADUATED
}

/// One per launch: when the opening window started, and the one-time emergency buy stop.
#[account]
#[derive(InitSpace)]
pub struct LaunchGuard {
    pub launch: Pubkey,
    /// Unix time of the first buy; 0 until then.
    pub window_start: i64,
    /// New buys are refused while the clock is before this; 0 when no stop is active.
    pub buy_stop_until: i64,
    /// The stop can be used once per launch.
    pub buy_stop_used: bool,
    pub bump: u8,
}

/// One per (launch, wallet): what the wallet bought in the opening window and when it last bought.
#[account]
#[derive(InitSpace)]
pub struct WalletWindow {
    pub launch: Pubkey,
    pub trader: Pubkey,
    pub bought_in_window: u64,
    pub last_buy_at: i64,
    pub bump: u8,
}

/// Why a guard refused, mapped to `LaunchError` by the caller.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum GuardRefusal {
    BuyStopped,
    BuyTooLarge,
    WalletWindowCap,
    SellTooSoon,
    StopUsed,
    ForceTooEarly,
    Arithmetic,
}

/// After an admitted buy: the window start to store and the wallet's new window total.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct BuyAdmission {
    pub window_start: i64,
    pub bought_in_window: u64,
}

fn in_window(window_start: i64, now: i64) -> bool {
    window_start != 0 && now < window_start.saturating_add(OPENING_WINDOW_SECONDS)
}

/// A buy of `tokens` at `now`: refused while stopped, above the per-buy cap, or past the wallet's window cap.
/// The first buy of the launch starts the window.
pub fn admit_buy(window_start: i64, buy_stop_until: i64, bought_in_window: u64, tokens: u64, now: i64)
    -> core::result::Result<BuyAdmission, GuardRefusal> {
    if now < buy_stop_until { return Err(GuardRefusal::BuyStopped); }
    if tokens > MAX_BUY_TOKENS { return Err(GuardRefusal::BuyTooLarge); }
    let start = if window_start == 0 { now } else { window_start };
    if !in_window(start, now) {
        return Ok(BuyAdmission { window_start: start, bought_in_window });
    }
    let total = bought_in_window.checked_add(tokens).ok_or(GuardRefusal::Arithmetic)?;
    if total > WALLET_WINDOW_CAP_TOKENS { return Err(GuardRefusal::WalletWindowCap); }
    Ok(BuyAdmission { window_start: start, bought_in_window: total })
}

/// A sell at `now`: during the opening window, only `SELL_DELAY_SECONDS` after the wallet's last buy.
/// A wallet that never bought (tokens received by transfer) has `last_buy_at` 0 and may sell.
pub fn admit_sell(window_start: i64, last_buy_at: i64, now: i64) -> core::result::Result<(), GuardRefusal> {
    if in_window(window_start, now) && last_buy_at != 0 && now < last_buy_at.saturating_add(SELL_DELAY_SECONDS) {
        return Err(GuardRefusal::SellTooSoon);
    }
    Ok(())
}

/// Start the one-time emergency stop: returns the time new buys resume by themselves.
pub fn start_stop(buy_stop_used: bool, now: i64) -> core::result::Result<i64, GuardRefusal> {
    if buy_stop_used { return Err(GuardRefusal::StopUsed); }
    now.checked_add(BUY_STOP_SECONDS).ok_or(GuardRefusal::Arithmetic)
}

/// Announce a forced graduation at `now`: allowed `FORCE_MIN_SECONDS` after the first buy or once half the sale sold.
/// Returns when it may be carried out: the larger of `FORCE_NOTICE_SECONDS` and the reserve's own notice.
pub fn admit_force_announcement(window_start: i64, sold: u64, sale_cap: u64, reserve_notice: u64, now: i64)
    -> core::result::Result<i64, GuardRefusal> {
    let ran_long = window_start != 0 && now >= window_start.saturating_add(FORCE_MIN_SECONDS);
    let half_sold = sold > 0 && u128::from(sold) * 2 >= u128::from(sale_cap);
    if !ran_long && !half_sold { return Err(GuardRefusal::ForceTooEarly); }
    let notice = i64::try_from(reserve_notice).map_err(|_| GuardRefusal::Arithmetic)?.max(FORCE_NOTICE_SECONDS);
    now.checked_add(notice).ok_or(GuardRefusal::Arithmetic)
}

/// After a forced graduation every allocation (team, community, GPU) keeps only the share that matches how much of
/// the sale sold, rounded down; the rest is burned, so the whole supply shrinks with the sale.
pub fn earned_share(team_tokens: u64, sold: u64, sale_cap: u64) -> u64 {
    if sale_cap == 0 { return 0; }
    (u128::from(team_tokens) * u128::from(sold.min(sale_cap)) / u128::from(sale_cap)) as u64
}

/// Two distinct signers, both on the reserve's governor roster.
pub fn two_governors(roster: &[Pubkey], a: &Pubkey, b: &Pubkey) -> bool {
    a != b && roster.contains(a) && roster.contains(b)
}

/// The per-buy cap holds per transaction (review finding 3): a buy must be a top-level instruction of this program
/// (no wrapper looping buys through CPI), and the transaction may hold no other curve or pool buy of this program.
pub fn one_buy_per_transaction(instructions: &AccountInfo) -> Result<()> {
    use anchor_lang::solana_program::sysvar::instructions::{load_current_index_checked, load_instruction_at_checked};
    use anchor_lang::Discriminator;
    let current = usize::from(load_current_index_checked(instructions)?);
    let me = load_instruction_at_checked(current, instructions)?;
    require_keys_eq!(me.program_id, crate::ID, crate::errors::LaunchError::OneBuyPerTransaction);
    let is_buy = |data: &[u8]| data.len() >= 8
        && (data[..8] == *crate::instruction::Buy::DISCRIMINATOR || data[..8] == *crate::instruction::PoolBuy::DISCRIMINATOR);
    let mut index = 0usize;
    while let Ok(other) = load_instruction_at_checked(index, instructions) {
        require!(index == current || other.program_id != crate::ID || !is_buy(&other.data), crate::errors::LaunchError::OneBuyPerTransaction);
        index += 1;
    }
    Ok(())
}
