//! Controlled state/metadata cases; no chain, token CPI, independent governance or GPU job acceptance.
use crate::{
    community_governance::approval_mask,
    community_state::{CommunityArgs, CommunityConfig},
    gpu_state::*,
    gpu_target::*,
};
use anchor_lang::prelude::*;
use omni_treasury_reserve::config::ReserveConfig;
use solana_program::{bpf_loader_upgradeable, hash::hash};

fn reserve() -> GpuReserve {
    GpuReserve::create(
        Pubkey::new_unique(),
        Pubkey::new_unique(),
        Pubkey::new_unique(),
        1000,
        1,
    )
    .unwrap()
}
fn terms() -> GpuActivationTerms {
    GpuActivationTerms {
        nonce: 0,
        target_program: Pubkey::new_unique(),
        program_data: Pubkey::new_unique(),
        code_length: 8,
        code_sha256: hash(b"\x7fELFtest").to_bytes(),
        settlement_policy_digest: [1; 32],
    }
}
fn activation() -> GpuActivation {
    GpuActivation {
        reserve: Pubkey::new_unique(),
        terms: terms(),
        not_before: 604800,
        expires_at: 1209600,
        approvals: 3,
        executed: false,
        bump: 1,
    }
}
fn program_data() -> Vec<u8> {
    let mut data = vec![0; PROGRAM_DATA_METADATA_BYTES];
    data[..4].copy_from_slice(&3u32.to_le_bytes());
    data.extend_from_slice(b"\x7fELFtest");
    data
}

#[test]
fn exact_supply_partition_never_changes_total_or_sale_inventory() {
    let supply = 1_000_000_000_000_000u64;
    let a = allocation(supply).unwrap();
    assert_eq!(a.gpu, 325_000_000_000_000);
    assert_eq!(a.quests, 275_000_000_000_000);
    assert_eq!(a.competitions, 100_000_000_000_000);
    assert_eq!(a.community, a.quests + a.competitions);
    assert_eq!(a.community + a.gpu, supply / 10 * 7);
    assert_eq!(a.community + a.gpu + a.team + a.sale_and_liquidity, supply);
    for invalid in [0, 1, 10, 1001, u64::MAX] {
        assert!(allocation(invalid).is_err());
    }
    let largest = u64::MAX - u64::MAX % 40;
    let a = allocation(largest).unwrap();
    assert_eq!(a.community + a.gpu + a.team + a.sale_and_liquidity, largest);
}

#[test]
fn v1_awards_cannot_include_the_gpu_budget_or_rebalance_approved_categories() {
    assert!(CommunityConfig::validate_partition(
        1000,
        &CommunityArgs {
            quest_budget: 275,
            competition_budget: 100
        }
    )
    .is_ok());
    for (quest_budget, competition_budget) in [(600, 100), (375, 0), (100, 275), (274, 101)] {
        assert!(CommunityConfig::validate_partition(
            1000,
            &CommunityArgs {
                quest_budget,
                competition_budget
            }
        )
        .is_err());
    }
}

#[test]
fn gpu_and_v1_backing_cannot_substitute_for_each_other() {
    let r = reserve();
    assert!(r.validate_backing(1000, 375, 325).is_ok());
    assert!(r.validate_backing(1000, 1000, 324).is_err());
    assert!(r.validate_backing(1000, 374, 1000).is_err());
    assert!(r.validate_backing(1000, 400, 400).is_ok());
    let mut changed = r;
    changed.original_allocation += 1;
    assert!(changed.validate_backing(1000, 400, 400).is_err());
}

#[test]
fn reserve_and_activation_layouts_are_exact_and_governance_is_canonical() {
    let r = reserve();
    let mut bytes = Vec::new();
    r.try_serialize(&mut bytes).unwrap();
    assert_eq!(bytes.len(), 145);
    assert_eq!(GpuReserve::INIT_SPACE + 8, 145);
    assert_eq!(GpuActivation::INIT_SPACE + 8, 199);
    assert_eq!(terms().try_to_vec().unwrap().len(), 140);
    assert_eq!(r.notice_seconds, 604800);
    assert_eq!(r.execution_window_seconds, 604800);
    assert_ne!(r.governance_reserve, Pubkey::default());
}

#[test]
fn public_notice_and_window_are_separate_and_overflow_checked() {
    let r = reserve();
    assert_eq!(r.window(100).unwrap(), (604900, 1209700));
    assert!(r.window(i64::MAX).is_err());
    let mut changed = reserve();
    changed.notice_seconds = 60;
    assert!(changed.window(100).is_err());
    changed = reserve();
    changed.execution_window_seconds = 1;
    assert!(changed.window(100).is_err());
}

