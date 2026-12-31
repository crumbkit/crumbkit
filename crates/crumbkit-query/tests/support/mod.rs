//! The two filters of the shared case file, as a tool declares them.

use crumbkit_query::Fields;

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
}
