//! Merkle-sum proofs for payout batches, the community scheme with GPU domains (design review finding 7): the leaf
//! binds program, launch, batch nonce, index, owner and units; nodes commit unit sums, and the root's sum must equal
//! the batch's total units.
use crate::{constants::MAX_LEAVES, errors::GpuError, state::BatchTerms};
use anchor_lang::prelude::*;
use solana_program::hash::hashv;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct UnitNode {
    pub hash: [u8; 32],
    pub units: u64,
}

pub fn leaf(program: &Pubkey, launch: &Pubkey, nonce: u64, index: u32, owner: &Pubkey, units: u64) -> UnitNode {
    UnitNode {
        hash: hashv(&[b"OMNI_GPU_LEAF_V1", program.as_ref(), launch.as_ref(), &nonce.to_le_bytes(), &index.to_le_bytes(),
            owner.as_ref(), &units.to_le_bytes()]).to_bytes(),
        units,
    }
}

/// An empty padding leaf carries zero units and a fixed hash.
pub fn empty() -> UnitNode {
    UnitNode { hash: hashv(&[b"OMNI_GPU_EMPTY_V1"]).to_bytes(), units: 0 }
}

pub fn parent(left: &UnitNode, right: &UnitNode) -> Result<UnitNode> {
    let units = left.units.checked_add(right.units).ok_or(GpuError::Arithmetic)?;
    Ok(UnitNode {
        hash: hashv(&[b"OMNI_GPU_NODE_V1", &left.hash, &left.units.to_le_bytes(), &right.hash, &right.units.to_le_bytes()]).to_bytes(),
        units,
    })
}

/// Bounded depth for the batch's leaf count, the index-determined path, the root hash and the root's unit sum.
pub fn verify(program: &Pubkey, launch: &Pubkey, terms: &BatchTerms, index: u32, owner: &Pubkey, units: u64, proof: &[UnitNode]) -> Result<()> {
    require!((1..=MAX_LEAVES).contains(&terms.leaf_count) && index < terms.leaf_count && units > 0, GpuError::Proof);
    let depth = (u32::BITS - (terms.leaf_count - 1).leading_zeros()) as usize;
    require!(proof.len() == depth, GpuError::Proof);
    let mut node = leaf(program, launch, terms.nonce, index, owner, units);
    let mut position = index;
    for sibling in proof {
        node = if position & 1 == 0 { parent(&node, sibling)? } else { parent(sibling, &node)? };
        position >>= 1;
    }
    require!(node.hash == terms.root && node.units == terms.total_units, GpuError::Proof);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(program: &Pubkey, launch: &Pubkey, nonce: u64, leaves: &[(Pubkey, u64)]) -> (Vec<Vec<UnitNode>>, UnitNode) {
        let width = leaves.len().next_power_of_two();
        let mut level: Vec<UnitNode> = (0..width).map(|i| leaves.get(i).map(|(o, u)| leaf(program, launch, nonce, i as u32, o, *u)).unwrap_or_else(empty)).collect();
        let mut levels = vec![level.clone()];
        while level.len() > 1 {
            level = level.chunks(2).map(|pair| parent(&pair[0], &pair[1]).unwrap()).collect();
            levels.push(level.clone());
        }
        (levels.clone(), levels.last().unwrap()[0].clone())
    }
    fn proof(levels: &[Vec<UnitNode>], index: usize) -> Vec<UnitNode> {
        let mut i = index;
        levels[..levels.len() - 1].iter().map(|level| { let s = level[i ^ 1].clone(); i >>= 1; s }).collect()
    }
    fn terms(root: &UnitNode, leaf_count: u32) -> BatchTerms {
        BatchTerms { nonce: 7, root: root.hash, total_units: root.units, leaf_count, policy_digest: [1; 32], calculation_digest: [2; 32],
            expected_rate_version: 0, max_total: 1 }
    }

    /// Cross-language vector: the console's TypeScript builder (src/server/omni/adminLaunch/gpuRelease.ts) must give this
    /// exact root for these fixed inputs (tests/omniAdminLaunchGpu.test.ts asserts the same hex).
    #[test]
    fn fixed_vector_for_the_console() {
        let key = |n: u8| Pubkey::new_from_array([n; 32]);
        let (levels, root) = tree(&key(1), &key(2), 3, &[(key(10), 5), (key(11), 7), (key(12), 1)]);
        assert_eq!(root.units, 13);
        assert_eq!(levels.len(), 3);
        println!("GPU_VECTOR_ROOT {}", root.hash.iter().map(|b| format!("{b:02x}")).collect::<String>());
        assert_eq!(root.hash.iter().map(|b| format!("{b:02x}")).collect::<String>(), GPU_VECTOR_ROOT);
    }
    const GPU_VECTOR_ROOT: &str = "6e1958bb36c66dd7936c83b5c835b0c1b01c7a7f743927d126b8701f0fda72cb";

    #[test]
    fn every_leaf_verifies_and_nothing_else_does() {
        let (program, launch) = (Pubkey::new_unique(), Pubkey::new_unique());
        let leaves: Vec<(Pubkey, u64)> = (0..5).map(|n| (Pubkey::new_unique(), 10 + n)).collect();
        let (levels, root) = tree(&program, &launch, 7, &leaves);
        let t = terms(&root, 5);
        assert_eq!(t.total_units, 60);
        for (i, (owner, units)) in leaves.iter().enumerate() {
            verify(&program, &launch, &t, i as u32, owner, *units, &proof(&levels, i)).unwrap();
        }
        let p = proof(&levels, 1);
        assert!(verify(&program, &launch, &t, 1, &leaves[1].0, 12, &p).is_err(), "inflated units");
        assert!(verify(&program, &launch, &t, 1, &leaves[2].0, 11, &p).is_err(), "another owner");
        assert!(verify(&program, &launch, &t, 2, &leaves[1].0, 11, &p).is_err(), "another index");
        assert!(verify(&Pubkey::new_unique(), &launch, &t, 1, &leaves[1].0, 11, &p).is_err(), "another program");
        assert!(verify(&program, &launch, &BatchTerms { nonce: 8, ..t.clone() }, 1, &leaves[1].0, 11, &p).is_err(), "another batch");
        assert!(verify(&program, &launch, &BatchTerms { total_units: 61, ..t.clone() }, 1, &leaves[1].0, 11, &p).is_err(), "root sum");
        assert!(verify(&program, &launch, &t, 1, &leaves[1].0, 11, &p[..2]).is_err(), "short proof");
        assert!(verify(&program, &launch, &t, 5, &Pubkey::new_unique(), 1, &p).is_err(), "padding index");
    }
}