#[test]
fn threshold_duplicate_signature_and_exact_time_boundaries_fail_closed() {
    let a = Pubkey::new_unique();
    let b = Pubkey::new_unique();
    let mint = Pubkey::new_unique();
    let policy =
        ReserveConfig::create(a, mint, Pubkey::new_unique(), &[a, b], 2, 60, 86400, 1).unwrap();
    assert_eq!(approval_mask(&policy, &[a, a]).unwrap(), 1);
    let mut p = activation();
    p.approvals = approval_mask(&policy, &[a, a]).unwrap();
    assert!(p.validate_execution(2, 2, 604800).is_err());
    p.approvals |= approval_mask(&policy, &[b]).unwrap();
    assert!(p.validate_execution(2, 2, 604799).is_err());
    assert!(p.validate_execution(2, 2, 604800).is_ok());
    assert!(p.validate_execution(2, 2, 1209600).is_ok());
    assert!(p.validate_execution(2, 2, 1209601).is_err());
    p.approvals |= 0x80;
    assert!(p.validate_execution(2, 2, 604800).is_err());
}

#[test]
fn executed_proposals_and_migrated_reserves_cannot_be_reused_or_enlarged_by_donations() {
    let mut p = activation();
    p.executed = true;
    assert!(p.validate_execution(2, 2, 604800).is_err());
    let mut r = reserve();
    assert_eq!(r.original_allocation, 325);
    assert!(r.validate_backing(1000, 1000, 1000).is_ok());
    r.migrated_amount = r.original_allocation;
    assert!(r.validate_locked().is_err());
}

#[test]
fn deployed_code_hash_immutability_and_zero_tail_are_all_required() {
    let t = terms();
    let valid = program_data();
    assert!(validate_program_data(&valid, &t).is_ok());
    let mut padded = valid.clone();
    padded.extend_from_slice(&[0; 32]);
    assert!(validate_program_data(&padded, &t).is_ok());
    *padded.last_mut().unwrap() = 1;
    assert!(validate_program_data(&padded, &t).is_err());
    let mut upgradeable = valid.clone();
    upgradeable[12] = 1;
    assert!(validate_program_data(&upgradeable, &t).is_err());
    let mut wrong_kind = valid.clone();
    wrong_kind[0] = 1;
    assert!(validate_program_data(&wrong_kind, &t).is_err());
    let mut wrong_code = valid.clone();
    wrong_code[45 + 7] ^= 1;
    assert!(validate_program_data(&wrong_code, &t).is_err());
    assert!(validate_program_data(&valid[..44], &t).is_err());
    let mut invalid = t.clone();
    invalid.code_sha256 = [0; 32];
    assert!(validate_program_data(&valid, &invalid).is_err());
    invalid = t.clone();
    invalid.settlement_policy_digest = [0; 32];
    assert!(validate_program_data(&valid, &invalid).is_err());
    invalid = t.clone();
    invalid.code_length = MAX_GPU_CODE_BYTES + 1;
    assert!(validate_program_data(&valid, &invalid).is_err());
}

#[test]
fn fixed_destination_changes_with_target_launch_or_mint_and_never_is_the_source_pda() {
    let program = Pubkey::new_unique();
    let launch = Pubkey::new_unique();
    let mint = Pubkey::new_unique();
    let fixed = settlement_addresses(&program, &launch, &mint);
    assert_ne!(
        fixed,
        settlement_addresses(&Pubkey::new_unique(), &launch, &mint)
    );
    assert_ne!(
        fixed,
        settlement_addresses(&program, &Pubkey::new_unique(), &mint)
    );
    assert_ne!(
        fixed.1,
        settlement_addresses(&program, &launch, &Pubkey::new_unique()).1
    );
    assert_ne!(
        fixed.0,
        Pubkey::find_program_address(&[b"gpu-reserve", launch.as_ref()], &crate::ID).0
    );
}

#[test]
fn loader_program_linkage_owner_and_executable_are_required() {
    let loader = bpf_loader_upgradeable::ID;
    let program_key = Pubkey::new_unique();
    let data_key = Pubkey::find_program_address(&[program_key.as_ref()], &loader).0;
    let mut t = terms();
    t.target_program = program_key;
    t.program_data = data_key;
    let mut program = vec![0; 36];
    program[..4].copy_from_slice(&2u32.to_le_bytes());
    program[4..].copy_from_slice(data_key.as_ref());
    let mut data = program_data();
    let mut program_lamports = 1;
    let mut data_lamports = 1;
    let target = AccountInfo::new(
        &program_key,
        false,
        false,
        &mut program_lamports,
        &mut program,
        &loader,
        true,
        0,
    );
    let code = AccountInfo::new(
        &data_key,
        false,
        false,
        &mut data_lamports,
        &mut data,
        &loader,
        false,
        0,
    );
    assert!(validate_target(&target, &code, &t).is_ok());
    let mut not_executable = target.clone();
    not_executable.executable = false;
    assert!(validate_target(&not_executable, &code, &t).is_err());
    let wrong_owner = Pubkey::new_unique();
    let mut wrong = code.clone();
    wrong.owner = &wrong_owner;
    assert!(validate_target(&target, &wrong, &t).is_err());
    target.try_borrow_mut_data().unwrap()[4] ^= 1;
    assert!(validate_target(&target, &code, &t).is_err());
}
