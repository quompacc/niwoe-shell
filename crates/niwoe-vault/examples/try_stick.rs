//! Tries a real YubiKey: CHANGES ITS SECOND SLOT. Takes it only when that is
//! free and one key alone is plugged in. Then a database made for this is
//! opened and saved with it, by us and by KeePassXC. With `touch` it takes
//! the slot even when it is IN USE, for one that was tried before: it then
//! wants to be touched, two times, and at the end no more.
//! `cargo run -p niwoe-vault --example try_stick -- change-slot-2 [touch]`

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use niwoe_vault::stick::{self, Error, Secret, SetUp, Slot, Stick};
use niwoe_vault::{cipher, Unlock, Vault};

const PASSWORD: &str = "only a test";
const ROUNDS: usize = 10;

fn xc(args: &[&str], file: &Path, serial: u32) -> Result<String, String> {
    let mut child = Command::new("keepassxc-cli")
        .args(args)
        .args(["-q", "-y", &format!("2:{serial}")])
        .arg(file)
        .args(if args[0] == "add" {
            &["From KeePassXC"][..]
        } else {
            &[]
        })
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().unwrap();
    let _ = writeln!(stdin, "{PASSWORD}");
    drop(stdin);
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let said = |b: &[u8]| String::from_utf8_lossy(b).replace(&serial.to_string(), "…");
    match out.status.success() {
        true => Ok(said(&out.stdout)),
        false => Err(said(&out.stderr)),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("change-slot-2") {
        return Err("say change-slot-2: this changes the key".into());
    }
    let found = stick::find()?;
    let [one] = &found[..] else {
        return Err("exactly one key must be plugged in".into());
    };
    let touch = args.get(1).map(String::as_str) == Some("touch");
    if one.used[1] && !touch {
        return Err("its second slot is in use".into());
    }
    let secret = Secret::new().ok_or("no random numbers")?;
    let new = SetUp {
        serial: one.serial,
        slot: Slot::Slot2,
        touch: false,
        over: false,
    };
    if touch {
        return touched(new, &secret);
    }
    println!("set up, answers right: {}", stick::set_up(&new, &secret)?);
    let again = stick::set_up(&new, &secret);
    println!("not a second time: {}", matches!(again, Err(Error::Used)));
    let now = stick::find()?;
    println!("slots {:?}, answer {:?}", now[0].used, now[0].answers);

    let dir = std::env::temp_dir().join(format!("niwoe-try-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let done = databases(&dir, one.serial);
    std::fs::remove_dir_all(&dir)?;
    done?;

    Ok(())
}

/// How often it is asked until somebody touches it.
const PATIENCE: usize = 9;

fn touched(new: SetUp, secret: &Secret) -> Result<(), Box<dyn std::error::Error>> {
    let (touch, over) = (true, true);
    let asks = SetUp { touch, over, ..new };
    println!("touched when set up: {}", stick::set_up(&asks, secret)?);
    let dir = std::env::temp_dir().join(format!("niwoe-try-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let key = Stick::new(new.serial, new.slot);
    let with = Unlock {
        password: PASSWORD,
        key_file: None,
        stick: Some(&key),
    };
    for i in 1..=PATIENCE {
        let made = Vault::create(&dir.join(format!("{i}.kdbx")), &with, &dir, cipher::least());
        match made {
            Err(niwoe_vault::Error::Stick(Error::NotTouched)) => println!("{i}: not touched"),
            Err(e) => println!("{i}: {e}"),
            Ok(_) => {
                println!("{i}: touched, saved and opened");
                break;
            }
        }
    }
    std::fs::remove_dir_all(&dir)?;
    let calm = SetUp { over, ..new };
    println!("without touch again: {}", stick::set_up(&calm, secret)?);
    Ok(())
}

fn databases(dir: &Path, serial: u32) -> Result<(), Box<dyn std::error::Error>> {
    let file = dir.join("a.kdbx");
    let key = Stick::new(serial, Slot::Slot2);
    let with = Unlock {
        password: PASSWORD,
        key_file: None,
        stick: Some(&key),
    };
    let without = Unlock {
        stick: None,
        ..with
    };
    let kept = dir.join("kept");
    Vault::create(&file, &with, &kept, cipher::least())?;
    println!(
        "not without it: {}",
        Vault::open(&file, &without, &kept).is_err()
    );
    let start = Instant::now();
    for _ in 0..ROUNDS {
        Vault::open(&file, &with, &kept)?.save()?;
    }
    println!(
        "{ROUNDS} × opened and saved, {:?} each",
        start.elapsed() / ROUNDS as u32
    );
    println!("KeePassXC opens ours: {:?}", xc(&["ls"], &file, serial));
    println!("KeePassXC saves: {:?}", xc(&["add"], &file, serial));
    let vault = Vault::open(&file, &with, &kept)?;
    println!("we open its file, entries: {}", vault.db().num_entries());
    Ok(())
}
