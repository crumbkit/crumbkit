//! The failure model: the `Failure` trait, its `Recovery`, and `Error`, which
//! holds any failure.

use std::fmt;

use crate::{Call, Code, Field, Program};

#[cfg(test)]
mod tests;

/// The reason of the `Recovery::None` of an unclassified failure that gives
/// no advice of its own, which `Recovery::no_advice` builds.
pub const NO_ADVICE: &str = "the error gives no advice";

/// The code of a failure that the tool did not classify: an error passed to
/// [`Error::unclassified`], and a `miette::Report` converted into an
/// [`Error`] under the `miette` feature. crumbkit lists it among its own
/// codes as `crumbkit::codes::REPORT_UNCHECKED`.
pub const REPORT_UNCHECKED: Code<'static> = Code::from_spelling("crumbkit::report::unchecked");

/// An error that a command reports to its caller with a stable code and a
/// next step.
///
/// A tool implements it beside `std::error::Error` for each of its error
/// types. `crumbkit::finish` prints the error's `Display` as the
/// failure's message, each error in its `source()` chain as a cause, the
/// recovery, the code in the tool's [`Spelling`](crate::Spelling), and the
/// url when there is one.
///
/// ```
/// use std::fmt;
///
/// use crumbkit_codes::{Call, Code, Failure, Recovery};
///
/// const NOT_FOUND: Code<'static> = Code::from_spelling("shelf::books::not_found");
///
/// #[derive(Debug)]
/// struct NoSuchBook(u32);
///
/// impl fmt::Display for NoSuchBook {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "the catalogue has no book {}", self.0)
///     }
/// }
///
/// impl std::error::Error for NoSuchBook {}
///
/// impl Failure for NoSuchBook {
///     fn code(&self) -> Code<'_> {
///         NOT_FOUND
///     }
///
///     fn recovery(&self) -> Recovery {
///         Recovery::Run(Call::new(&["books", "list"]))
///     }
/// }
/// ```
///
/// crumbkit reads only the failure that a handler returns. It cannot find a
/// `Failure` in the `source()` chain, because `source()` returns a
/// `&dyn std::error::Error`. A type that wraps a failure to add context
/// therefore implements `Failure` itself and returns the code and the
/// repairs of the failure it wraps:
///
/// ```
/// # use std::fmt;
/// # use crumbkit_codes::{Call, Code, Failure, Field, Recovery};
/// # const NOT_FOUND: Code<'static> = Code::from_spelling("shelf::books::not_found");
/// # #[derive(Debug)]
/// # struct NoSuchBook(u32);
/// # impl fmt::Display for NoSuchBook {
/// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
/// #         write!(f, "the catalogue has no book {}", self.0)
/// #     }
/// # }
/// # impl std::error::Error for NoSuchBook {}
/// # impl Failure for NoSuchBook {
/// #     fn code(&self) -> Code<'_> { NOT_FOUND }
/// #     fn recovery(&self) -> Recovery { Recovery::Run(Call::new(&["books", "list"])) }
/// # }
/// /// A failure to read a reading list, caused by the book it names.
/// #[derive(Debug)]
/// struct ReadingList {
///     name: String,
///     book: NoSuchBook,
/// }
///
/// impl fmt::Display for ReadingList {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "cannot read the reading list {}", self.name)
///     }
/// }
///
/// impl std::error::Error for ReadingList {
///     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
///         Some(&self.book)
///     }
/// }
///
/// impl Failure for ReadingList {
///     fn code(&self) -> Code<'_> {
///         self.book.code()
///     }
///
///     fn causes(&self) -> Vec<String> {
///         self.book.causes()
///     }
///
///     fn recovery(&self) -> Recovery {
///         self.book.recovery()
///     }
///
///     fn alternatives(&self) -> Vec<Recovery> {
///         self.book.alternatives()
///     }
///
///     fn fields(&self) -> Vec<Field<'_>> {
///         self.book.fields()
///     }
///
///     fn url(&self) -> Option<&str> {
///         self.book.url()
///     }
///
///     fn sentence(&self) -> Option<&'static str> {
///         self.book.sentence()
///     }
/// }
///
/// let failure = ReadingList { name: "summer".to_owned(), book: NoSuchBook(7) };
/// assert_eq!(failure.recovery(), Recovery::Run(Call::new(&["books", "list"])));
/// ```
///
/// With the `derive` feature, `#[derive(Failure)]` writes these impls from
/// attributes. `#[failure(forward = book)]` on `ReadingList` writes the
/// forwarding impl above, and `#[failure(forward)]` on an enum variant
/// forwards to the failure that the variant wraps.
pub trait Failure: std::error::Error {
    /// Returns the failure's code. Each error type lists the codes it
    /// returns in a `CODES` constant, which the tool's test passes to
    /// crumbkit-test's `check_twins` and `check_recoveries`. A code from
    /// [`Code::runtime`], which the tool learns only at run time, is in no such
    /// list.
    ///
    /// The code is returned by value. A declared failure returns its
    /// constant, and a failure that holds a [`CodeBuf`](crate::CodeBuf)
    /// returns a code that borrows from it. A caller that keeps the code
    /// after the failure is gone stores [`Code::to_buf`].
    fn code(&self) -> Code<'_>;

