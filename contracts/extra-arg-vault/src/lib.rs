#![no_std]

//! **TEST FIXTURE — a constructor with one more argument.**
//!
//! A copy of `contracts/reference-vault` in which the only change is that the
//! constructor also needs `admin: Address`. The address is stored and nothing
//! reads it: it is there so the constructor is not the
//! `(name, symbol, asset, decimals_offset)` the checker can pass.
//!
//! It exists to show what the 4 security checks report when they cannot
//! construct their temporary copy: INCONCLUSIVE `constructor_mismatch`, with
//! the constructor the vault declares, and no deploy. The 7 conformance checks
//! run as on any other vault, so a run ends with exit code 3. It is not one of
//! the 9 regression fixtures.

use soroban_sdk::{contract, contractimpl, symbol_short, Address, Env, MuxedAddress, String, Symbol};
use stellar_tokens::{
    fungible::{Base, FungibleToken},
    vault::{FungibleVault, Vault},
};

#[contract]
pub struct ExtraArgVault;

const ADMIN: Symbol = symbol_short!("ADMIN");

#[contractimpl]
impl ExtraArgVault {
    pub fn __constructor(
        e: &Env,
        name: String,
        symbol: String,
        asset: Address,
        decimals_offset: u32,
        admin: Address,
    ) {
        Vault::set_asset(e, asset);
        Vault::set_decimals_offset(e, decimals_offset);
        Base::set_metadata(e, Self::decimals(e), name, symbol);
        e.storage().instance().set(&ADMIN, &admin);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for ExtraArgVault {
    type ContractType = Vault;

    fn decimals(e: &Env) -> u32 {
        Vault::decimals(e)
    }
}

#[contractimpl(contracttrait)]
impl FungibleVault for ExtraArgVault {}
