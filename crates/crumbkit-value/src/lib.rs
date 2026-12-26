// The crate docs are the README, so its example runs as a doctest. The
// definition below comes first, so rustdoc uses it for the README's label
// (ADR-0013).
//! [`text_type!`]: crate::text_type
//! [ADR-0298]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/values/0298-the-value-crate.md
#![doc = include_str!("../README.md")]

#[cfg(test)]
mod tests;

/// Writes the conversions of a text type that only `check` builds.
///
/// `text_type!(Type, Error, check)` takes a tuple struct `Type(String)`
/// that the caller defines, with its own derives and serde attributes, the
/// type of the check's error, and the check, a function or a closure that
/// captures nothing, of type `fn(&str) -> Result<(), Error>`. Call it in
/// the module that defines `Type`, because the code it writes reads and
/// builds the private field. It writes:
///
/// - `as_str(&self) -> &str`, with the visibility written before `Type`,
///   such as `pub` or `pub(crate)`, or private when none is written. A
///   private or `pub(crate)` accessor that nothing calls draws the
///   `dead_code` warning;
/// - `TryFrom<String>`, `TryFrom<&str>` and `FromStr`, which run `check`
///   and return its error unchanged;
/// - `From<Type> for String`;
/// - `Display`, which writes the text.
///
/// `#[serde(try_from = "String", into = "String")]` on `Type` makes serde
/// read and write the text through these impls, so JSON input passes the
/// same check.
#[macro_export]
macro_rules! text_type {
    ($vis:vis $type:ident, $error:ty, $check:expr $(,)?) => {
        impl $type {
            /// Returns the value as text.
            #[must_use]
            $vis fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl ::core::convert::TryFrom<::std::string::String> for $type {
            type Error = $error;

            fn try_from(text: ::std::string::String) -> ::core::result::Result<Self, $error> {
                let check: fn(&str) -> ::core::result::Result<(), $error> = $check;
                check(&text)?;
                ::core::result::Result::Ok(Self(text))
            }
        }

        impl ::core::convert::TryFrom<&str> for $type {
            type Error = $error;

            fn try_from(text: &str) -> ::core::result::Result<Self, $error> {
                let check: fn(&str) -> ::core::result::Result<(), $error> = $check;
                check(text)?;
                ::core::result::Result::Ok(Self(::std::borrow::ToOwned::to_owned(text)))
            }
        }

        impl ::core::str::FromStr for $type {
            type Err = $error;

            fn from_str(text: &str) -> ::core::result::Result<Self, $error> {
                <Self as ::core::convert::TryFrom<&str>>::try_from(text)
            }
        }

        impl ::core::convert::From<$type> for ::std::string::String {
            fn from(value: $type) -> Self {
                value.0
            }
        }

        impl ::core::fmt::Display for $type {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}
