//! Reads what a leaf keeps of a row type's `PROBLEM`, `WARNING`, `LINE` and
//! `CHILDREN`, without the functions that need a row.

use crate::{Children, Line, Problem, Warning};

/// Returns the field that `problem` names with [`Problem::field`].
pub(super) const fn problem_field<R: ?Sized>(problem: Option<Problem<R>>) -> Option<&'static str> {
    match problem {
        Some(problem) => problem.get_field(),
        None => None,
    }
}

/// Returns the column of `problem`.
pub(super) const fn problem_column<R: ?Sized>(problem: Option<Problem<R>>) -> Option<&'static str> {
    match problem {
        Some(problem) => Some(problem.get_column()),
        None => None,
    }
}

/// Returns the field that `warning` names with [`Warning::field`].
pub(super) const fn warning_field<R: ?Sized>(warning: Option<Warning<R>>) -> Option<&'static str> {
    match warning {
        Some(warning) => warning.get_field(),
        None => None,
    }
}

/// Returns the column of `warning`.
pub(super) const fn warning_column<R: ?Sized>(warning: Option<Warning<R>>) -> Option<&'static str> {
    match warning {
        Some(warning) => Some(warning.get_column()),
        None => None,
    }
}

/// Returns the form of `line`.
pub(super) const fn line_form<R: ?Sized>(line: Option<Line<R>>) -> Option<&'static str> {
    match line {
        Some(line) => Some(line.get_form()),
        None => None,
    }
}

/// Returns `children` without its functions.
pub(super) const fn untyped_children<R: ?Sized>(
    children: Option<Children<R>>,
) -> Option<Children<()>> {
    match children {
        Some(children) => Some(children.untyped()),
        None => None,
    }
}
