//! Host-only Jupiter integration candidate. No network, wallet or deployed routing.
mod custody;
mod quote;
mod state;
#[cfg(test)] mod tests;
pub use quote::encode_native;

use jupiter_amm_interface::{AccountProvider, Amm, AmmContext, AmmError, AmmLabel,
    KeyedAccount, Quote, QuoteParams, Swap, SwapAndAccountMetas, SwapMode, SwapParams};
use solana_account::ReadableAccount;
use solana_instruction::AccountMeta;
use solana_pubkey::Pubkey;
use state::{State, TOKEN, pda};

/// Approved-program identity is supplied in keyed params, never inferred from a ticker.
#[derive(Clone)]
pub struct OmniAmm {
    program: Pubkey,
    address: Pubkey,
    state: State,
    ready: bool,
}
impl OmniAmm {
    fn buy(&self, input: &Pubkey, output: &Pubkey) -> Result<bool, AmmError> {
        if input == &self.state.quote_mint && output == &self.state.mint { return Ok(true); }
        if input == &self.state.mint && output == &self.state.quote_mint { return Ok(false); }
        Err("Unsupported mint pair".into())
    }
}
impl Amm for OmniAmm {
    fn from_keyed_account(account: &KeyedAccount, _context: &AmmContext) -> Result<Self, AmmError> {
        let params = account.params.as_ref().ok_or("Explicit approved programId required")?;
        let program: Pubkey = params.get("programId").and_then(|v| v.as_str())
            .ok_or("Explicit approved programId required")?.parse().map_err(|_| AmmError::from("Invalid programId"))?;
        if account.account.owner != program || account.account.executable || program == Pubkey::default() {
            return Err("Market program identity mismatch".into());
        }
        Ok(Self { program, address: account.key,
            state: State::decode(&account.account.data, &account.key, &program)?, ready: false })
    }
    fn label(&self) -> AmmLabel { "OMNI Custom" }
    fn program_id(&self) -> Pubkey { self.program }
    fn key(&self) -> Pubkey { self.address }
    fn get_reserve_mints(&self) -> Vec<Pubkey> { vec![self.state.mint, self.state.quote_mint] }
    fn get_accounts_to_update(&self) -> Vec<Pubkey> {
        let mut keys = vec![self.address, self.state.mint, self.state.quote_mint];
        keys.extend(custody::vaults(&self.program, &self.address)); keys
    }
    fn update(&mut self, provider: impl AccountProvider) -> Result<(), AmmError> {
        self.ready = false;
        let account = provider.try_get(&self.address)?;
        if account.owner() != &self.program || account.executable() { return Err("Invalid market owner".into()); }
        let next = State::decode(account.data(), &self.address, &self.program)?;
        if next.mint != self.state.mint || next.quote_mint != self.state.quote_mint { return Err("Market mints changed".into()); }
        custody::validate(&provider, &next, &self.program, &self.address)?;
        self.state = next; self.ready = true; Ok(())
    }
    fn quote(&self, params: &QuoteParams) -> Result<Quote, AmmError> {
        if !self.ready || params.swap_mode != SwapMode::ExactIn { return Err("Unready market or unsupported mode".into()); }
        quote::quote(&self.state, self.buy(&params.input_mint, &params.output_mint)?, params.amount)
    }
    fn get_swap_and_account_metas(&self, params: &SwapParams) -> Result<SwapAndAccountMetas, AmmError> {
        if !self.ready || !self.state.routing || ![0, 2].contains(&self.state.phase)
            || params.swap_mode != SwapMode::ExactIn { return Err("Unready market".into()); }
        let buy = self.buy(&params.source_mint, &params.destination_mint)?;
        quote::quote(&self.state, buy, params.in_amount)?;
        // This trait returns metas/decision bits, not instruction data. User output
        // floors are bound by encode_native/the reviewed router encoder instead.
        let (base_account, quote_account) = if buy { (params.destination_token_account, params.source_token_account) }
            else { (params.source_token_account, params.destination_token_account) };
        let vault = |name: &[u8]| pda(&self.program, &[name, self.address.as_ref()]);
        let graduated = self.state.phase == 2;
        let writable = |key| AccountMeta::new(key, false);
        let readonly = |key| AccountMeta::new_readonly(key, false);
        Ok(SwapAndAccountMetas { swap: Swap::Placeholder { data: Some(vec![self.state.phase, u8::from(!buy)]) },
            account_metas: vec![AccountMeta::new_readonly(params.token_transfer_authority, true), writable(self.address),
                readonly(self.state.mint), readonly(self.state.quote_mint),
                writable(vault(if graduated { b"pool-base" } else { b"base" })),
                writable(vault(if graduated { b"pool-quote" } else { b"quote" })), writable(vault(b"fees")),
                writable(base_account), writable(quote_account), readonly(TOKEN)] })
    }
    fn get_accounts_len(&self) -> usize { 10 }
    fn is_active(&self) -> bool { self.ready && self.state.routing && [0, 2].contains(&self.state.phase) }
}
