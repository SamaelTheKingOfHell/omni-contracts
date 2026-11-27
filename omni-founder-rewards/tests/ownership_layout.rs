//! Core fixtures test actual decoding/current-owner checks, not live Core CPI or transfers.
use anchor_lang::{
    prelude::{AccountInfo, Pubkey},
    AccountSerialize, Space, ToAccountMetas,
};
use borsh::BorshSerialize;
use mpl_core::{
    accounts::{BaseAssetV1, BaseCollectionV1},
    types::{Key, UpdateAuthority},
};
use omni_founder_rewards::{core_assets::*, revenue::pending_receipts, state::*};

fn account(key: Pubkey, owner: Pubkey, data: Vec<u8>) -> AccountInfo<'static> {
    AccountInfo::new(
        Box::leak(Box::new(key)),
        false,
        false,
        Box::leak(Box::new(1)),
        Box::leak(data.into_boxed_slice()),
        Box::leak(Box::new(owner)),
        false,
        0,
    )
}

fn asset(owner: Pubkey, collection: Pubkey) -> BaseAssetV1 {
    BaseAssetV1 {
        key: Key::AssetV1,
        owner,
        update_authority: UpdateAuthority::Collection(collection),
        name: "OMNI Founder".into(),
        uri: "ipfs://fixture".into(),
        seq: Some(1),
    }
}

#[test]
fn current_owner_receives_unclaimed_rights_and_old_owner_is_rejected_after_transfer() {
    let nft = Pubkey::new_unique();
    let collection = Pubkey::new_unique();
    let first = Pubkey::new_unique();
    let next = Pubkey::new_unique();
    let mut data = asset(first, collection);
    let before = account(nft, mpl_core::ID, data.try_to_vec().unwrap());
    assert!(validate_asset_owner(&before, nft, collection, first).is_ok());
    assert!(validate_asset_owner(&before, nft, collection, next).is_err());
    data.owner = next;
    let after = account(nft, mpl_core::ID, data.try_to_vec().unwrap());
    assert!(validate_asset_owner(&after, nft, collection, next).is_ok());
    assert!(validate_asset_owner(&after, nft, collection, first).is_err());
}

#[test]
fn forged_program_owner_asset_collection_authority_and_metadata_are_rejected() {
    let nft = Pubkey::new_unique();
    let collection = Pubkey::new_unique();
    let owner = Pubkey::new_unique();
    let data = asset(owner, collection).try_to_vec().unwrap();
    let valid = account(nft, mpl_core::ID, data.clone());
    assert!(validate_asset_owner(&valid, Pubkey::new_unique(), collection, owner).is_err());
    assert!(validate_asset_owner(&valid, nft, Pubkey::new_unique(), owner).is_err());
    let forged = account(nft, Pubkey::new_unique(), data);
    assert!(validate_asset_owner(&forged, nft, collection, owner).is_err());
    let malformed = account(nft, mpl_core::ID, vec![1]);
    assert!(validate_asset_owner(&malformed, nft, collection, owner).is_err());
    let mut detached = asset(owner, collection);
    detached.update_authority = UpdateAuthority::Address(collection);
    assert!(validate_asset_owner(
        &account(nft, mpl_core::ID, detached.try_to_vec().unwrap()),
        nft,
        collection,
        owner
    )
    .is_err());
    let hash = solana_program::hash::hashv(&[b"ipfs://fixture"]).to_bytes();
    assert!(validate_asset_uri(&valid, hash).is_ok());
    assert!(validate_asset_uri(&valid, [0; 32]).is_err());
}

#[test]
fn authorized_collection_requires_exact_identity_core_ownership_and_pinned_authority() {
    let key = Pubkey::new_unique();
    let authority = Pubkey::new_unique();
    let data = BaseCollectionV1 {
        key: Key::CollectionV1,
        update_authority: authority,
        name: COLLECTION_NAME.into(),
        uri: "ipfs://collection".into(),
        num_minted: 2,
        current_size: 2,
    }
    .try_to_vec()
    .unwrap();
    let valid = account(key, mpl_core::ID, data.clone());
    assert!(validate_collection(&valid, key, authority).is_ok());
    assert!(validate_collection(&valid, Pubkey::new_unique(), authority).is_err());
    assert!(validate_collection(&valid, key, Pubkey::new_unique()).is_err());
    assert!(
        validate_collection(&account(key, Pubkey::new_unique(), data), key, authority).is_err()
    );
}

#[test]
fn receipt_balance_excludes_rent_and_underfunding_cannot_be_wrapped() {
    assert_eq!(pending_receipts(100, 100).unwrap(), 0);
    assert_eq!(pending_receipts(150, 100).unwrap(), 50);
    assert_eq!(pending_receipts(u64::MAX, 0).unwrap(), u64::MAX);
    assert!(pending_receipts(99, 100).is_err());
}

#[test]
fn full_payer_rent_keeps_every_prefunded_lamport_eligible_for_fixed_ten_percent() {
    use omni_founder_rewards::bootstrap::preserved_balance;
    use omni_revenue_core::fees::RevenueAccumulator;
    let rent = 5_560_000;
    for prefund in [0, 1, 9, 10, 11, rent - 1, rent, rent + 1, 1_000_000_000] {
        let balance = preserved_balance(prefund, rent).unwrap();
        let gross = pending_receipts(balance, rent).unwrap();
        assert_eq!(gross, prefund);
        let mut math = RevenueAccumulator::new(1, 2500).unwrap();
        let split = math.record_receipt(gross).unwrap();
        assert_eq!(split.founders, prefund / 10);
        assert_eq!(split.founders + split.staking + split.treasury, prefund);
    }
    assert!(preserved_balance(u64::MAX, 1).is_err());
}

