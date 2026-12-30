//! Files somebody broke, by chance or on purpose: they may not open, stop
//! the program or take for ever. Always the same ones, so a failure can be
//! looked at.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use niwoe_vault::{cipher, Unlock, Vault};

const PASSWORD: &str = "only a test";

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn place(name: &str) -> Place {
    let dir = std::env::temp_dir().join(format!("niwoe-broken-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Place(dir)
}

fn open(file: &Path) -> Result<Vault, niwoe_vault::Error> {
    let unlock = Unlock {
        password: PASSWORD,
        key_file: None,
        stick: None,
    };
    Vault::open(file, &unlock, &file.with_extension("kept"))
}

/// Enough chance for a test (xorshift).
struct Chance(u64);

impl Chance {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }
}

fn broken(whole: &[u8], chance: &mut Chance) -> Vec<u8> {
    let mut bytes = whole.to_vec();
    // Most of what is read before the key is proven stands at the start.
    let end = match chance.below(4) {
        0 => bytes.len(),
        _ => bytes.len().min(300),
    };
    for _ in 0..=chance.below(3) {
        if bytes.is_empty() {
            break;
        }
        let at = chance.below(end.min(bytes.len()));
        match chance.below(6) {
            0 => bytes[at] ^= 1 << chance.below(8),
            1 => bytes[at] = [0, 1, 0x7f, 0x80, 0xff][chance.below(5)],
            2 => bytes[at] = chance.below(256) as u8,
            3 => bytes.truncate(at.max(1)),
            4 => drop(bytes.remove(at)),
            _ => bytes.insert(at, chance.below(256) as u8),
        }
    }
    bytes
}

/// How many were tried, and the longest any of them took.
fn try_them(whole: &[u8], place: &Place, seed: u64, until: impl Fn(usize) -> bool) -> Duration {
    let mut chance = Chance(seed);
    let file = place.0.join(format!("{seed}.kdbx"));
    let mut longest = Duration::ZERO;
    let mut count = 0;
    while until(count) {
        let bytes = broken(whole, &mut chance);
        std::fs::write(&file, &bytes).unwrap();
        let start = Instant::now();
        let opened = open(&file);
        longest = longest.max(start.elapsed());
        if bytes != whole {
            // KDBX 4 proves every byte. Only the empty block at its end is
            // not missed by keepass; all before it is proven and whole.
            let cut = whole.starts_with(&bytes) && bytes.len() + 36 == whole.len();
            let same = bytes.starts_with(whole) || cut;
            assert!(opened.is_err() || same || whole[10] == 3);
        }
        count += 1;
    }
    println!("{count} files, the longest took {longest:?}");
    longest
}

fn sample(place: &Place) -> Vec<u8> {
    let file = place.0.join("whole.kdbx");
    let unlock = Unlock {
        password: PASSWORD,
        key_file: None,
        stick: None,
    };
    Vault::create(&file, &unlock, &place.0.join("kept"), cipher::least()).unwrap();
    std::fs::read(&file).unwrap()
}

#[test]
fn a_broken_file_never_opens_and_never_stops_the_program() {
    let place = place("some");
    let whole = sample(&place);
    try_them(&whole, &place, 7, |n| n < 400);
}

/// `NIWOE_VAULT_OLD=<a KDBX 3.1 file with that password>` adds one of those.
#[test]
#[ignore = "takes most of a minute, best with --release"]
fn a_lot_of_broken_files() {
    let place = place("many");
    let mut samples = vec![sample(&place)];
    if let Some(old) = std::env::var_os("NIWOE_VAULT_OLD") {
        samples.push(std::fs::read(old).unwrap());
    }
    let end = Instant::now() + Duration::from_secs(40);
    std::thread::scope(|scope| {
        for seed in 1..=8 {
            let (whole, place) = (&samples[seed % samples.len()], &place);
            scope.spawn(move || try_them(whole, place, seed as u64, |_| Instant::now() < end));
        }
    });
}
