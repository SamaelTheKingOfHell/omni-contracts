use crate::{errors::LaunchError, gpu_state::GpuActivationTerms};
use anchor_lang::prelude::*;
use solana_program::{bpf_loader_upgradeable, hash::hash};

pub const PROGRAM_DATA_METADATA_BYTES: usize = 45;
const ASSOCIATED_TOKEN_PROGRAM: Pubkey =
    solana_program::pubkey!("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");

pub fn settlement_addresses(program: &Pubkey, launch: &Pubkey, mint: &Pubkey) -> (Pubkey, Pubkey) {
    let authority =
        Pubkey::find_program_address(&[b"omni-gpu-settlement", launch.as_ref()], program).0;
    let destination = Pubkey::find_program_address(
        &[
            authority.as_ref(),
            anchor_spl::token::ID.as_ref(),
            mint.as_ref(),
        ],
        &ASSOCIATED_TOKEN_PROGRAM,
    )
    .0;
    (authority, destination)
}

/// Parse only immutable Loader-v3 metadata; arbitrary target code never receives signer privileges.
pub fn validate_target(
    program: &AccountInfo,
    program_data: &AccountInfo,
    terms: &GpuActivationTerms,
) -> Result<()> {
    terms.validate()?;
    let loader = bpf_loader_upgradeable::ID;
    require!(
        *program.key == terms.target_program
            && *program_data.key == terms.program_data
            && program.executable
            && *program.owner == loader
            && *program_data.owner == loader
            && !program_data.executable,
        LaunchError::GpuTarget
    );
    let expected_data = Pubkey::find_program_address(&[program.key.as_ref()], &loader).0;
    require!(expected_data == *program_data.key, LaunchError::GpuTarget);
    let program_bytes = program.try_borrow_data()?;
    require!(
        program_bytes.len() == 36
            && program_bytes[..4] == 2u32.to_le_bytes()
            && program_bytes[4..36] == program_data.key.to_bytes(),
        LaunchError::GpuTarget
    );
    let data = program_data.try_borrow_data()?;
    validate_program_data(&data, terms)
}

/// The approved hash covers exactly code_length bytes; unused account allocation must be zero.
pub fn validate_program_data(data: &[u8], terms: &GpuActivationTerms) -> Result<()> {
    terms.validate()?;
    let end = PROGRAM_DATA_METADATA_BYTES
        .checked_add(terms.code_length as usize)
        .ok_or(LaunchError::Arithmetic)?;
    require!(
        data.len() >= end
            && data.len()
                <= PROGRAM_DATA_METADATA_BYTES + crate::gpu_state::MAX_GPU_CODE_BYTES as usize
            && data[..4] == 3u32.to_le_bytes()
            && data[12] == 0,
        LaunchError::GpuTarget
    );
    let code = &data[PROGRAM_DATA_METADATA_BYTES..end];
    require!(
        code.starts_with(b"\x7fELF")
            && hash(code).to_bytes() == terms.code_sha256
            && data[end..].iter().all(|byte| *byte == 0),
        LaunchError::GpuTarget
    );
    Ok(())
}
