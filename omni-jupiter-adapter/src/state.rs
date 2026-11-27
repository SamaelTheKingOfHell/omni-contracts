use jupiter_amm_interface::AmmError;
use omni_curve_core::{CurveConfig, CurveState, FeeLedger, PoolState};
use sha2::{Digest, Sha256};
use solana_pubkey::Pubkey;

pub const TOKEN: Pubkey = solana_pubkey::pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");

#[derive(Clone)]
pub struct State {
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub amounts: [u64; 16],
    pub phase: u8,
    pub routing: bool,
    pub founder_forwarded: u64,
    pub staking_forwarded: u64,
    pub treasury_forwarded: u64,
}

fn amount(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().unwrap())
}
pub fn pda(program: &Pubkey, seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, program).0
}

impl State {
    pub fn decode(data: &[u8], address: &Pubkey, program: &Pubkey) -> Result<Self, AmmError> {
        if data.len() != 351 || data[..8] != Sha256::digest(b"account:Launch")[..8]
            || data[267] != 2 || data[264] > 2 || data[265] > 1 || data[318] > 1 {
            return Err("Invalid Launch v2 layout".into());
        }
        let key = |offset| Pubkey::new_from_array(data[offset..offset + 32].try_into().unwrap());
        let mut amounts = [0; 16];
        for (i, value) in amounts.iter_mut().enumerate() { *value = amount(data, 136 + 8 * i); }
        let state = Self { mint: key(40), quote_mint: key(72), amounts,
            phase: data[264], routing: data[318] == 1,
            founder_forwarded: amount(data, 294), staking_forwarded: amount(data, 302),
            treasury_forwarded: amount(data, 310) };
        let (expected, bump) = Pubkey::find_program_address(&[b"launch", state.mint.as_ref()], program);
        if expected != *address || bump != data[266] || state.mint == state.quote_mint
            || state.mint == Pubkey::default() || state.quote_mint == Pubkey::default()
            || amount(data, 268) == 0 || u16::from_le_bytes(data[284..286].try_into().unwrap()) > 9000 {
            return Err("Invalid market identity or fee policy".into());
        }
        let a = &state.amounts;
        let protocol = (u128::from(a[4]) * 100 / 125) as u64;
        let nonfounder = protocol - protocol / 10;
        let start = amount(data, 286);
        let weight = u16::from_le_bytes(data[284..286].try_into().unwrap());
        let current_treasury = (u128::from(nonfounder.checked_sub(start).ok_or("Invalid epoch")?) * u128::from(weight) / 9000) as u64;
        if a[5] != protocol / 10 || a[8] != a[4] - protocol
            || a[6].checked_add(a[7]) != Some(nonfounder)
            || a[7] < current_treasury || a[6] < nonfounder - start - current_treasury
            || amount(data, 268) == 1 && (weight != 6500 || start != 0)
            || a[2] > a[1] || a[9] > a[8]
            || state.founder_forwarded > a[5] || state.staking_forwarded > a[6]
            || state.treasury_forwarded > a[7]
            || state.phase < 2 && data[265] != 0
            || state.phase == 1 && a[2] != a[1]
            || state.phase == 2 && (a[3] != 0 || a[13] < 5_000_000_000 || a[12] == 0 || a[10] == 0 || a[11] == 0) {
            return Err("Invalid market accounting".into());
        }
        state.config().validate().map_err(|_| AmmError::from("Invalid curve configuration"))?;
        Ok(state)
    }
    pub fn config(&self) -> CurveConfig {
        CurveConfig { original_supply: self.amounts[0], sale_cap_tokens: self.amounts[1],
            token_decimals: 6, quote_decimals: 6, starting_fdv_quote: 10_000_000_000,
            graduation_quote_target: 5_000_000_000 }
    }
    pub fn curve(&self) -> CurveState { CurveState { sold_tokens: self.amounts[2], real_quote_reserves: self.amounts[3] } }
    pub fn pool(&self) -> PoolState { PoolState { base_reserves: self.amounts[10], quote_reserves: self.amounts[11] } }
    pub fn ledger(&self) -> FeeLedger { FeeLedger { total_fees_quote: self.amounts[4] } }
    pub fn liability(&self) -> Result<u64, AmmError> {
        self.amounts[4].checked_sub(self.amounts[9]).and_then(|n| n.checked_sub(self.founder_forwarded))
            .and_then(|n| n.checked_sub(self.staking_forwarded)).and_then(|n| n.checked_sub(self.treasury_forwarded))
            .ok_or_else(|| "Invalid fee liabilities".into())
    }
}
