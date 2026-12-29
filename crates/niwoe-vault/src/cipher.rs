//! Which encryption a database gets. NIWOE chooses; nobody has to know what
//! Argon2 is (decided by the user, 29.12.2026).

use std::time::{Duration, Instant};

use keepass::config::{
    CompressionConfig, DatabaseConfig, InnerCipherConfig, KdfConfig, OuterCipherConfig,
};
use keepass::CURRENT_TARGET_DATABASE_VERSION;

const MIB: u64 = 1024 * 1024;
/// More would be stronger, but iOS gives a program that fills in passwords
/// little memory, and the same file is opened on phones.
pub const MEMORY: u64 = 64 * MIB;
const LANES: u32 = 2;
const LEAST_ROUNDS: u64 = 4;
const MOST_ROUNDS: u64 = 64;
/// How long opening may take on this computer.
const TARGET: Duration = Duration::from_secs(1);

/// The recommended encryption with `rounds` of Argon2id.
pub fn recommended(rounds: u64) -> DatabaseConfig {
    let mut config = DatabaseConfig::default();
    config.version = CURRENT_TARGET_DATABASE_VERSION;
    config.outer_cipher_config = OuterCipherConfig::AES256;
    config.inner_cipher_config = InnerCipherConfig::ChaCha20;
    config.compression_config = CompressionConfig::GZip;
    config.kdf_config = KdfConfig::Argon2id {
        iterations: rounds.max(LEAST_ROUNDS),
        memory: MEMORY,
        parallelism: LANES,
        version: argon2::Version::Version13,
    };
    config
}

/// So little work for the key that a test does not wait for it. Never for
/// passwords of a person.
#[doc(hidden)]
pub fn least() -> DatabaseConfig {
    let mut config = recommended(LEAST_ROUNDS);
    if let KdfConfig::Argon2id { memory, .. } = &mut config.kdf_config {
        *memory = MIB;
    }
    config
}

/// As many rounds as this computer does in about a second.
pub fn measured_rounds() -> u64 {
    let config = argon2::Config {
        variant: argon2::Variant::Argon2id,
        mem_cost: (MEMORY / 1024) as u32,
        time_cost: LEAST_ROUNDS as u32,
        lanes: LANES,
        ..argon2::Config::default()
    };
    let start = Instant::now();
    if argon2::hash_raw(b"measure", b"only to measure!", &config).is_err() {
        return LEAST_ROUNDS;
    }
    rounds_for(start.elapsed())
}

fn rounds_for(least_took: Duration) -> u64 {
    let took = least_took.as_secs_f64().max(1e-6);
    let rounds = LEAST_ROUNDS as f64 * TARGET.as_secs_f64() / took;
    (rounds as u64).clamp(LEAST_ROUNDS, MOST_ROUNDS)
}

/// Whether a database is protected less well than a new one would be.
pub fn is_weak(config: &DatabaseConfig) -> bool {
    let kdf = match &config.kdf_config {
        KdfConfig::Argon2 {
            iterations, memory, ..
        }
        | KdfConfig::Argon2id {
            iterations, memory, ..
        } => *memory < MEMORY || *iterations < 2,
        _ => true,
    };
    let inner = config.inner_cipher_config != InnerCipherConfig::ChaCha20;
    kdf || inner || !crate::vault::writable(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_database_is_never_weak() {
        assert!(!is_weak(&recommended(0)));
    }

    #[test]
    fn old_key_derivation_and_little_memory_are_weak() {
        let mut config = recommended(4);
        config.kdf_config = KdfConfig::Aes { rounds: 60_000_000 };
        assert!(is_weak(&config));
        config.kdf_config = KdfConfig::Argon2 {
            iterations: 50,
            memory: MIB,
            parallelism: 4,
            version: argon2::Version::Version13,
        };
        assert!(is_weak(&config));
    }

    #[test]
    fn rounds_fill_a_second_within_limits() {
        assert_eq!(rounds_for(Duration::from_millis(200)), 20);
        assert_eq!(rounds_for(Duration::from_secs(9)), LEAST_ROUNDS);
        assert_eq!(rounds_for(Duration::ZERO), MOST_ROUNDS);
    }
}
