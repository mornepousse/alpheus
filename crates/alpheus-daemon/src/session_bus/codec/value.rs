//! A decoded D-Bus variant: what the codec hands to whoever folds a player's properties.

/// A decoded D-Bus variant, built by the codec, so that the media model never names `dbus`.
/// An integer of any D-Bus width is an `Int`; a type this file has no use for is `Other`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    StrList(Vec<String>),
    Int(i64),
    Float(f64),
    Bool(bool),
    Map(Vec<(String, Value)>),
    Other,
}
