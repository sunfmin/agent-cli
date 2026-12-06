//! Each operation's own body in `help openapi`: the variant of the tool's
//! `Request` that its path names, so a reader and a client generator see
//! that command's fields, not every command's.

use serde_json::{Map, Value};

/// A schema, as an object.
type Object = Map<String, Value>;

/// How many `$ref`s and unions deep a `Request` is followed: past it, its
/// variants are not found and every path takes the whole `Request`.
const DEPTH: usize = 8;

/// The most variants a `Request` is read into before it is given up.
const MOST: usize = 4096;

/// The variants of a tool's `Request`, each one object of all its fields,
/// its tags among them as `const`s.
pub(super) struct Variants(Vec<Object>);

impl Variants {
    /// The variants of `request`, a `$ref` into `schemas` or a schema, every
    /// union in it (`oneOf`, `anyOf`) taken apart and every `$ref` and
    /// `allOf` merged in; none when it is too deep or too wide to read.
    pub(super) fn of(request: &Value, schemas: &Object) -> Variants {
        Variants(expand(request, schemas, DEPTH).unwrap_or_default())
    }

    /// The variant of the command at `path` (`/profile/init`): the one
    /// whose `command` tag, then its `verb` tag, joined by `_`, is the
    /// path's segments so joined, `-` read as `_` (`profile_init` of
    /// `{"command": "profile", "verb": "init"}` or of `{"command":
    /// "profile_init"}`). None when no variant is, or more than one.
    pub(super) fn at(&self, path: &str) -> Option<&Object> {
        let wanted = path.trim_start_matches('/').replace(['/', '-'], "_");
        let mut found = self
            .0
            .iter()
            .filter(|variant| tags(variant) == Some(wanted.clone()));
        let one = found.next()?;
        found.next().is_none().then_some(one)
    }
}

/// The name of the body schema of the command at `path` among `schemas`:
/// its segments in upper camel case (`/profile/init` → `ProfileInit`),
/// `Request` added while a schema has that name.
pub(super) fn name(path: &str, schemas: &Object) -> String {
    let mut name: String = path
        .split(['/', '-', '_'])
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect();
    while schemas.contains_key(&name) {
        name.push_str("Request");
    }
    name
}

/// The path's command's words, as the body schema's title: `profile init`.
pub(super) fn title(path: &str) -> String {
    path.trim_start_matches('/').replace('/', " ")
}

/// A variant's tags, `command` then `verb`, joined by `_`.
fn tags(variant: &Object) -> Option<String> {
    let tag = |name: &str| {
        let properties = variant.get("properties")?;
        properties.get(name)?.get("const")?.as_str()
    };
    let command = tag("command")?;
    Some(tag("verb").map_or_else(|| command.to_owned(), |verb| format!("{command}_{verb}")))
}

/// The variants of `schema`, each an object without `$ref`, `allOf`,
/// `oneOf` or `anyOf`; none past `depth` or `MOST`.
fn expand(schema: &Value, schemas: &Object, depth: usize) -> Option<Vec<Object>> {
    let depth = depth.checked_sub(1)?;
    let mut rest = schema.as_object()?.clone();
    let mut variants = vec![Object::new()];
    if let Some(reference) = rest.remove("$ref") {
        let name = reference.as_str()?.strip_prefix("#/components/schemas/")?;
        variants = product(variants, expand(schemas.get(name)?, schemas, depth)?)?;
    }
    if let Some(all) = rest.remove("allOf") {
        for part in all.as_array()? {
            variants = product(variants, expand(part, schemas, depth)?)?;
        }
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(union) = rest.remove(key) {
            // A union's own words are of the union, not of any variant.
            rest.remove("description");
            rest.remove("title");
            let mut each = Vec::new();
            for branch in union.as_array()? {
                each.extend(expand(branch, schemas, depth)?);
            }
            variants = product(variants, each)?;
        }
    }
    Some(
        variants
            .into_iter()
            .map(|variant| merge(rest.clone(), variant))
            .collect(),
    )
}

/// Each of `outer` merged with each of `inner`; none past `MOST`.
fn product(outer: Vec<Object>, inner: Vec<Object>) -> Option<Vec<Object>> {
    if outer.len().saturating_mul(inner.len()) > MOST {
        return None;
    }
    let pairs = outer.iter().flat_map(|outer| {
        inner
            .iter()
            .map(move |inner| merge(outer.clone(), inner.clone()))
    });
    Some(pairs.collect())
}

/// `outer` with `inner` in it: their `properties` and `required` together,
/// any other keyword `inner`'s where both have it.
fn merge(mut outer: Object, inner: Object) -> Object {
    for (key, value) in inner {
        match (outer.get_mut(&key), value) {
            (Some(Value::Object(mine)), Value::Object(theirs)) if key == "properties" => {
                mine.extend(theirs);
            }
            (Some(Value::Array(mine)), Value::Array(theirs)) if key == "required" => {
                for field in theirs {
                    if !mine.contains(&field) {
                        mine.push(field);
                    }
                }
            }
            (_, value) => {
                outer.insert(key, value);
            }
        }
    }
    outer
}

/// The least body of `variant` a client could send, by its schema: each
/// required field its tag, its first allowed value, null where it may be,
/// or its type's least value; none where a schema gives none. A guarded
/// API reads a command's needs from it (`guarded`).
pub(super) fn sample(variant: &Object, schemas: &Object) -> Option<Value> {
    least(&Value::Object(variant.clone()), schemas, DEPTH)
}

/// The least value of `schema`; none past `depth`, or for a schema that is
/// no object (`help openapi` writes `true`, any value, as `{}`).
fn least(schema: &Value, schemas: &Object, depth: usize) -> Option<Value> {
    let depth = depth.checked_sub(1)?;
    let Value::Object(schema) = schema else {
        return None;
    };
    if let Some(value) = schema.get("const") {
        return Some(value.clone());
    }
    if let Some(values) = schema.get("enum") {
        return values.as_array()?.first().cloned();
    }
    if let Some(reference) = schema.get("$ref") {
        let name = reference.as_str()?.strip_prefix("#/components/schemas/")?;
        return least(schemas.get(name)?, schemas, depth);
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(branches) = schema.get(key) {
            let mut branches = branches.as_array()?.iter();
            return branches.find_map(|branch| least(branch, schemas, depth));
        }
    }
    let types: Vec<&str> = match schema.get("type") {
        Some(Value::String(kind)) => vec![kind],
        Some(Value::Array(kinds)) => kinds.iter().filter_map(Value::as_str).collect(),
        _ if schema.contains_key("properties") => vec!["object"],
        _ => vec!["null"],
    };
    let kind = if types.contains(&"null") {
        "null"
    } else {
        types.first()?
    };
    Some(match kind {
        "null" => Value::Null,
        "boolean" => Value::Bool(false),
        "integer" | "number" => Value::from(0),
        "string" => Value::from(""),
        "array" => Value::Array(Vec::new()),
        "object" => {
            let properties = schema.get("properties").and_then(Value::as_object);
            let mut object = Object::new();
            for field in schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let field = field.as_str()?;
                let property = properties?.get(field)?;
                object.insert(field.to_owned(), least(property, schemas, depth)?);
            }
            Value::Object(object)
        }
        _ => return None,
    })
}
