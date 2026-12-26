//! Canonical `define_wire_enum!` and `define_flexible_wire_enum!` declarative macros for wire enums.
//!
//! Generates `ALL`, `as_str()`, `code()`, `label()`, case-insensitive alias-aware `from_code_str()`,
//! `Display`, `FromStr`, `CodedEnum`, and Serde serialization/deserialization.

use std::fmt;

/// Error returned when parsing an unrecognized string into a [`CodedEnum`] via `FromStr`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid {enum_name} value '{value}'; expected one of: {valid}")]
pub struct ParseWireEnumError {
    pub enum_name: &'static str,
    pub value: String,
    pub valid: String,
}

impl ParseWireEnumError {
    /// Constructs a [`ParseWireEnumError`] listing all canonical [`CodedEnum::ALL`] codes.
    #[must_use]
    pub fn for_enum<T: CodedEnum>(enum_name: &'static str, raw: &str) -> Self {
        let valid = T::ALL
            .iter()
            .map(|v| v.code())
            .collect::<Vec<_>>()
            .join(", ");
        Self {
            enum_name,
            value: raw.trim().to_string(),
            valid,
        }
    }
}

/// Shared interface implemented by every `define_wire_enum!` and `define_coded_enum!` enum.
pub trait CodedEnum: Copy + Eq + 'static {
    const ALL: &'static [Self];

    fn code(self) -> &'static str;

    fn label(self) -> &'static str;

    fn from_code_str(raw: &str) -> Option<Self>;

    /// Parses `raw` case-insensitively, falling back to `Self::default()` when unrecognized.
    #[must_use]
    fn from_code_str_or_default(raw: &str) -> Self
    where
        Self: Default,
    {
        Self::from_code_str(raw).unwrap_or_default()
    }
}

/// Generates the shared `ALL`, `as_str`, `code`, `label`, `from_code_str`, `CodedEnum`,
/// `Display`, and `FromStr` methods for a fieldless wire enum.
#[doc(hidden)]
#[macro_export]
macro_rules! __impl_wire_enum_common {
    (
        $Name:ident [count = $Count:expr] {
            $(
                $Variant:ident => ($code:literal, $label:literal $(, aliases: [$($alias:literal),* $(,)?])?)
            ),+ $(,)?
        }
    ) => {
        impl $Name {
            pub const ALL: [Self; $Count] = [$(Self::$Variant),+];

            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$Variant => $code),+
                }
            }

            #[must_use]
            pub const fn code(self) -> &'static str {
                self.as_str()
            }

            #[must_use]
            pub const fn label(self) -> &'static str {
                match self {
                    $(Self::$Variant => $label),+
                }
            }

            /// Parses a case-insensitive wire code or alias into the enum variant.
            #[must_use]
            pub fn from_code_str(raw: &str) -> Option<Self> {
                let trimmed = raw.trim();
                $(
                    if trimmed.eq_ignore_ascii_case($code)
                        $($(|| trimmed.eq_ignore_ascii_case($alias))*)?
                    {
                        return Some(Self::$Variant);
                    }
                )+
                None
            }
        }

        impl $crate::CodedEnum for $Name {
            const ALL: &'static [Self] = &Self::ALL;

            fn code(self) -> &'static str {
                self.code()
            }

            fn label(self) -> &'static str {
                self.label()
            }

            fn from_code_str(raw: &str) -> Option<Self> {
                Self::from_code_str(raw)
            }
        }

        impl ::std::fmt::Display for $Name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.code())
            }
        }

        impl ::std::str::FromStr for $Name {
            type Err = $crate::wire_enum::ParseWireEnumError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::from_code_str(s)
                    .ok_or_else(|| $crate::wire_enum::ParseWireEnumError::for_enum::<Self>(stringify!($Name), s))
            }
        }
    };
}

