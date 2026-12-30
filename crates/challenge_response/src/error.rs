use std::{fmt, io};

#[derive(Debug)]
pub enum ChallengeResponseError {
    /// The key is not plugged in.
    DeviceNotFound,
    /// This user may not use it, or another program does.
    Busy(io::Error),
    /// Nobody touched it in time.
    NotTouched,
    /// The slot holds nothing that answers.
    NoAnswer,
    /// It answered with something broken, or was pulled out.
    Broken,
    /// The question does not fit.
    TooLong,
    Io(io::Error),
}

impl fmt::Display for ChallengeResponseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceNotFound => f.write_str("no such key is plugged in"),
            Self::Busy(e) => write!(f, "the key cannot be used: {e}"),
            Self::NotTouched => f.write_str("the key was not touched in time"),
            Self::NoAnswer => f.write_str("this slot of the key does not answer"),
            Self::Broken => f.write_str("the key's answer was broken off"),
            Self::TooLong => f.write_str("the question is too long"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ChallengeResponseError {}

impl From<io::Error> for ChallengeResponseError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
