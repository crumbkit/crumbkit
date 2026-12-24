//! `#[derive(Failure)]` with `crate = ::crumbkit_codes`, as a library that
//! depends on crumbkit-codes and not on crumbkit writes it (ADR-0284).

use std::fmt;

use crumbkit_codes::{Call, Code, Failure, Field, FieldValue, Recovery, Spelling};

const NOT_FOUND: Code<'static> = Code::from_spelling("store::books::not_found");
const LOCKED: Code<'static> = Code::from_spelling("store::files::locked");

/// A library's failure.
#[derive(Debug, crumbkit_derive::Failure)]
#[failure(crate = ::crumbkit_codes)]
enum StoreError {
    #[failure(
        code = NOT_FOUND,
        recovery = Recovery::Run(Call::new(&["books", "list"])),
        field(book = *id),
    )]
    NotFound { id: u32 },
    #[failure(code = LOCKED, hint = "close the other {program} first")]
    Locked { program: String },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the store failed")
    }
}

impl std::error::Error for StoreError {}

#[test]
fn a_library_derives_failure_through_crumbkit_codes_and_reads_its_code_and_recovery() {
    let failure = StoreError::NotFound { id: 7 };

    assert_eq!(
        Spelling::COLONS.spell(failure.code()),
        "store::books::not_found"
    );
    assert_eq!(
        failure.recovery(),
        Recovery::Run(Call::new(&["books", "list"]))
    );
    assert_eq!(
        failure.fields(),
        vec![Field::new("book", FieldValue::from(7_u32))]
    );
}

#[test]
fn a_library_failure_lists_its_codes_and_formats_its_hint() {
    let failure = StoreError::Locked {
        program: "editor".to_owned(),
    };

    assert_eq!(StoreError::CODES, &[NOT_FOUND, LOCKED]);
    assert_eq!(
        failure.recovery(),
        Recovery::hint("close the other editor first")
    );
}

#[test]
fn a_library_failure_converts_into_an_error() {
    let error: crumbkit_codes::Error = StoreError::NotFound { id: 7 }.into();

    assert_eq!(error.failure().code(), NOT_FOUND);
}
