use super::*;
use crate::talk::Report;

const NUMBER: u32 = 0x0102_0304;

/// A key with a memory: it checks what it is sent as a real one does.
struct Fake {
    frame: Vec<u8>,
    out: Vec<Report>,
    used: u8,
    count: u8,
    version: [u8; 3],
    /// A code protects its slots.
    protected: bool,
    /// So many reports it is busy with storing.
    busy: usize,
    stored: Vec<(u8, Vec<u8>)>,
}

fn fake(used: u8) -> Fake {
    Fake {
        frame: vec![0; 70],
        out: Vec::new(),
        used,
        count: 3,
        version: [5, 7, 4],
        protected: false,
        busy: 0,
        stored: Vec::new(),
    }
}

impl Fake {
    fn take(&mut self) {
        let frame = std::mem::replace(&mut self.frame, vec![0; 70]);
        let sum = checksum(&frame[..64]).to_le_bytes();
        assert_eq!(frame[65..67], sum);
        match frame[64] {
            0x10 => {
                let mut said = NUMBER.to_be_bytes().to_vec();
                said.extend((!checksum(&said)).to_le_bytes());
                said.resize(7, 0);
                let mut report = [0x40; 8];
                report[..7].copy_from_slice(&said);
                self.out.push(report);
            }
            command @ (1 | 3) => {
                self.busy = 3;
                // The settings with their own checksum, then no code.
                assert_eq!(checksum(&frame[..52]), 0xf0b8);
                assert_eq!(frame[52..64], [0; 12]);
                if !self.protected {
                    self.used |= if command == 1 { 1 } else { 2 };
                    self.count = self.count.wrapping_add(1);
                    self.stored.push((command, frame[..52].to_vec()));
                }
            }
            other => panic!("command {other}"),
        }
    }
}

impl Reports for Fake {
    fn read(&mut self) -> Result<Report> {
        if let Some(report) = self.out.pop() {
            return Ok(report);
        }
        let [a, b, c] = self.version;
        let busy = self.busy > 0;
        self.busy = self.busy.saturating_sub(1);
        let state = if busy { 0x80 } else { 0 };
        Ok([0, a, b, c, self.count, self.used, 0, state])
    }

    fn write(&mut self, report: &Report) -> Result<()> {
        if report[7] == 0x8f {
            return Ok(());
        }
        let part = usize::from(report[7] & 0x1f);
        self.frame[part * 7..part * 7 + 7].copy_from_slice(&report[..7]);
        if part == 9 {
            self.take();
        }
        Ok(())
    }
}

const SECRET_OF_TEST: [u8; 20] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
];

fn wanted(slot: Slot) -> SetUp<'static> {
    SetUp {
        slot,
        secret: &SECRET_OF_TEST,
        touch: false,
        over: false,
    }
}

#[test]
fn a_secret_is_stored_where_the_key_expects_it() {
    let mut key = fake(1);
    write(&mut key, NUMBER, &wanted(Slot::Slot2)).unwrap();
    let [(command, s)] = &key.stored[..] else {
        panic!()
    };
    assert_eq!(*command, 3);
    assert_eq!(s[22..38], SECRET_OF_TEST[..16]);
    assert_eq!(s[16..22], [17, 18, 19, 20, 0, 0]);
    // No code of its own, nothing typed, the flags, two empty bytes.
    assert_eq!(s[..16], [0; 16]);
    assert_eq!(s[38..50], [0, 0, 0, 0, 0, 0, 0, 0x24, 0x40, 0x26, 0, 0]);

    let mut key = fake(0);
    let new = SetUp {
        touch: true,
        ..wanted(Slot::Slot1)
    };
    write(&mut key, NUMBER, &new).unwrap();
    assert_eq!((key.stored[0].0, key.stored[0].1[47]), (1, 0x2e));
}

#[test]
fn what_is_in_a_slot_stays_unless_it_shall_go() {
    let mut key = fake(3);
    let said = write(&mut key, NUMBER, &wanted(Slot::Slot2));
    assert!(matches!(said, Err(Error::Used)));
    assert!(key.stored.is_empty());
    let new = SetUp {
        over: true,
        ..wanted(Slot::Slot2)
    };
    write(&mut key, NUMBER, &new).unwrap();
    assert_eq!(key.stored.len(), 1);
}

#[test]
fn another_key_is_left_alone() {
    let mut key = fake(0);
    let said = write(&mut key, NUMBER + 1, &wanted(Slot::Slot2));
    assert!(matches!(said, Err(Error::DeviceNotFound)));
    assert!(key.stored.is_empty());
}

#[test]
fn a_key_that_refuses_or_is_too_old_is_told() {
    let mut key = fake(3);
    key.protected = true;
    let new = SetUp {
        over: true,
        ..wanted(Slot::Slot1)
    };
    let said = write(&mut key, NUMBER, &new);
    assert!(matches!(said, Err(Error::Refused)));
    let mut key = fake(0);
    key.version = [2, 1, 9];
    let said = write(&mut key, NUMBER, &wanted(Slot::Slot2));
    assert!(matches!(said, Err(Error::TooOld)));
    assert!(key.stored.is_empty());
}

#[test]
fn its_count_may_start_over() {
    let mut key = fake(1);
    key.count = 255;
    write(&mut key, NUMBER, &wanted(Slot::Slot2)).unwrap();
    assert_eq!(key.count, 0);
}
