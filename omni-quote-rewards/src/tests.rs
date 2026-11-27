//! Authored controlled arithmetic/layout cases; no chain, token or Core CPI execution.
use crate::{math, source, state::*};
use anchor_lang::prelude::*;
use solana_program::hash::hashv;

fn position() -> StakePosition {
    StakePosition::try_deserialize_unchecked(&mut vec![0u8;8+StakePosition::INIT_SPACE].as_slice()).unwrap()
}

#[test]
fn index_fragmentation_preserves_all_same_cohort_rounding() {
    let mut index=0; let mut remainder=0;
    for _ in 0..1000 {
        let (delta,next)=math::index_delta(1,7,remainder).unwrap(); index+=delta; remainder=next;
    }
    let (whole,last)=math::index_delta(1000,7,0).unwrap();
    assert_eq!((index,remainder),(whole,last));
}

#[test]
fn late_stakers_cannot_claim_past_index_and_repeated_checkpoint_pays_nothing() {
    let mut old=position(); old.principal=100;
    let (index,_)=math::index_delta(50,100,0).unwrap();
    math::checkpoint(&mut old,index).unwrap(); assert_eq!(old.accrued,50);
    let mut late=position(); late.principal=100; late.reward_index=index;
    math::checkpoint(&mut late,index).unwrap(); assert_eq!(late.accrued,0);
    old.accrued=0; math::checkpoint(&mut old,index).unwrap(); assert_eq!(old.accrued,0);
    let (delta,_)=math::index_delta(10,200,0).unwrap();
    math::checkpoint(&mut old,index+delta).unwrap(); math::checkpoint(&mut late,index+delta).unwrap();
    assert!(old.accrued+late.accrued<=10);
}

#[test]
fn full_withdrawal_keeps_debt_and_fractional_rights_without_past_replay() {
    let mut p=position(); p.principal=3;
    let (index,_)=math::index_delta(7,3,0).unwrap(); math::checkpoint(&mut p,index).unwrap();
    let earned=p.accrued; p.principal=0;
    math::checkpoint(&mut p,index+INDEX_SCALE).unwrap(); assert_eq!(p.accrued,earned);
    p.principal=3; math::checkpoint(&mut p,index+INDEX_SCALE).unwrap(); assert_eq!(p.accrued,earned);
}

#[test]
fn wide_math_maximum_and_invalid_states_are_checked() {
    let (index,remainder)=math::index_delta(u64::MAX,1,0).unwrap();
    assert_eq!(remainder,0);
    assert_eq!(math::accrued_delta(1,index,0).unwrap(),(u64::MAX,0));
    assert!(math::index_delta(1,0,0).is_err());
    assert!(math::index_delta(1,3,3).is_err());
    assert!(math::accrued_delta(2,index,0).is_err());
    let mut p=position(); p.reward_index=2; assert!(math::checkpoint(&mut p,1).is_err());
}

#[test]
fn source_requires_exact_owner_pda_discriminator_version_and_layout() {
    let owner=Pubkey::new_unique(); let mint=Pubkey::new_unique();
    let key=Pubkey::find_program_address(&[b"launch",mint.as_ref()],&owner).0;
    let mut data=vec![0u8;351]; data[..8].copy_from_slice(&hashv(&[b"account:Launch"]).to_bytes()[..8]);
    data[40..72].copy_from_slice(mint.as_ref()); data[267]=2;
    assert!(source::decode_source(key,owner,&data).is_ok());
    assert!(source::decode_source(key,Pubkey::new_unique(),&data).is_err());
    assert!(source::decode_source(key,owner,&data[..267]).is_err());
    for (offset,value) in [(0,255),(267,1),(264,3),(318,2)] {
        let mut invalid=data.clone(); invalid[offset]=value;
        assert!(source::decode_source(key,owner,&invalid).is_err());
    }
}

#[test]
fn observer_config_offsets_match_anchor_serialization() {
    let mut c=QuoteConfig::try_deserialize_unchecked(&mut vec![0u8;8+QuoteConfig::INIT_SPACE].as_slice()).unwrap();
    c.staking_cooldown_seconds=123; c.founder_received=7; c.source_sequence=9; c.total_principal=11;
    c.metadata_uri="ar://fixture".to_owned();
    let mut bytes=Vec::new(); c.try_serialize(&mut bytes).unwrap();
    assert_eq!(8+QuoteConfig::INIT_SPACE,753);
    assert_eq!(&bytes[298..306],&123u64.to_le_bytes());
    assert_eq!(&bytes[306..314],&7u64.to_le_bytes());
    assert_eq!(&bytes[346..354],&9u64.to_le_bytes());
    assert_eq!(&bytes[354..362],&11u64.to_le_bytes());
    assert_eq!(&bytes[549..553],&12u32.to_le_bytes());
    assert_eq!(&bytes[553..],b"ar://fixture");
}
