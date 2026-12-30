//! The crumbkit releases whose behaviour the lists section describes, and
//! the check that a tool's crumbkit is one of them (ADR-0319).

use crate::error::SkillError;

/// The oldest crumbkit release whose `commands list` and `schemas list`
/// print what the lists section says by default. A change to the wording
/// in `render::lists`, or to `crumbkit::TEXT_ROWS`, moves this to the first
/// release that behaves as the new wording says, and the test
/// `the_lists_wording_belongs_to_its_oldest_release` holds the two
/// together.
pub(crate) const LISTS_OLDEST: &str = "0.10.0";

/// This cargo-crumbkit's own release, which is the release of the crumbkit
/// it is built with, and the newest whose behaviour the lists section can
/// describe.
pub(super) const LISTS_NEWEST: &str = env!("CARGO_PKG_VERSION");

/// Checks that the lists section's wording describes `found`, the crumbkit
/// release that the tool depends on: it is no older than `oldest` and no
/// newer than `newest`.
///
/// # Errors
///
/// Returns [`SkillError::VersionSkew`] when `found` is outside the range or
/// is no release number.
pub(super) fn described(
    found: &str,
    oldest: &'static str,
    newest: &'static str,
) -> Result<(), SkillError> {
    let inside = match (release(found), release(oldest), release(newest)) {
        (Some(found), Some(oldest), Some(newest)) => oldest <= found && found <= newest,
        _ => false,
    };
    if inside {
        Ok(())
    } else {
        Err(SkillError::VersionSkew {
            found: found.to_owned(),
            oldest,
            newest,
        })
    }
}

/// Returns the major, minor and patch numbers of `version`, such as
/// `0.10.0`, or `None` when it does not start with three numbers.
//
// RUST-10: a pre-release or build suffix, such as `-rc.1` in
// `0.11.0-rc.1`, is ignored, so a pre-release counts as its release. The
// semver crate would order pre-releases; the guard needs only whole
// releases, because crumbkit publishes no pre-releases.
pub(super) fn release(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut numbers = core.split('.').map(|part| part.parse::<u64>().ok());
    let triple = (numbers.next()??, numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(triple)
}