    /// Returns the reasons the failure lists side by side, in order, one
    /// sentence each, such as one finding for each invalid item. The default
    /// is an empty list, which does not allocate.
    ///
    /// `crumbkit::finish` prints one `cause:` line for each listed cause,
    /// after the `cause:` lines of the `source()` chain, and writes the list
    /// under `causes` in JSON, after `cause`. `cause` keeps the joined
    /// `source()` chain, which says that each error caused the one before it.
    /// A tool whose reasons do not cause one another lists them here and does
    /// not build a chain of error sources. A reason that has its own labels
    /// belongs in a miette `related` diagnostic, and a reason that is a value
    /// belongs in [`Failure::fields`].
    ///
    /// ```
    /// # use std::fmt;
    /// # use crumbkit_codes::{Call, Code, Failure, Recovery};
    /// # const INVALID: Code<'static> = Code::from_spelling("tool::flows::invalid");
    /// # #[derive(Debug)]
    /// # struct InvalidFlows(Vec<String>);
    /// # impl fmt::Display for InvalidFlows {
    /// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    /// #         write!(f, "cannot publish {} flows", self.0.len())
    /// #     }
    /// # }
    /// # impl std::error::Error for InvalidFlows {}
    /// impl Failure for InvalidFlows {
    ///     fn code(&self) -> Code<'_> {
    ///         INVALID
    ///     }
    ///
    ///     fn recovery(&self) -> Recovery {
    ///         Recovery::Run(Call::new(&["check"]))
    ///     }
    ///
    ///     fn causes(&self) -> Vec<String> {
    ///         self.0.clone()
    ///     }
    /// }
    /// ```
    fn causes(&self) -> Vec<String> {
        Vec::new()
    }

    /// Returns what the caller can do next, the preferred repair.
    fn recovery(&self) -> Recovery;

    /// Returns other repairs that the caller can try when the preferred one
    /// does not suit, such as setting a token variable instead of logging
    /// in, in order of preference. The default is an empty list, which does
    /// not allocate.
    ///
    /// `crumbkit::finish` prints each alternative on its own `help:` line
    /// after the recovery's, and under `alternatives` in JSON. It leaves out
    /// an alternative that offers no step: a `Recovery::Run` or
    /// `Recovery::Terminal` whose call does not resolve, a `Recovery::After`
    /// whose `then` call does not resolve, and a `Recovery::None`. When the
    /// recovery itself offers no step, the first alternative that offers one
    /// prints in its place.
    ///
    /// ```
    /// # use std::fmt;
    /// # use crumbkit_codes::{Call, Code, Failure, Recovery};
    /// # const NO_LOGIN: Code<'static> = Code::from_spelling("shelf::auth::no_login");
    /// # #[derive(Debug)]
    /// # struct NoLogin;
    /// # impl fmt::Display for NoLogin {
    /// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("not logged in") }
    /// # }
    /// # impl std::error::Error for NoLogin {}
    /// impl Failure for NoLogin {
    ///     fn code(&self) -> Code<'_> {
    ///         NO_LOGIN
    ///     }
    ///
    ///     fn recovery(&self) -> Recovery {
    ///         Recovery::Run(Call::new(&["login"]))
    ///     }
    ///
    ///     fn alternatives(&self) -> Vec<Recovery> {
    ///         vec![Recovery::Hint("set SHELF_TOKEN to an access token".to_owned())]
    ///     }
    /// }
    /// ```
    fn alternatives(&self) -> Vec<Recovery> {
        Vec::new()
    }

