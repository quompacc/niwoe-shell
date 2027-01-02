//! How bright the built-in screen is, read and set with `brightnessctl`.
//!
//! The keys and the settings both go through here. It is always the tool
//! that picks the device, so that both mean the same one where there are
//! two graphics cards. `niwoe-ctl` changes it by itself: the keys have to
//! work at the login too, where no shell runs.

use std::process::{Command, Stdio};

/// Nobody finds the way back from a black screen.
const DARKEST: u8 = 5;

/// The device's own steps; some have thousands, some have seven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Level {
    now: u32,
    most: u32,
}

impl Level {
    /// The tool's line `name,backlight,600,50%,1200`.
    fn parse(output: &str) -> Option<Self> {
        let mut fields = output.lines().next()?.split(',').skip(2);
        let now = fields.next()?.parse().ok()?;
        let most = fields.nth(1)?.trim().parse().ok()?;
        (most > 0 && now <= most).then_some(Self { now, most })
    }

    fn share(self, percent: u8) -> u32 {
        let share = f64::from(self.most) * f64::from(percent.min(100)) / 100.0;
        share.round() as u32
    }

    fn darkest(self) -> u32 {
        self.share(DARKEST).max(1)
    }

    fn percent(self) -> u8 {
        (f64::from(self.now) * 100.0 / f64::from(self.most)).round() as u8
    }

    fn at(self, percent: u8) -> u32 {
        self.share(percent).max(self.darkest())
    }

    /// One step on: always at least one of the device's own.
    fn stepped(self, step: Step) -> u32 {
        match step {
            Step::Up(by) => (self.now + self.share(by).max(1)).min(self.most),
            // What is darker already does not get brighter by this.
            Step::Down(by) => {
                let down = self.now.saturating_sub(self.share(by).max(1));
                down.max(self.darkest().min(self.now))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Up(u8),
    Down(u8),
}

fn tool(args: &[&str]) -> Option<Level> {
    let output = Command::new("brightnessctl")
        .args(["--machine-readable", "--class=backlight"])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    output.status.success().then(|| Level::parse(&text))?
}

fn set_raw(value: u32) -> Option<u8> {
    tool(&["set", &value.to_string()]).map(Level::percent)
}

/// In percent; `None` without a screen whose light can be set.
pub fn read() -> Option<u8> {
    tool(&[]).map(Level::percent)
}

/// Set it and tell what it is now.
pub fn set(percent: u8) -> Option<u8> {
    set_raw(tool(&[])?.at(percent))
}

pub fn step(step: Step) -> Option<u8> {
    set_raw(tool(&[])?.stepped(step))
}

/// What a person may choose; less is not offered.
pub fn allowed(percent: u8) -> u8 {
    percent.clamp(DARKEST, 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tools_line_is_read() {
        let level = Level::parse("intel_backlight,backlight,600,50%,1200\n");
        let expected = Level {
            now: 600,
            most: 1200,
        };
        assert_eq!(level, Some(expected));
        assert_eq!(expected.percent(), 50);
        for bad in ["", "a,backlight,1", "a,backlight,x,1%,9", "a,b,0,0%,0"] {
            assert_eq!(Level::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn it_never_goes_black() {
        for most in [1, 7, 15, 255, 1200, 96_000] {
            let mut level = Level { now: most, most };
            assert!(level.at(0) >= 1);
            for _ in 0..40 {
                level.now = level.stepped(Step::Down(10));
            }
            assert_eq!(level.now, level.darkest(), "{most}");
            assert!(level.now >= 1);
        }
    }

    #[test]
    fn every_press_moves_even_a_coarse_light() {
        for most in [7, 15, 255, 1200] {
            let mut level = Level { now: 1, most };
            while level.now < most {
                let next = level.stepped(Step::Up(10));
                assert!(next > level.now && next <= most);
                level.now = next;
            }
            assert_eq!(level.percent(), 100);
        }
    }

    #[test]
    fn darker_never_makes_a_very_dark_screen_brighter() {
        let level = Level { now: 3, most: 1200 };
        assert_eq!(level.stepped(Step::Down(10)), 3);
    }
}
