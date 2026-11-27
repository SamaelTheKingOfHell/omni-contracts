use crate::{contexts::Initialize, errors::FounderError, state::Collector};
use anchor_lang::{
    prelude::*,
    system_program::{self, Allocate, Assign, Transfer},
};

/// Pre-existing receipts must remain above a full payer-funded rent reserve, including small deposits.
pub fn preserved_balance(prefund: u64, full_rent: u64) -> Result<u64> {
    prefund
        .checked_add(full_rent)
        .ok_or_else(|| error!(FounderError::Arithmetic))
}

/// Allocates a canonical empty system account without consuming any prior revenue as account rent.
pub fn initialize_collector(accounts: &Initialize, state: &Collector) -> Result<u64> {
    let info = accounts.collector.to_account_info();
    require_keys_eq!(
        *info.owner,
        system_program::ID,
        FounderError::InvalidInitializer
    );
    require!(
        info.data_is_empty() && !info.executable,
        FounderError::InvalidInitializer
    );
    let prefund = info.lamports();
    let space = 8 + Collector::INIT_SPACE;
    let full_rent = Rent::get()?.minimum_balance(space);
    let expected = preserved_balance(prefund, full_rent)?;
    let system = accounts.system_program.to_account_info();
    system_program::transfer(
        CpiContext::new(
            system.clone(),
            Transfer {
                from: accounts.initializer.to_account_info(),
                to: info.clone(),
            },
        ),
        full_rent,
    )?;
    let genesis = state.genesis;
    let bump = [state.bump];
    let seeds: &[&[u8]] = &[b"collector", genesis.as_ref(), &bump];
    system_program::allocate(
        CpiContext::new_with_signer(
            system.clone(),
            Allocate {
                account_to_allocate: info.clone(),
            },
            &[seeds],
        ),
        space as u64,
    )?;
    system_program::assign(
        CpiContext::new_with_signer(
            system,
            Assign {
                account_to_assign: info.clone(),
            },
            &[seeds],
        ),
        &crate::ID,
    )?;
    require!(info.lamports() == expected, FounderError::Insolvent);
    state.try_serialize(&mut &mut info.try_borrow_mut_data()?[..])?;
    Ok(prefund)
}