    /// Returns the values at fault under names, such as the id of a book
    /// that the catalogue does not hold, so an agent can read a value
    /// without parsing the message. The default is an empty list, which does
    /// not allocate.
    ///
    /// `crumbkit::finish` prints the fields under `fields` in JSON, in
    /// order, and prints nothing more in text, because the message already
    /// describes each value for a person. A value can be a list, an object or
    /// null as well as text, an integer or a boolean
    /// ([`FieldValue`](crate::FieldValue)). A name is one or more lowercase
    /// ASCII letters, digits and underscores. `finish` leaves out a field
    /// whose name breaks that rule or repeats an earlier name, and an
    /// object's entry whose key repeats an earlier key of that object. In a debug build, such as a test's, it also writes a
    /// `warning:` line that names the field on standard error.
    ///
    /// ```
    /// # use std::fmt;
    /// # use crumbkit_codes::{Call, Code, Failure, Field, Recovery};
    /// # const NOT_FOUND: Code<'static> = Code::from_spelling("shelf::books::not_found");
    /// # #[derive(Debug)]
    /// # struct NoSuchBook(u32);
    /// # impl fmt::Display for NoSuchBook {
    /// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    /// #         write!(f, "the catalogue has no book {}", self.0)
    /// #     }
    /// # }
    /// # impl std::error::Error for NoSuchBook {}
    /// impl Failure for NoSuchBook {
    ///     fn code(&self) -> Code<'_> {
    ///         NOT_FOUND
    ///     }
    ///
    ///     fn recovery(&self) -> Recovery {
    ///         Recovery::Run(Call::new(&["books", "list"]))
    ///     }
    ///
    ///     fn fields(&self) -> Vec<Field<'_>> {
    ///         vec![Field::new("book", self.0)]
    ///     }
    /// }
    /// ```
    fn fields(&self) -> Vec<Field<'_>> {
        Vec::new()
    }

    /// Returns a page that explains the failure, or `None`, the default,
    /// when there is none.
    fn url(&self) -> Option<&str> {
        None
    }

    /// Returns a fixed sentence that a person reviewed, which is safe to show
    /// to anyone, or `None`, the default, for a failure that has none.
    ///
    /// The sentence is static text, so it holds no value from the run. A tool
    /// that wants the build to fail when a coded failure has no sentence
    /// derives `Failure` with `#[failure(reviewed)]` on the enum, which
    /// requires `sentence = "..."` on each variant that does not `forward`. A
    /// failure written by hand and a code from [`Code::runtime`] are not
    /// checked.
    ///
    /// `crumbkit::finish` prints the sentence under `sentence` in JSON and
    /// leaves it out of the text form, which prints `Display`.
    fn sentence(&self) -> Option<&'static str> {
        None
    }

    /// Returns the failure as a `miette::Diagnostic` whose labels point into
    /// a source, such as a settings file, or `None`, the default. The method
    /// exists only with the `miette` feature, which crumbkit's own
    /// `miette` feature turns on.
    ///
    /// A failure type that also implements `miette::Diagnostic` returns
    /// `Some(self)`. `crumbkit::finish` then reads the diagnostic's
    /// `labels()` against its `source_code()`, and prints each label as an
    /// `at:` line with the source line and an underline in text, and under
    /// `labels` in JSON, where each label also holds an excerpt of the source
    /// with one line before and after it. The JSON document also holds the
    /// diagnostic's `related()` diagnostics under `related`, each with its
    /// message, code, severity, causes, labels, help, url and own related
    /// diagnostics, down to 8 levels. The code, the recovery and the url of
    /// the failure itself still come from this trait.
    ///
    /// ```
    /// # use std::fmt;
    /// # use crumbkit_codes::{Code, Failure, Recovery};
    /// # const UNKNOWN_KEY: Code<'static> = Code::from_spelling("shelf::config::unknown_key");
    /// # #[derive(Debug)]
    /// # struct UnknownKey { source: String, at: usize }
    /// # impl fmt::Display for UnknownKey {
    /// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("unknown key") }
    /// # }
    /// # impl std::error::Error for UnknownKey {}
    /// use miette::{Diagnostic, LabeledSpan, SourceCode};
    ///
    /// impl Diagnostic for UnknownKey {
    ///     fn source_code(&self) -> Option<&dyn SourceCode> {
    ///         Some(&self.source)
    ///     }
    ///
    ///     fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
    ///         let label = LabeledSpan::new(Some("this key is not known".to_owned()), self.at, 6);
    ///         Some(Box::new(std::iter::once(label)))
    ///     }
    /// }
    ///
    /// impl Failure for UnknownKey {
    ///     fn code(&self) -> Code<'_> {
    ///         UNKNOWN_KEY
    ///     }
    ///
    ///     fn recovery(&self) -> Recovery {
    ///         Recovery::Hint("use `color`".to_owned())
    ///     }
    ///
    ///     fn diagnostic(&self) -> Option<&dyn Diagnostic> {
    ///         Some(self)
    ///     }
    /// }
    /// ```
    #[cfg(feature = "miette")]
    fn diagnostic(&self) -> Option<&dyn miette::Diagnostic> {
        None
    }
}

