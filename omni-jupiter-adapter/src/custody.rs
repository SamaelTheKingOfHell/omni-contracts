use crate::state::{State, TOKEN, pda};
use jupiter_amm_interface::{AccountProvider, AmmError};
use solana_account::ReadableAccount;
use solana_pubkey::Pubkey;

pub fn vaults(program: &Pubkey, launch: &Pubkey) -> Vec<Pubkey> {
    [b"base".as_slice(), b"quote", b"fees", b"pool-base", b"pool-quote", b"community", b"team"]
        .iter().map(|seed| pda(program, &[seed, launch.as_ref()])).collect()
}

fn token(account: &impl ReadableAccount, mint: &Pubkey, owner: &Pubkey) -> Result<u64, AmmError> {
    let data = account.data();
    if account.owner() != &TOKEN || account.executable() || data.len() != 165
        || &data[..32] != mint.as_ref() || &data[32..64] != owner.as_ref()
        || data[108] != 1 || data[72..76] != [0; 4] || data[129..133] != [0; 4] {
        return Err("Invalid canonical custody".into());
    }
    Ok(u64::from_le_bytes(data[64..72].try_into().unwrap()))
}

fn mint(account: &impl ReadableAccount, original: Option<u64>) -> Result<(), AmmError> {
    let data = account.data();
    if account.owner() != &TOKEN || account.executable() || data.len() != 82 || data[44] != 6 || data[45] != 1 {
        return Err("Invalid classic six-decimal mint".into());
    }
    if let Some(supply) = original {
        if data[..4] != [0; 4] || data[46..50] != [0; 4]
            || u64::from_le_bytes(data[36..44].try_into().unwrap()) > supply {
            return Err("Invalid fixed supply or mint authorities".into());
        }
    }
    Ok(())
}

/// Reject missing, forged or underbacked cached accounts; donations do not alter quotes.
pub fn validate(provider: &impl AccountProvider, state: &State, program: &Pubkey, launch: &Pubkey) -> Result<(), AmmError> {
    mint(&provider.try_get(&state.mint)?, Some(state.amounts[0]))?;
    mint(&provider.try_get(&state.quote_mint)?, None)?;
    let addresses = vaults(program, launch);
    let mut balances = Vec::new();
    for (i, address) in addresses.iter().enumerate() {
        let denomination = if [1, 2, 4].contains(&i) { &state.quote_mint } else { &state.mint };
        balances.push(token(&provider.try_get(address)?, denomination, launch)?);
    }
    if balances[2] < state.liability()? {
        return Err("Invalid fee or community custody".into());
    }
    if state.phase < 2 {
        if balances[0] < state.amounts[0] / 5 - state.amounts[2] || balances[1] < state.amounts[3]
            || balances[5] < state.amounts[0] / 10 * 7 || balances[6] < state.amounts[0] / 10 {
            return Err("Curve custody underfunded".into());
        }
        state.curve().validate(&state.config()).map_err(|_| AmmError::from("Invalid curve backing"))?;
    } else if balances[3] < state.amounts[10] || balances[4] < state.amounts[11] {
        return Err("Pool custody underfunded".into());
    }
    Ok(())
}
