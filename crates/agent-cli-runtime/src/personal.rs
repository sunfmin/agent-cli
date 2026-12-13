//! Masking the personal fields of an answer, and of a change's `from` and
//! `to` ([`crate::changes`]), and in an audit row its secrets:
//! the fields its type marks [`PERSONAL`] or [`SECRET`] in its JSON Schema,
//! found by walking that schema beside the answer's JSON. The marks are the
//! type's, the same ones `help openapi` shows; what each kind shows of
//! itself is the pure crate's [`mask`].

use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::{Map, Value};

use crate::{PERSONAL, SECRET, mask};

/// How many schemas a walk follows (`$ref`, `anyOf`, `oneOf`, `allOf`)
/// without going one level into the value: past it, a schema that refers
/// to itself is not followed further.
const HOPS: u8 = 32;

/// Masks every personal field of `value`, an answer of type `A` as JSON:
/// each value the schema of `A` marks [`PERSONAL`] where it stands, in any
/// variant it could be, is masked as its kind says. An irreversible
/// command's plan, the runtime's `operator::Planned`, holds an answer of `A`
/// as its `plan`, which is masked the same way.
pub fn redact<A: JsonSchema>(value: &mut Value) {
    masking::<A>(value, false);
}

/// Masks `value`, an answer of type `A` as JSON, as its audit row keeps
/// it: each personal field as [`redact`] does, and each value the schema
/// marks [`SECRET`] (a credential its caller is answered once) as
/// `[redacted]`.
#[cfg(feature = "operators")]
pub(crate) fn audited<A: JsonSchema>(value: &mut Value) {
    masking::<A>(value, true);
}

/// Masks the personal fields of `value`, an answer of type `A` as JSON,
/// and its secrets too when `secrets`.
fn masking<A: JsonSchema>(value: &mut Value, secrets: bool) {
    let settings = SchemaSettings::draft2020_12();
    let root = settings.into_generator().into_root_schema_for::<A>();
    let root = root.as_value();
    let defs = root.get("$defs").and_then(Value::as_object);
    walk(value, root, defs, secrets, 0);
    if let Some(plan) = value
        .as_object_mut()
        .filter(|answer| answer.contains_key("plan_id"))
        .and_then(|answer| answer.get_mut("plan"))
    {
        walk(plan, root, defs, secrets, 0);
    }
}

/// Masks what `schema` marks personal in `value`, and what it marks secret
/// when `secrets`, `defs` the schemas its `$ref`s name, having followed
/// `hops` schemas at this level of the value.
fn walk(
    value: &mut Value,
    schema: &Value,
    defs: Option<&Map<String, Value>>,
    secrets: bool,
    hops: u8,
) {
    let Some(schema) = schema.as_object() else {
        return;
    };
    if let Some(kind) = schema.get(PERSONAL).and_then(Value::as_str) {
        masked(value, kind);
        return;
    }
    if secrets && schema.get(SECRET) == Some(&Value::Bool(true)) {
        masked(value, SECRET);
        return;
    }
    if hops < HOPS {
        let named = schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|target| target.strip_prefix("#/$defs/"))
            .and_then(|name| defs?.get(name));
        let branches = ["anyOf", "oneOf", "allOf"]
            .into_iter()
            .filter_map(|key| schema.get(key).and_then(Value::as_array))
            .flatten();
        for followed in named.into_iter().chain(branches) {
            walk(value, followed, defs, secrets, hops.saturating_add(1));
        }
    }
    match value {
        Value::Object(fields) => {
            let properties = schema.get("properties").and_then(Value::as_object);
            let others = schema.get("additionalProperties");
            for (name, field) in fields {
                if let Some(of) = properties.and_then(|known| known.get(name)).or(others) {
                    walk(field, of, defs, secrets, 0);
                }
            }
        }
        Value::Array(items) => {
            if let Some(of) = schema.get("items") {
                for item in items {
                    walk(item, of, defs, secrets, 0);
                }
            }
        }
        _ => {}
    }
}

/// `value`, a personal field of kind `kind`, masked: a string as [`mask`]
/// says, each item of a list or value of a map the same, `null` kept; any
/// other value is masked as its JSON text, a string where it was not one.
fn masked(value: &mut Value, kind: &str) {
    match value {
        Value::Null => {}
        Value::String(text) => *text = mask(kind, text),
        Value::Array(items) => items.iter_mut().for_each(|item| masked(item, kind)),
        Value::Object(fields) => fields.values_mut().for_each(|field| masked(field, kind)),
        other => *other = Value::String(mask(kind, &other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A schema `$ref`ing `#/$defs/d0`, each `d<k>` `$ref`ing the next, the
    /// last, `d<last>`, marked a personal phone, and the `$defs` it names.
    fn chain(last: usize) -> (Value, Value) {
        let mut defs = Map::new();
        for k in 0..last {
            defs.insert(
                format!("d{k}"),
                json!({"$ref": format!("#/$defs/d{}", k + 1)}),
            );
        }
        defs.insert(format!("d{last}"), json!({PERSONAL: "phone"}));
        (json!({"$ref": "#/$defs/d0"}), Value::Object(defs))
    }

    /// `value` walked beside `schema`, the `$defs` it names `defs`.
    fn walked(schema: &Value, defs: &Value) -> Value {
        let mut value = json!("+81 90 1234 5678");
        walk(&mut value, schema, defs.as_object(), false, 0);
        value
    }

    /// A walk follows HOPS schemas at one level of the value, and no more.
    #[test]
    fn a_walk_follows_hops_refs_at_one_level_and_no_more() {
        let (schema, defs) = chain(usize::from(HOPS) - 1);
        assert_eq!(walked(&schema, &defs), json!("+** ** **** 5678"));
        let (schema, defs) = chain(usize::from(HOPS));
        assert_eq!(walked(&schema, &defs), json!("+81 90 1234 5678"));
    }
}