#[test]
fn founder_debt_layout_is_stable_and_bounded_for_chain_clients() {
    let record = FounderRecord {
        collector: Pubkey::new_unique(),
        original_wallet: Pubkey::new_unique(),
        asset: Pubkey::new_unique(),
        weight: 0x0102030405060708,
        claimed: 11,
        metadata_uri_hash: [5; 32],
        bump: 254,
    };
    let mut data = Vec::new();
    record.try_serialize(&mut data).unwrap();
    assert_eq!(data.len(), 153);
    assert_eq!(FounderRecord::INIT_SPACE + 8, 153);
    assert_eq!(&data[8..40], record.collector.as_ref());
    assert_eq!(&data[40..72], record.original_wallet.as_ref());
    assert_eq!(&data[72..104], record.asset.as_ref());
    assert_eq!(&data[104..112], &record.weight.to_le_bytes());
    assert_eq!(&data[112..120], &11u64.to_le_bytes());
    assert_eq!(&data[120..152], &[5; 32]);
    assert_eq!(data[152], 254);
    assert_eq!(FounderVault::INIT_SPACE + 8, 40);
    assert_eq!(Collector::INIT_SPACE + 8, 671);
}

#[test]
fn canonical_pdas_are_campaign_scoped_and_staking_cpi_account_privileges_are_fixed() {
    let genesis = Pubkey::new_unique();
    let other = Pubkey::new_unique();
    let collector =
        Pubkey::find_program_address(&[b"collector", genesis.as_ref()], &omni_founder_rewards::ID)
            .0;
    assert_ne!(
        collector,
        Pubkey::find_program_address(&[b"collector", other.as_ref()], &omni_founder_rewards::ID).0
    );
    let meta = omni_founder_rewards::accounts::RevenueSettlement {
        collector,
        founder_vault: Pubkey::new_unique(),
        treasury_receiver: Pubkey::new_unique(),
        staking_reward_vault: Pubkey::new_unique(),
        staking_config: Pubkey::new_unique(),
        staking_epoch: Pubkey::new_unique(),
        staking_program: STAKING_PROGRAM,
    }
    .to_account_metas(None);
    assert_eq!(meta.len(), 7);
    for account in &meta[..6] {
        assert!(account.is_writable);
        assert!(!account.is_signer);
    }
    assert_eq!(meta[6].pubkey, STAKING_PROGRAM);
    assert!(!meta[6].is_writable);
    assert!(!meta[6].is_signer);
}

#[test]
fn collector_serialized_offsets_preserve_fixed_fee_counters_and_registry_identity() {
    let c = Collector {
        genesis: Pubkey::new_unique(),
        campaign: [9; 32],
        funding_end: 120,
        collection: Pubkey::new_unique(),
        treasury_receiver: Pubkey::new_unique(),
        staking_receiver: Pubkey::new_unique(),
        governors: [Pubkey::new_unique(); MAX_GOVERNORS],
        governor_count: 5,
        threshold: 3,
        bump: 1,
        founder_vault_bump: 2,
        collection_bump: 3,
        sealed: true,
        root_set: true,
        collection_created: true,
        fixture_metadata: false,
        merkle_root: [7; 32],
        expected_weight: 70,
        expected_count: 2,
        minted_weight: 70,
        minted_count: 2,
        founder_claimed_total: 5,
        revenue: RevenueCounters {
            gross: 100,
            founders: 10,
            staking: 25,
            treasury: 65,
            version: 8,
            staking_bps: 2500,
            version_non_founder: 90,
            version_staking: 25,
        },
        collection_uri: "ipfs://collection".into(),
    };
    let mut data = Vec::new();
    c.try_serialize(&mut data).unwrap();
    assert_eq!(&data[8..40], c.genesis.as_ref());
    assert_eq!(&data[40..72], &[9; 32]);
    assert_eq!(&data[72..80], &120i64.to_le_bytes());
    assert_eq!(&data[80..112], c.collection.as_ref());
    assert_eq!(&data[112..144], c.treasury_receiver.as_ref());
    assert_eq!(&data[144..176], c.staking_receiver.as_ref());
    assert_eq!(&data[336..345], &[5, 3, 1, 2, 3, 1, 1, 1, 0]);
    assert_eq!(&data[345..377], &[7; 32]);
    for (offset, value) in [
        (377, 70u64),
        (389, 70),
        (401, 5),
        (409, 100),
        (417, 10),
        (425, 25),
        (433, 65),
        (441, 8),
        (451, 90),
        (459, 25),
    ] {
        assert_eq!(&data[offset..offset + 8], &value.to_le_bytes());
    }
    assert_eq!(&data[385..389], &2u32.to_le_bytes());
    assert_eq!(&data[397..401], &2u32.to_le_bytes());
    assert_eq!(&data[449..451], &2500u16.to_le_bytes());
    assert_eq!(
        &data[467..471],
        &(c.collection_uri.len() as u32).to_le_bytes()
    );
    assert_eq!(&data[471..], c.collection_uri.as_bytes());
}
