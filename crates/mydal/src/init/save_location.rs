use std::fmt;

/// Target directory scope for saving a generated storage configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLocation {
    Project,
    Global,
}

impl fmt::Display for SaveLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Project => f.write_str("Current project directory"),
            Self::Global => f.write_str("Global config directory (~/.config/mydal)"),
        }
    }
}
