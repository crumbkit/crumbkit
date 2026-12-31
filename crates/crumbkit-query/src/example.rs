//! The two filters of the shared case file, as a tool declares them, for
//! the crate's own tests.

use crate::Fields;

/// `type:` and `from:`, the filters that the case file uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Field {
    Type,
    From,
}

impl Fields for Field {
    const ALL: &'static [Self] = &[Self::Type, Self::From];

    fn name(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::From => "from",
        }
    }

    fn needs(self) -> Option<&'static str> {
        match self {
            Self::Type => Some("a kind of share, such as type:markdown"),
            Self::From => None,
        }
    }
}
