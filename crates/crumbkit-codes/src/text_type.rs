//! Macro for validated newtype text wrappers (folded from `crumbkit-value`).

/// Writes the conversions of a text type that only `check` builds.
///
/// `text_type!(Type, Error, check)` takes a tuple struct `Type(String)`
/// that the caller defines, with its own derives and serde attributes, the
/// type of the check's error, and the check `fn(&str) -> Result<(), Error>`.
/// It implements `as_str`, `TryFrom<String>`, `TryFrom<&str>`, `FromStr`,
/// `From<Type> for String`, and `Display`.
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
