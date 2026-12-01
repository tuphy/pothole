use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

/// A single invalid field.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldError {
    /// Where the error is, e.g. `"address.zip"` or `"items[2].qty"`. Empty for the whole value.
    pub path: String,
    /// A stable, machine-readable code, e.g. `"too_short"`.
    pub code: Cow<'static, str>,
    /// A human-readable message, e.g. `"must be at least 3 characters"`.
    pub message: Cow<'static, str>,
    /// Values the message refers to, e.g. `{"min": 3}`. Useful for client-side translations.
    pub params: BTreeMap<Cow<'static, str>, Param>,
}

impl FieldError {
    pub fn new(
        path: impl Into<String>,
        code: impl Into<Cow<'static, str>>,
        message: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            path: path.into(),
            code: code.into(),
            message: message.into(),
            params: BTreeMap::new(),
        }
    }

    pub fn with_param(
        mut self,
        name: impl Into<Cow<'static, str>>,
        value: impl Into<Param>,
    ) -> Self {
        self.params.insert(name.into(), value.into());
        self
    }
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{}: {}", self.path, self.message)
        }
    }
}

/// A value attached to a [`FieldError`].
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(Cow<'static, str>),
    List(Vec<Param>),
}

impl fmt::Display for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Param::Bool(v) => v.fmt(f),
            Param::Int(v) => v.fmt(f),
            Param::UInt(v) => v.fmt(f),
            Param::Float(v) => v.fmt(f),
            Param::Str(v) => v.fmt(f),
            Param::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    item.fmt(f)?;
                }
                Ok(())
            }
        }
    }
}

macro_rules! param_from {
    ($variant:ident as $target:ty: $($t:ty),*) => {
        $(impl From<$t> for Param {
            fn from(v: $t) -> Self {
                Param::$variant(v as $target)
            }
        })*
    };
}

param_from!(Int as i64: i8, i16, i32, i64, isize);
param_from!(UInt as u64: u8, u16, u32, u64, usize);
param_from!(Float as f64: f32, f64);

impl From<bool> for Param {
    fn from(v: bool) -> Self {
        Param::Bool(v)
    }
}

impl From<&str> for Param {
    fn from(v: &str) -> Self {
        Param::Str(Cow::Owned(v.to_owned()))
    }
}

impl From<String> for Param {
    fn from(v: String) -> Self {
        Param::Str(Cow::Owned(v))
    }
}

impl From<char> for Param {
    fn from(v: char) -> Self {
        Param::Str(Cow::Owned(v.to_string()))
    }
}

impl<T: Into<Param>> From<Vec<T>> for Param {
    fn from(v: Vec<T>) -> Self {
        Param::List(v.into_iter().map(Into::into).collect())
    }
}

/// A list of [`FieldError`]s, collected from validating a value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValidationErrors(Vec<FieldError>);

impl ValidationErrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, error: FieldError) {
        self.0.push(error);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, FieldError> {
        self.0.iter()
    }

    /// `Ok(())` if there are no errors, otherwise `Err(self)`.
    pub fn into_result(self) -> Result<(), Self> {
        if self.is_empty() { Ok(()) } else { Err(self) }
    }
}

impl fmt::Display for ValidationErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, error) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("; ")?;
            }
            error.fmt(f)?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationErrors {}

impl From<FieldError> for ValidationErrors {
    fn from(error: FieldError) -> Self {
        Self(vec![error])
    }
}

impl Extend<FieldError> for ValidationErrors {
    fn extend<I: IntoIterator<Item = FieldError>>(&mut self, iter: I) {
        self.0.extend(iter);
    }
}

impl IntoIterator for ValidationErrors {
    type Item = FieldError;
    type IntoIter = std::vec::IntoIter<FieldError>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a ValidationErrors {
    type Item = &'a FieldError;
    type IntoIter = std::slice::Iter<'a, FieldError>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(feature = "serde")]
mod ser {
    use super::*;
    use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

    impl Serialize for Param {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Param::Bool(v) => s.serialize_bool(*v),
                Param::Int(v) => s.serialize_i64(*v),
                Param::UInt(v) => s.serialize_u64(*v),
                Param::Float(v) => s.serialize_f64(*v),
                Param::Str(v) => s.serialize_str(v),
                Param::List(items) => {
                    let mut seq = s.serialize_seq(Some(items.len()))?;
                    for item in items {
                        seq.serialize_element(item)?;
                    }
                    seq.end()
                }
            }
        }
    }

    /// `params` is omitted when empty.
    impl Serialize for FieldError {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let len = if self.params.is_empty() { 3 } else { 4 };
            let mut map = s.serialize_map(Some(len))?;
            map.serialize_entry("path", &self.path)?;
            map.serialize_entry("code", &self.code)?;
            map.serialize_entry("message", &self.message)?;
            if !self.params.is_empty() {
                map.serialize_entry("params", &self.params)?;
            }
            map.end()
        }
    }

    impl Serialize for ValidationErrors {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.collect_seq(&self.0)
        }
    }
}
