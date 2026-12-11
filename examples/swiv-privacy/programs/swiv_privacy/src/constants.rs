//! PDA namespaces, public protocol limits and the MagicBlock program addresses
//! the settlement instructions are pinned to.

use naclac_lang::prelude::*;

pub const DELEGATION_PROGRAM_ID: Address = address!("DELeGGvXpWV2fqJUhqcF5ZSYMS4JTLjteaAMARRSaeSh");
pub const MAGIC_PROGRAM_ID: Address = address!("Magic11111111111111111111111111111111111111");
pub const MAGIC_CONTEXT_ID: Address = address!("MagicContext1111111111111111111111111111111");
pub const MAGIC_ACCOUNT_VAULT_ID: Address = address!("MagicVau1t999999999999999999999999999999999");
pub const PERMISSION_PROGRAM_ID: Address = address!("ACLseoPoyC3cBqoUtkbjZ4aDrkurZW86v19pXz2XQnp1");

pub const SEED_PROTOCOL: &[u8] = b"protocol_v1";
pub const SEED_POOL: &[u8] = b"pool";
pub const SEED_POOL_VAULT: &[u8] = b"pool_vault";
pub const SEED_BET: &[u8] = b"bet";
pub const SEED_STAKE: &[u8] = b"stake";

pub const MAX_STRATEGY_LENGTH: usize = 32;
pub const MERCY_BUFFER_DEFAULT: u64 = 500;
pub const DISCRIMINATOR_SIZE: usize = 8;
pub const MAX_FEE_BPS: u64 = 1000;
pub const MAX_TITLE_LENGTH: usize = 128;
pub const REFUND_TIMEOUT_SECONDS: i64 = 60;
pub const PERMISSION_RENT_DATA_LEN: u32 = 150;

#[cfg(test)]
mod tests {
    use {super::*, ephemeral_rollups_pinocchio::{acl, consts}};

    #[test]
    fn magicblock_addresses_match_the_sdk() {
        assert_eq!(DELEGATION_PROGRAM_ID.to_bytes(), consts::DELEGATION_PROGRAM_ID.to_bytes());
        assert_eq!(MAGIC_PROGRAM_ID.to_bytes(), consts::MAGIC_PROGRAM_ID.to_bytes());
        assert_eq!(MAGIC_CONTEXT_ID.to_bytes(), consts::MAGIC_CONTEXT_ID.to_bytes());
        assert_eq!(MAGIC_ACCOUNT_VAULT_ID.to_bytes(), consts::MAGIC_ACCOUNT_VAULT_ID.to_bytes());
        assert_eq!(PERMISSION_PROGRAM_ID.to_bytes(), acl::PERMISSION_PROGRAM_ID.to_bytes());
    }
}
