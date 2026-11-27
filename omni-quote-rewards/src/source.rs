use crate::{errors::QuoteError, state::QuoteConfig};
use anchor_lang::prelude::*;
use solana_program::hash::hashv;

pub const SOURCE_LEN: usize = 351;

/// Reviewed v2 prefix fields used without introducing a circular Launch-program dependency.
pub struct SourceState {
    pub original_supply: u64,
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub treasury_owner: Pubkey,
    pub founder_earned: u64,
    pub staking_earned: u64,
    pub staking_forwarded: u64,
    pub sequence: u64,
    pub graduation_slot: u64,
    pub phase: u8,
    pub routing_ready: bool,
    pub quote_rewards: Pubkey,
}

fn u64_at(data: &[u8], offset: usize) -> Result<u64> {
    let bytes: [u8; 8] = data.get(offset..offset + 8)
        .ok_or(QuoteError::InvalidSource)?.try_into()
        .map_err(|_| error!(QuoteError::InvalidSource))?;
    Ok(u64::from_le_bytes(bytes))
}
fn key_at(data: &[u8], offset: usize) -> Result<Pubkey> {
    let bytes: [u8; 32] = data.get(offset..offset + 32)
        .ok_or(QuoteError::InvalidSource)?.try_into()
        .map_err(|_| error!(QuoteError::InvalidSource))?;
    Ok(Pubkey::new_from_array(bytes))
}

/// Exact length, discriminator, version and canonical PDA must agree before reading any counter.
pub fn decode_source(key: Pubkey, owner: Pubkey, data: &[u8]) -> Result<SourceState> {
    require!(data.len() == SOURCE_LEN && data[267] == 2, QuoteError::InvalidSource);
    require!(data[..8] == hashv(&[b"account:Launch"]).to_bytes()[..8], QuoteError::InvalidSource);
    let mint = key_at(data, 40)?;
    require_keys_eq!(key, Pubkey::find_program_address(&[b"launch", mint.as_ref()], &owner).0,
        QuoteError::InvalidSource);
    require!(data[264] <= 2 && data[318] <= 1, QuoteError::InvalidSource);
    Ok(SourceState {
        original_supply: u64_at(data, 136)?,
        mint, quote_mint: key_at(data, 72)?, treasury_owner: key_at(data, 104)?,
        founder_earned: u64_at(data, 176)?, staking_earned: u64_at(data, 184)?,
        staking_forwarded: u64_at(data, 302)?, sequence: u64_at(data, 256)?,
        graduation_slot: u64_at(data, 248)?, phase: data[264], routing_ready: data[318] == 1,
        quote_rewards: key_at(data, 319)?,
    })
}

/// Pins every later operation to the actual program and mint captured by Launch-signed bootstrap.
pub fn read_source(info: &AccountInfo, config: &QuoteConfig) -> Result<SourceState> {
    require_keys_eq!(*info.key, config.launch, QuoteError::InvalidSource);
    require_keys_eq!(*info.owner, config.source_program, QuoteError::InvalidSource);
    let state = decode_source(*info.key, *info.owner, &info.try_borrow_data()?)?;
    require!(state.mint == config.mint && state.quote_mint == config.quote_mint,
        QuoteError::InvalidSource);
    Ok(state)
}

/// A weight change cannot outrun unforwarded earned fees or a source swap checkpoint.
pub fn synchronized(info: &AccountInfo, config: &Account<QuoteConfig>) -> Result<()> {
    let source = read_source(info, config)?;
    require!(source.routing_ready && source.quote_rewards == config.key()
        && source.staking_earned == source.staking_forwarded
        && source.staking_forwarded == config.staking_received
        && source.sequence == config.source_sequence, QuoteError::SourceNotSynchronized);
    Ok(())
}
