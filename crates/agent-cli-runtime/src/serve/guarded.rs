//! What `help openapi` says of a guarded server ([`Api::guarded`]): the
//! credential each of its commands takes, none for an open one, and with
//! operators the least role each needs, read from the tool's own
//! [`crate::operator::Operated::needs`] of a body of that command.

use serde_json::{Map, Value, json};

use crate::{File, Kind, Needs, OCTETS, file};

/// A credential a guarded server takes, as `help openapi` declares it.
#[derive(Clone, Copy)]
pub enum Scheme {
    /// An operator's, `X-Operator-Token` ([`crate::operator`]); the
    /// function answers the needs of a command's request given as JSON,
    /// [`crate::operator::needs_of`] of the tool's `Request`.
    #[cfg(feature = "operator-command")]
    Operator(fn(&Value) -> Option<Needs>),
    /// A user's access token, `Authorization: Bearer <token>`
    /// ([`crate::session`]): `session refresh` and `session logout` are
    /// open beside the paths the API names.
    Bearer,
}

impl Scheme {
    /// Its name among the document's security schemes, and its scheme.
    fn declared(self) -> (&'static str, Value) {
        match self {
            #[cfg(feature = "operator-command")]
            Scheme::Operator(_) => (
                "operator",
                json!({ "type": "apiKey", "in": "header", "name": crate::operator::TOKEN_HEADER }),
            ),
            Scheme::Bearer => ("bearer", json!({ "type": "http", "scheme": "bearer" })),
        }
    }

    /// The paths it opens itself.
    fn open(self) -> &'static [&'static str] {
        match self {
            #[cfg(feature = "operator-command")]
            Scheme::Operator(_) => &[],
            Scheme::Bearer => &crate::SESSION_OPEN,
        }
    }

    /// What answers a command's needs from its body, when it has roles.
    fn roles(self) -> Option<fn(&Value) -> Option<Needs>> {
        match self {
            #[cfg(feature = "operator-command")]
            Scheme::Operator(needs) => Some(needs),
            Scheme::Bearer => None,
        }
    }
}

/// The credentials a guarded server takes, and the paths open to anyone.
#[derive(Clone, Default)]
pub(super) struct Security {
    /// Each scheme by its name, as `securitySchemes` declares it.
    declared: Map<String, Value>,
    /// An operation's `security`: any one of them.
    any: Vec<Value>,
    /// What answers a command's needs, with operators.
    roles: Option<fn(&Value) -> Option<Needs>>,
    open: Vec<String>,
}

impl Security {
    /// Takes any of `schemes`, every path in `open` and those the schemes
    /// open themselves taking none.
    pub(super) fn new(schemes: &[Scheme], open: &[&str]) -> Security {
        let opened = schemes.iter().flat_map(|scheme| scheme.open().iter());
        let declared = schemes.iter().map(|scheme| scheme.declared());
        Security {
            any: declared
                .clone()
                .map(|(name, _)| json!({ name: [] }))
                .collect(),
            declared: declared
                .map(|(name, scheme)| (name.to_owned(), scheme))
                .collect(),
            roles: schemes.iter().find_map(|scheme| scheme.roles()),
            open: open.iter().chain(opened).map(ToString::to_string).collect(),
        }
    }

    /// The document's `securitySchemes`, none when nothing is guarded.
    pub(super) fn schemes(&self) -> Option<Value> {
        (!self.declared.is_empty()).then(|| Value::Object(self.declared.clone()))
    }

    /// Writes into `operation`, the command at `path` whose body may be
    /// `body`, its file parameters `files`, the credentials it takes, any one
    /// of them, and the least role it needs; nothing for an open path.
    pub(super) fn secure(
        &self,
        path: &str,
        body: Option<&Value>,
        files: &[String],
        operation: &mut Value,
    ) {
        if self.any.is_empty() || self.open.iter().any(|open| open == path) {
            return;
        }
        operation["security"] = Value::Array(self.any.clone());
        let needs = self
            .roles
            .zip(body)
            .and_then(|(roles, body)| needs_of(roles, body, files));
        if let Some(needs) = needs {
            operation["x-role"] = json!(needs.role);
            operation["description"] = json!(described(needs));
        }
    }
}

/// What `roles` answers of `body`, a body of a command whose file
/// parameters are `files`: each file it names given to it empty, as a
/// server gives it the file its part held.
fn needs_of(roles: fn(&Value) -> Option<Needs>, body: &Value, files: &[String]) -> Option<Needs> {
    let mut body = body.clone();
    let mut received = Vec::new();
    for part in files {
        if body.get(part).is_some_and(Value::is_string) {
            body[part] = json!(part);
            received.push(File {
                part: part.clone(),
                name: part.clone(),
                content_type: OCTETS.to_owned(),
                bytes: Vec::new(),
            });
        }
    }
    file::receiving(received, || roles(&body))
}

/// What a command's needs say to its caller.
fn described(needs: Needs) -> String {
    let kind = match needs.kind {
        Kind::Read => "a read",
        Kind::Write => "a write, a row of the audit",
        Kind::Irreversible => {
            "irreversible: without `--confirm <plan_id>` it answers its plan and runs nothing; a row of the audit"
        }
    };
    format!("Needs the role `{}` or one above it; {kind}.", needs.role)
}