/// What the caller of a failed command can do next. Every failure states
/// one, and may offer more through [`Failure::alternatives`].
///
/// The text output prints it on the `help:` line, and the JSON failure
/// document holds it under `recovery`, tagged by `kind`, and each
/// alternative under `alternatives` in the same shape.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Recovery {
    /// Run this command, such as `shelf books list`. `crumbkit::finish`
    /// renders the call against the command that the run's
    /// `crumbkit::Run` holds. When the call does not resolve, the
    /// failure prints as
    /// `None` with the reason `the suggested command is not available`.
    Run(Call),
    /// A person must run this command in a terminal, such as a command that
    /// opens an editor or asks questions, so a program that reads the
    /// failure should hand the step to a person. `crumbkit::finish` renders
    /// the call as it renders a [`Recovery::Run`] call, and a call that does
    /// not resolve prints the same way. The call must be concrete, because
    /// a terminal runs exactly the call that prints, so a call with a
    /// placeholder from `Call::arg` or `Call::all` counts as a call that
    /// does not resolve. `Call::value` gives an argument a concrete value,
    /// and `Call::flag` names a flag that takes no value as set.
    Terminal(Call),
    /// Run this command of another program, such as `git status`.
    /// `crumbkit::finish` prints it on the `help:` line as the program's
    /// name followed by each argument, quoted as `crumbkit::Step::run` quotes
    /// them, and the JSON failure document holds it as a step of kind
    /// `program`. An argument with a control character, a Unicode format
    /// character, or U+2028 or U+2029, the line and paragraph separators,
    /// makes the failure print as `None` with the reason `the
    /// suggested command is not available`, because such a character would
    /// reach the terminal unescaped. crumbkit does not check that the
    /// program exists or accepts the arguments.
    Program {
        /// The program that runs the command.
        program: Program,
        /// The arguments, as the caller types them before a shell quotes
        /// them.
        args: Vec<String>,
    },
    /// Run the same command again later, because the failure may pass.
    ///
    /// A tool offers `Retry` only when the next run starts clean: the
    /// command removes or reuses what the failed run left, such as a partial
    /// file or a stale lock, so running it again needs no repair first.
    /// When the caller must repair something before the next run, the tool
    /// offers [`Recovery::after`] with [`Then::Retry`]. crumbkit does not
    /// check that a tool keeps this contract.
    Retry,
    /// Make this repair, then take the step `then`, such as `move the file
    /// away` and then run the same command again. The text output prints
    /// the repair and the step on one `help:` line, and the JSON failure
    /// document holds a step of kind `after` with `repair` and `then`. When
    /// `then` holds a call that does not resolve, or a `Then::Terminal` call
    /// that holds a placeholder, the whole recovery prints as `None` with
    /// the reason that the call gives. Build it with [`Recovery::after`].
    After {
        /// What the caller repairs first, written as advice such as `move
        /// the file away`.
        repair: String,
        /// The step that follows the repair.
        then: Then,
    },
    /// Follow this advice, such as `check the network connection`.
    Hint(String),
    /// The caller has no next step, for the reason given.
    None {
        /// Why the caller has no next step.
        reason: String,
    },
}

/// The step that follows the repair of a [`Recovery::After`]. It holds only
/// the steps that can follow a repair, so a repair before a hint, a none, or
/// another repair does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Then {
    /// Run this command after the repair, as [`Recovery::Run`] runs it.
    Run(Call),
    /// A person runs this command in a terminal after the repair, as
    /// [`Recovery::Terminal`] says.
    Terminal(Call),
    /// Run the same command again after the repair.
    Retry,
}

impl Recovery {
    /// Returns [`Recovery::After`] that makes `repair` and then takes the
    /// step `then`.
    #[must_use]
    pub fn after(repair: impl Into<String>, then: Then) -> Self {
        Self::After {
            repair: repair.into(),
            then,
        }
    }

    /// Returns [`Recovery::Program`] that runs `program` with `args`.
    #[must_use]
    pub fn program<I, A>(program: Program, args: I) -> Self
    where
        I: IntoIterator<Item = A>,
        A: Into<String>,
    {
        Self::Program {
            program,
            args: args.into_iter().map(Into::into).collect(),
        }
    }

    /// Returns [`Recovery::Hint`] with `advice`.
    #[must_use]
    pub fn hint(advice: impl Into<String>) -> Self {
        Self::Hint(advice.into())
    }

