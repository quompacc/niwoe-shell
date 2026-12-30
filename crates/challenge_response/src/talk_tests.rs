use super::*;

/// A key made up: it takes a frame and gives its answer in parts.
#[derive(Default)]
struct Fake {
    frame: Vec<u8>,
    /// What it answers, with the checksum.
    answer: Vec<u8>,
    next: usize,
    asked: bool,
    /// So many reports it is busy, and then waits for a finger.
    busy: usize,
    touch: usize,
    /// Nobody touches it: it gives up.
    ignored: bool,
    stopped: usize,
    saw_touch: bool,
}

fn with_sum(answer: &[u8]) -> Vec<u8> {
    let sum = !checksum(answer);
    [answer, &sum.to_le_bytes()].concat()
}

impl Reports for Fake {
    fn read(&mut self) -> Result<Report> {
        let mut report = [0, 5, 7, 4, 3, 3, 0, 0];
        if !self.asked {
            return Ok(report);
        }
        if self.busy > 0 {
            self.busy -= 1;
        } else if self.touch > 0 {
            self.touch -= 1;
            report[7] = TOUCH;
        } else if !self.ignored && self.next * 7 < self.answer.len() {
            report = [0; 8];
            let part = self.answer.chunks(7).nth(self.next).unwrap();
            report[..part.len()].copy_from_slice(part);
            report[7] = ANSWER | self.next as u8;
            self.next += 1;
        }
        Ok(report)
    }

    fn write(&mut self, report: &Report) -> Result<()> {
        if *report == STOP {
            self.stopped += 1;
            return Ok(());
        }
        assert_ne!(report[7] & WRITING, 0);
        let part = usize::from(report[7] & PART);
        self.frame.resize(FRAME, 0);
        self.frame[part * 7..part * 7 + 7].copy_from_slice(&report[..7]);
        self.asked = part == FRAME / 7 - 1;
        Ok(())
    }
}

fn fake(answer: &[u8]) -> Fake {
    Fake {
        answer: with_sum(answer),
        ..Fake::default()
    }
}

#[test]
fn a_question_arrives_whole_and_its_answer_too() {
    let answer: Vec<u8> = (100..120).collect();
    let mut key = fake(&answer);
    // Zeros in the middle: parts that are left out.
    let mut question = [0u8; 32];
    question[31] = 9;
    let padded = padded(&question).unwrap();
    let touch = AtomicBool::new(false);
    let got = ask(&mut key, Command::Hmac2, &padded[..], 20, &touch).unwrap();
    assert_eq!(*got, answer);
    assert_eq!(key.frame[..32], question);
    assert_eq!(key.frame[32..64], [32; 32], "padded as KeePassXC does");
    assert_eq!(key.frame[64], 0x38);
    assert_eq!(checksum(&key.frame[..64]).to_le_bytes(), key.frame[65..67]);
    assert_eq!(key.stopped, 1);
}

#[test]
fn the_checksum_is_the_one_of_the_keys() {
    // CRC-16/X-25 without the turn at the end; its check value is 0x906e.
    assert_eq!(!checksum(b"123456789"), 0x906e);
    assert_eq!(checksum(&with_sum(b"123456789")), WHOLE);
}

#[test]
fn it_waits_for_a_finger() {
    let mut key = fake(&[7; 20]);
    (key.busy, key.touch) = (3, 20);
    let touch = AtomicBool::new(false);
    assert_eq!(
        *ask(&mut key, Command::Hmac1, &[1], 20, &touch).unwrap(),
        [7; 20]
    );
    assert!(!touch.load(Ordering::Relaxed), "over");
}

#[test]
fn others_see_that_it_waits() {
    struct Seen<'a>(Fake, &'a AtomicBool);
    impl Reports for Seen<'_> {
        fn read(&mut self) -> Result<Report> {
            self.0.saw_touch |= self.1.load(Ordering::Relaxed);
            self.0.read()
        }
        fn write(&mut self, report: &Report) -> Result<()> {
            self.0.write(report)
        }
    }
    let touch = AtomicBool::new(false);
    let mut key = Seen(fake(&[7; 20]), &touch);
    key.0.touch = 3;
    ask(&mut key, Command::Hmac1, &[1], 20, &touch).unwrap();
    assert!(key.0.saw_touch);
}

#[test]
fn what_goes_wrong_is_told_apart() {
    let touch = AtomicBool::new(false);
    let mut key = fake(&[7; 20]);
    (key.touch, key.ignored) = (3, true);
    let said = ask(&mut key, Command::Hmac1, &[1], 20, &touch);
    assert!(matches!(said, Err(Error::NotTouched)));
    assert_eq!(key.stopped, 1, "not left blinking");
    assert!(!touch.load(Ordering::Relaxed));

    let mut key = fake(&[]);
    key.ignored = true;
    let said = ask(&mut key, Command::Hmac1, &[1], 20, &touch);
    assert!(matches!(said, Err(Error::NoAnswer)));

    let mut key = fake(&[7; 20]);
    key.answer[4] ^= 1;
    let said = ask(&mut key, Command::Hmac1, &[1], 20, &touch);
    assert!(matches!(said, Err(Error::Broken)));

    let mut key = fake(&[7; 20]);
    key.answer.truncate(9);
    let said = ask(&mut key, Command::Hmac1, &[1], 20, &touch);
    assert!(matches!(said, Err(Error::Broken)));

    let said = ask(&mut fake(&[7; 20]), Command::Hmac1, &[1; 65], 20, &touch);
    assert!(matches!(said, Err(Error::TooLong)));
    assert!(matches!(padded(&[1; 65]), Err(Error::TooLong)));
}

#[test]
fn slots_are_read_from_the_status() {
    let mut key = Fake::default();
    let slots = Status::read(&mut key).unwrap().slots();
    assert_eq!((slots.version, slots.used), ((5, 7, 4), [true, true]));
    let empty = Status([0, 5, 7, 4, 0, 4, 0, 0]).slots();
    assert_eq!(empty.used, [false, false], "bits of the touch do not count");
}

#[test]
fn a_slot_that_answers_is_found_without_a_finger() {
    let mut key = fake(&[7; 20]);
    key.busy = 2;
    assert!(answers(&mut key, Command::Hmac2).unwrap());
    let mut key = fake(&[7; 20]);
    (key.touch, key.ignored) = (1000, true);
    assert!(answers(&mut key, Command::Hmac2).unwrap());
    assert_eq!(key.stopped, 1, "not left blinking");
    let mut key = fake(&[]);
    key.ignored = true;
    assert!(!answers(&mut key, Command::Hmac1).unwrap());
    assert_eq!(key.stopped, 1);
}
