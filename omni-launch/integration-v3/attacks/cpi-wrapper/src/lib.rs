//! Attack-only wrapper for the OMNI v3 local attack round. Never deployed outside a local validator.
//! Accounts: [0] = target program, [1..] = the target instruction's accounts (signer and writable flags are inherited).
//! Data: [count: u8][inner instruction data...]. The inner instruction is invoked `count` times through CPI,
//! which is how a wrapper would try to loop capped buys inside one transaction.
use solana_program::{account_info::AccountInfo, entrypoint, entrypoint::ProgramResult,
    instruction::{AccountMeta, Instruction}, program::invoke, program_error::ProgramError, pubkey::Pubkey};

entrypoint!(process);

fn process(_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let (&count, inner) = data.split_first().ok_or(ProgramError::InvalidInstructionData)?;
    let (target, rest) = accounts.split_first().ok_or(ProgramError::NotEnoughAccountKeys)?;
    let metas: Vec<AccountMeta> = rest.iter().map(|a| AccountMeta { pubkey: *a.key, is_signer: a.is_signer, is_writable: a.is_writable }).collect();
    let ix = Instruction { program_id: *target.key, accounts: metas, data: inner.to_vec() };
    for _ in 0..count { invoke(&ix, rest)?; }
    Ok(())
}