    /// Returns [`Recovery::None`] with `reason`, why the caller has no next
    /// step.
    #[must_use]
    pub fn none(reason: impl Into<String>) -> Self {
        Self::None {
            reason: reason.into(),
        }
    }

    /// Returns the `None` recovery of a failure that the tool did not
    /// classify and that gives no advice of its own, with the reason
    /// `the error gives no advice`.
    #[doc(hidden)]
    #[must_use]
    pub fn no_advice() -> Self {
        Self::None {
            reason: NO_ADVICE.to_owned(),
        }
    }
}

/// Any [`Failure`], so a handler that calls code with different error types
/// can return one type and use `?` on each.
///
/// Every type that implements `Failure`, `Send` and `Sync` converts into an
/// `Error`, and `crumbkit::finish` prints it as it prints the failure
/// inside.
///
/// `Error` does not implement `Failure`. If it did, the blanket `From` impl
/// would also cover `From<Error> for Error`, which the standard library
/// already provides for every type, and the compiler rejects the overlap.
/// `finish` accepts an `Error` through [`AsFailure`] instead, and
/// [`Error::failure`] gives read access to the failure inside.
///
/// `Error` implements `std::error::Error`, with the `Display` and `source()`
/// of the failure inside, so a tool's `main` can pass it on to
/// `Box<dyn std::error::Error>` or another error library.
///
/// ```
/// # use std::fmt;
/// # use crumbkit_codes::{Code, Failure, Recovery, Spelling};
/// # const TIMED_OUT: Code<'static> = Code::from_spelling("shelf::network::timed_out");
/// # #[derive(Debug)]
/// # struct Timeout;
/// # impl fmt::Display for Timeout {
/// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("timed out") }
/// # }
/// # impl std::error::Error for Timeout {}
/// # impl Failure for Timeout {
/// #     fn code(&self) -> Code<'_> { TIMED_OUT }
/// #     fn recovery(&self) -> Recovery { Recovery::Retry }
/// # }
/// fn fetch() -> Result<String, Timeout> {
///     Err(Timeout)
/// }
///
/// fn handler() -> Result<String, crumbkit_codes::Error> {
///     let text = fetch()?;
///     Ok(text)
/// }
///
/// let error = handler().unwrap_err();
/// assert_eq!(error.to_string(), "timed out");
/// assert_eq!(error.failure().recovery(), Recovery::Retry);
/// assert_eq!(Spelling::COLONS.spell(error.failure().code()),"shelf::network::timed_out");
/// ```
pub struct Error(Box<dyn Failure + Send + Sync>);

impl Error {
    /// Returns the failure inside. It is `'static`, so a caller can upcast it
    /// to `&dyn std::error::Error` and downcast it to its own type.
    #[must_use]
    pub fn failure(&self) -> &(dyn Failure + Send + Sync + 'static) {
        &*self.0
    }

    /// Returns the reviewed sentence of the failure inside, or `None` when it
    /// has none ([`Failure::sentence`]).
    #[must_use]
    pub fn sentence(&self) -> Option<&'static str> {
        self.0.sentence()
    }
}

impl<E: Failure + Send + Sync + 'static> From<E> for Error {
    fn from(failure: E) -> Self {
        Self(Box::new(failure))
    }
}

/// Prints the failure's `Debug`.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// Prints the failure's `Display`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// Returns the `source()` of the failure inside.
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

/// A value that `crumbkit::finish` prints as a failure: any
/// [`Failure`], or an [`Error`].
///
/// `finish` takes a handler's `Result<T, E>` with `E: AsFailure`, so a
/// handler returns either its own error type or an `Error`. The trait exists
/// because `Error` cannot implement `Failure`, and `finish` needs one bound
/// that both satisfy. crumbkit implements it for both, and a tool cannot
/// implement it.
pub trait AsFailure: sealed::Sealed {
    /// Returns the failure to print.
    fn as_failure(&self) -> &dyn Failure;
}

impl<F: Failure> AsFailure for F {
    fn as_failure(&self) -> &dyn Failure {
        self
    }
}

impl AsFailure for Error {
    fn as_failure(&self) -> &dyn Failure {
        self.failure()
    }
}

/// Holds the supertrait that keeps tools from implementing [`AsFailure`].
mod sealed {
    /// A type that crumbkit implements [`AsFailure`](super::AsFailure) for.
    /// The trait is public so it can bound `AsFailure`, and it sits in a
    /// private module so no tool can name it.
    pub trait Sealed {}

    impl<F: super::Failure> Sealed for F {}

    impl Sealed for super::Error {}
}