/// Declares a fieldless `SCREAMING_SNAKE_CASE` wire enum with `ALL`, `as_str`, `code`, `label`,
/// `Display`, `FromStr`, `CodedEnum`, and case-insensitive alias-aware `from_code_str`.
#[macro_export]
macro_rules! define_wire_enum {
    (
        $(#[$meta:meta])*
        pub enum $Name:ident {
            $(
                $(#[$vmeta:meta])*
                $Variant:ident => ($code:literal, $label:literal $(, aliases: [$($alias:literal),* $(,)?])?)
            ),+ $(,)?
        }
    ) => {
        $crate::define_wire_enum! {
            $(#[$meta])*
            pub enum $Name [count = 0usize $(+ { let _ = stringify!($Variant); 1usize })+] {
                $(
                    $(#[$vmeta])*
                    $Variant => ($code, $label $(, aliases: [$($alias),*])?)
                ),+
            }
        }
    };
    (
        $(#[$meta:meta])*
        pub enum $Name:ident [count = $Count:expr] {
            $(
                $(#[$vmeta:meta])*
                $Variant:ident => ($code:literal, $label:literal $(, aliases: [$($alias:literal),* $(,)?])?)
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $Name {
            $(
                $(#[$vmeta])*
                $Variant,
            )+
        }

        $crate::__impl_wire_enum_common! {
            $Name [count = $Count] {
                $($Variant => ($code, $label $(, aliases: [$($alias),*])?)),+
            }
        }
    };
}

/// Declares a wire enum whose canonical Serde wire format matches each variant's exact `$code`
/// (e.g., lowercase/snake_case `"ollama"`, `"markov_step"`) while deserializing case-insensitively
/// across `$code` and any configured `aliases`.
#[macro_export]
macro_rules! define_flexible_wire_enum {
    (
        $(#[$meta:meta])*
        pub enum $Name:ident {
            $(
                $(#[$vmeta:meta])*
                $Variant:ident => ($code:literal, $label:literal $(, aliases: [$($alias:literal),* $(,)?])?)
            ),+ $(,)?
        }
    ) => {
        $crate::define_flexible_wire_enum! {
            $(#[$meta])*
            pub enum $Name [count = 0usize $(+ { let _ = stringify!($Variant); 1usize })+] {
                $(
                    $(#[$vmeta])*
                    $Variant => ($code, $label $(, aliases: [$($alias),*])?)
                ),+
            }
        }
    };
    (
        $(#[$meta:meta])*
        pub enum $Name:ident [count = $Count:expr] {
            $(
                $(#[$vmeta:meta])*
                $Variant:ident => ($code:literal, $label:literal $(, aliases: [$($alias:literal),* $(,)?])?)
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $Name {
            $(
                $(#[$vmeta])*
                $Variant,
            )+
        }

        $crate::__impl_wire_enum_common! {
            $Name [count = $Count] {
                $($Variant => ($code, $label $(, aliases: [$($alias),*])?)),+
            }
        }

        impl $crate::__serde::Serialize for $Name {
            fn serialize<S: $crate::__serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.code())
            }
        }

        impl<'de> $crate::__serde::Deserialize<'de> for $Name {
            fn deserialize<D: $crate::__serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = String::deserialize(deserializer)?;
                Self::from_code_str(&raw).ok_or_else(|| {
                    $crate::__serde::de::Error::custom($crate::wire_enum::ParseWireEnumError::for_enum::<Self>(
                        stringify!($Name),
                        &raw,
                    ))
                })
            }
        }
    };
}

#[allow(dead_code)]
fn _fmt_check(_: fmt::Arguments<'_>) {}

/// Serde adapter for `Option<T: CodedEnum + Deserialize>` that treats empty/whitespace strings as `None`.
pub mod option_coded_enum_serde {
    use super::CodedEnum;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S, T>(val: &Option<T>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        T: CodedEnum,
    {
        match val {
            Some(v) => serializer.serialize_some(v.code()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: CodedEnum,
    {
        let raw: Option<String> = Option::deserialize(deserializer)?;
        let Some(trimmed) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        T::from_code_str(trimmed).map(Some).ok_or_else(|| {
            serde::de::Error::custom(super::ParseWireEnumError::for_enum::<T>("enum", trimmed))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::CodedEnum;

    define_wire_enum! {
        #[derive(Default)]
        pub enum SampleWireKind [count = 2] {
            #[default]
            Alpha => ("ALPHA", "Alpha label"),
            Beta => ("BETA", "Beta label", aliases: ["B_ALIAS", "SECOND"]),
        }
    }

    #[test]
    fn wire_enum_macro_supports_codes_aliases_default_and_serde() {
        assert_eq!(
            SampleWireKind::ALL,
            [SampleWireKind::Alpha, SampleWireKind::Beta]
        );
        assert_eq!(SampleWireKind::default(), SampleWireKind::Alpha);
        assert_eq!(SampleWireKind::Alpha.as_str(), "ALPHA");
        assert_eq!(SampleWireKind::Beta.code(), "BETA");
        assert_eq!(SampleWireKind::Beta.label(), "Beta label");
        assert_eq!(
            SampleWireKind::from_code_str(" alpha "),
            Some(SampleWireKind::Alpha)
        );
        assert_eq!(
            SampleWireKind::from_code_str("b_alias"),
            Some(SampleWireKind::Beta)
        );
        assert_eq!(
            SampleWireKind::from_code_str("SECOND"),
            Some(SampleWireKind::Beta)
        );
        assert_eq!(SampleWireKind::from_code_str("unknown"), None);
        let wire = serde_json::to_string(&SampleWireKind::Beta).unwrap();
        assert_eq!(wire, "\"BETA\"");
        assert_eq!(
            serde_json::from_str::<SampleWireKind>(&wire).unwrap(),
            SampleWireKind::Beta
        );
        fn assert_coded<T: CodedEnum + std::fmt::Debug>(val: T, exp: &str) {
            assert_eq!(val.code(), exp);
            assert_eq!(T::from_code_str(exp), Some(val));
            assert_eq!(T::ALL.len(), 2);
        }
        assert_coded(SampleWireKind::Beta, "BETA");
    }
}
