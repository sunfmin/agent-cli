//! The one reader of another command's answer (`agent-cli help compose`):
//! a command that takes one reads it as one JSON object, from a file or
//! from stdin (`-`), its type the producing command's answer itself, from
//! that tool's pure crate. The answer names its [`Format`], `kind` and
//! `version`, which its producer prints by [`Stamped`]; [`read`] refuses
//! another kind, another version, and any field its type does not have.

use std::{borrow::Cow, io::Read};

use schemars::{JsonSchema, Schema, SchemaGenerator};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::{Refusal, admit};

/// What an answer another program reads says it is: what a reader checks
/// before it reads one field.
pub trait Format: Serialize + DeserializeOwned {
    /// What answer it is, `<tool>.<answer>`, such as `factorium.moved`.
    const KIND: &'static str;
    /// Its format's version: raised whenever a field is renamed, removed
    /// or changes meaning, so a reader of the old one refuses the new.
    const VERSION: u32;
}

/// An answer as its producer prints it and a reader reads it: its fields,
/// with `kind` and `version` beside them. A command's `Answer` holds its
/// answer so, and a client reads it back so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamped<T>(pub T);

impl<T: Format> Serialize for Stamped<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error;
        let Value::Object(mut fields) = serde_json::to_value(&self.0).map_err(S::Error::custom)?
        else {
            return Err(S::Error::custom(format!(
                "{} is not a JSON object",
                T::KIND
            )));
        };
        fields.insert(String::from("kind"), Value::from(T::KIND));
        fields.insert(String::from("version"), Value::from(T::VERSION));
        fields.serialize(serializer)
    }
}

/// Its schema is `T`'s, `kind` and `version` beside its fields, each the one
/// value `T` names.
impl<T: Format + JsonSchema> JsonSchema for Stamped<T> {
    fn schema_name() -> Cow<'static, str> {
        format!("Stamped_{}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = T::json_schema(generator);
        let stamp = [
            ("kind", Value::from(T::KIND)),
            ("version", Value::from(T::VERSION)),
        ];
        let object = schema.ensure_object();
        for (field, value) in stamp {
            if let Value::Object(properties) = object
                .entry("properties")
                .or_insert(Value::Object(Map::new()))
            {
                properties.insert(field.to_owned(), serde_json::json!({ "const": value }));
            }
            if let Value::Array(required) =
                object.entry("required").or_insert(Value::Array(Vec::new()))
            {
                required.push(Value::from(field));
            }
        }
        schema
    }
}

impl<'de, T: Format> Deserialize<'de> for Stamped<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = Value::deserialize(deserializer)?;
        admitted(value, "answered")
            .map(Stamped)
            .map_err(|refusal| D::Error::custom(refusal.message()))
    }
}

/// Reads the answer `T` from `from`, a file's path, or `-` for stdin.
pub fn read<T: Format>(from: &str) -> Result<T, Refusal> {
    let mut bytes = Vec::new();
    let read = if from == "-" {
        std::io::stdin().lock().read_to_end(&mut bytes).map(|_| ())
    } else {
        std::fs::read(from).map(|read| bytes = read)
    };
    let from = if from == "-" { "on stdin" } else { from };
    read.map_err(|error| bad(from, error))?;
    parsed(&bytes, from)
}

/// Reads the answer `T` from `bytes`, as [`read`] does.
pub fn parse<T: Format>(bytes: &[u8]) -> Result<T, Refusal> {
    parsed(bytes, "given")
}

/// `bytes`, from `from`, as the answer `T`.
fn parsed<T: Format>(bytes: &[u8], from: &str) -> Result<T, Refusal> {
    admitted(
        serde_json::from_slice(bytes).map_err(|error| bad(from, error))?,
        from,
    )
}

/// `value`, from `from`, as the answer `T`: its kind and version admitted,
/// then its fields, every one a field of `T`.
fn admitted<T: Format>(value: Value, from: &str) -> Result<T, Refusal> {
    let Value::Object(mut fields) = value else {
        return Err(bad(from, "it is not a JSON object"));
    };
    let kind = fields.remove("kind");
    let version = fields
        .remove("version")
        .map_or_else(|| String::from("none"), |version| version.to_string());
    admit(
        kind.as_ref().and_then(Value::as_str),
        &version,
        T::KIND,
        T::VERSION,
    )?;
    let answer: T = serde_json::from_value(Value::Object(fields.clone())).map_err(|error| {
        let message = error.to_string();
        match unknown_field(&message) {
            Some(field) => unknown::<T>(field),
            None => bad(from, message),
        }
    })?;
    // A type that forgot `deny_unknown_fields` is held to it here: each
    // field read is one its answer prints.
    let printed = match serde_json::to_value(&answer) {
        Ok(Value::Object(printed)) => printed,
        _ => Map::new(),
    };
    match fields.keys().find(|field| !printed.contains_key(*field)) {
        Some(field) => Err(unknown::<T>(field)),
        None => Ok(answer),
    }
}

/// The field serde's `deny_unknown_fields` names in `message`.
fn unknown_field(message: &str) -> Option<&str> {
    let (_, rest) = message.split_once("unknown field `")?;
    rest.split_once('`').map(|(field, _)| field)
}

fn unknown<T: Format>(field: &str) -> Refusal {
    Refusal::UnknownField {
        kind: T::KIND.to_owned(),
        field: field.to_owned(),
    }
}

fn bad(from: &str, error: impl ToString) -> Refusal {
    Refusal::BadInput {
        from: from.to_owned(),
        message: error.to_string(),
    }
}
