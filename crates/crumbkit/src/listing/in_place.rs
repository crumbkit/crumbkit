//! The text that crumbkit's own `commands list` prints in place of the
//! default text of its listing.

/// The text that the default text of a listing prints in place of its
/// header and rows, and the line that ends it on standard error, or none.
///
/// Only crumbkit's own `commands list` builds one, for its table of
/// groups. The JSON document never holds it, because the command builds
/// it only for a run that prints the default text.
//
// The struct is `pub` in a private module, so the sealed `Rows` trait can
// return it while no caller outside crumbkit can name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InPlace {
    /// The lines that print on standard output, each ended with a line
    /// feed.
    pub(crate) text: String,
    /// The line that prints on standard error after the text, without its
    /// line feed, or `None`.
    pub(crate) end: Option<String>,
}
