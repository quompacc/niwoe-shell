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
/// With much memory fewer do.
const FEWEST: u64 = 2;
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

/// The encryption chosen by hand. Everything on offer is safe; the usual
/// values are the recommended ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Manual {
    pub chacha20: bool,
    /// Argon2d instead of Argon2id.
    pub argon2d: bool,
    /// In MiB.
    pub memory: u64,
    pub lanes: u32,
    /// How long opening may take on this computer.
    pub seconds: u64,
}

impl Manual {
    pub const MEMORY: [u64; 5] = [64, 128, 256, 512, 1024];
    pub const LANES: [u32; 4] = [1, 2, 4, 8];
    pub const SECONDS: [u64; 4] = [1, 2, 3, 5];

    /// Measured, so this takes a moment.
    pub fn config(&self) -> DatabaseConfig {
        let memory = self.memory * MIB;
        let least = measure(memory, self.lanes, self.argon2d);
        let rounds = least.map_or(LEAST_ROUNDS, |t| rounds_in(t, self.seconds, FEWEST));
        let mut config = recommended(rounds);
        if self.chacha20 {
            config.outer_cipher_config = OuterCipherConfig::ChaCha20;
        }
        let version = argon2::Version::Version13;
        config.kdf_config = match self.argon2d {
            true => KdfConfig::Argon2 {
                iterations: rounds,
                memory,
                parallelism: self.lanes,
                version,
            },
            false => KdfConfig::Argon2id {
                iterations: rounds,
                memory,
                parallelism: self.lanes,
                version,
            },
        };
        config
    }
}

impl Default for Manual {
    fn default() -> Self {
        Manual {
            chacha20: false,
            argon2d: false,
            memory: MEMORY / MIB,
            lanes: LANES,
            seconds: TARGET.as_secs(),
        }
    }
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
    measure(MEMORY, LANES, false).map_or(LEAST_ROUNDS, rounds_for)
}

/// How long the least rounds take.
fn measure(memory: u64, lanes: u32, argon2d: bool) -> Option<Duration> {
    let config = argon2::Config {
        variant: match argon2d {
            true => argon2::Variant::Argon2d,
            false => argon2::Variant::Argon2id,
        },
        mem_cost: (memory / 1024) as u32,
        time_cost: LEAST_ROUNDS as u32,
        lanes,
        ..argon2::Config::default()
    };
    let start = Instant::now();
    argon2::hash_raw(b"measure", b"only to measure!", &config).ok()?;
    Some(start.elapsed())
}

fn rounds_for(least_took: Duration) -> u64 {
    rounds_in(least_took, TARGET.as_secs(), LEAST_ROUNDS)
}

fn rounds_in(least_took: Duration, seconds: u64, fewest: u64) -> u64 {
    let took = least_took.as_secs_f64().max(1e-6);
    let rounds = LEAST_ROUNDS as f64 * seconds as f64 / took;
    (rounds as u64).clamp(fewest, MOST_ROUNDS)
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

    #[test]
    fn nothing_chosen_by_hand_is_weak() {
        let most = Manual {
            chacha20: true,
            argon2d: true,
            lanes: 8,
            ..Manual::default()
        };
        for manual in [Manual::default(), most] {
            let config = manual.config();
            assert!(!is_weak(&config));
            assert_eq!(
                config.outer_cipher_config == OuterCipherConfig::ChaCha20,
                manual.chacha20
            );
        }
        let slow = Duration::from_secs(40);
        assert_eq!(rounds_in(slow, 1, FEWEST), FEWEST);
    }
}
