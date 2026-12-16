use std::fmt;

/// Why something did not reach mettr. Never holds an event, an address or
/// the key, so it can go to a log as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// There is no secret key, or mettr is turned off.
    Off,
    /// mettr could not be reached in time on this path.
    Unreachable(&'static str),
    /// mettr answered with this status on this path.
    Refused(u16, &'static str),
    /// Too many wait already behind a slow batch: one was dropped.
    Full,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off => f.write_str("mettr is off: no secret key, or METTR_ENABLED is false"),
            Self::Unreachable(path) => write!(f, "mettr could not be reached on {path}"),
            Self::Refused(status, path) => write!(f, "mettr answered {status} on {path}"),
            Self::Full => f.write_str("too many events wait for mettr: one was dropped"),
        }
    }
}

impl std::error::Error for Error {}
