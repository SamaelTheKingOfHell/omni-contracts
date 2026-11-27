use crate::{community_state::*, errors::LaunchError};
use anchor_lang::prelude::*;
use solana_program::hash::hashv;

/// A sibling commits both token and point sums; membership cannot overstate the root budget.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct SumNode {
    pub hash: [u8; 32],
    pub amount: u64,
    pub points: u64,
}

/// Exact complete award. There is no partial claim, redirect, expiry or alternative receipt ID.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct ClaimArgs {
    pub receipt_id: [u8; 32],
    pub amount: u64,
    pub points: u64,
    pub index: u32,
    pub proof: Vec<SumNode>,
}

/// Fixed-width domains bind the actual program, launch, batch, category, wallet and business receipt.
pub fn award_leaf(
    program: &Pubkey,
    launch: &Pubkey,
    terms: &DistributionTerms,
    owner: &Pubkey,
    args: &ClaimArgs,
) -> SumNode {
    SumNode {
        hash: hashv(&[
            b"OMNI_COMMUNITY_LEAF_V1",
            program.as_ref(),
            launch.as_ref(),
            &terms.nonce.to_le_bytes(),
            &[terms.category],
            &args.index.to_le_bytes(),
            &args.receipt_id,
            owner.as_ref(),
            &args.amount.to_le_bytes(),
            &args.points.to_le_bytes(),
        ])
        .to_bytes(),
        amount: args.amount,
        points: args.points,
    }
}

/// Ordered sum-tree parent; proof direction is determined by the committed leaf index.
pub fn parent(left: &SumNode, right: &SumNode) -> Result<SumNode> {
    let amount = left
        .amount
        .checked_add(right.amount)
        .ok_or(LaunchError::Arithmetic)?;
    let points = left
        .points
        .checked_add(right.points)
        .ok_or(LaunchError::Arithmetic)?;
    Ok(SumNode {
        hash: hashv(&[
            b"OMNI_COMMUNITY_NODE_V1",
            &left.hash,
            &left.amount.to_le_bytes(),
            &left.points.to_le_bytes(),
            &right.hash,
            &right.amount.to_le_bytes(),
            &right.points.to_le_bytes(),
        ])
        .to_bytes(),
        amount,
        points,
    })
}

/// Check bounded depth and both authoritative sums, rather than only a supplied Merkle hash.
pub fn verify(
    program: &Pubkey,
    launch: &Pubkey,
    terms: &DistributionTerms,
    owner: &Pubkey,
    args: &ClaimArgs,
) -> Result<()> {
    require!(
        (1..=MAX_AWARDS).contains(&terms.leaf_count)
            && args.index < terms.leaf_count
            && args.amount > 0
            && args.receipt_id != [0; 32],
        LaunchError::CommunityProof
    );
    require!(
        match terms.category {
            QUEST => (1..=MAX_POINTS_PER_AWARD).contains(&args.points),
            COMPETITION => args.points == 0,
            _ => false,
        },
        LaunchError::CommunityProof
    );
    let depth = (u32::BITS - (terms.leaf_count - 1).leading_zeros()) as usize;
    require!(args.proof.len() == depth, LaunchError::CommunityProof);
    let mut node = award_leaf(program, launch, terms, owner, args);
    let mut index = args.index;
    for sibling in &args.proof {
        node = if index & 1 == 0 {
            parent(&node, sibling)?
        } else {
            parent(sibling, &node)?
        };
        index >>= 1;
    }
    require!(
        node.hash == terms.root && node.amount == terms.amount && node.points == terms.points,
        LaunchError::CommunityProof
    );
    Ok(())
}
