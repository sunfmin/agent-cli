//! What a tool's personal fields decide (`agent-cli help operators`): what
//! a field marked personal shows of itself unrevealed, which role may
//! reveal it, and which AI models may drive a client of a server that
//! lists them.

use crate::{Refusal, permits};

/// The keyword of a field's JSON Schema that marks it personal, its value
/// the kind of what it holds: `#[schemars(extend("x-personal" = "phone"))]`.
pub const PERSONAL: &str = "x-personal";

/// The keyword of a field's JSON Schema that marks it a secret, its value
/// `true`: a credential its caller is answered once, which the audit keeps
/// [`REDACTED`], `#[schemars(extend("x-secret" = true))]`.
pub const SECRET: &str = "x-secret";

/// What a personal value of a kind with no mask of its own, free text
/// among them, shows in its place.
pub const REDACTED: &str = "[redacted]";

/// How many digits of a phone number its mask keeps, the last ones.
const PHONE_KEPT: usize = 4;

/// What `value`, a personal field of kind `kind`, shows unrevealed:
/// `phone` keeps its last 4 digits, `email` the first character of its
/// local part and its domain, `name` its first character; every other kind,
/// `text` among them, is [`REDACTED`] whole. Each masked character is a `*`,
/// and a masked value masks to itself.
pub fn mask(kind: &str, value: &str) -> String {
    match kind {
        "phone" => phone(value),
        "email" => email(value),
        "name" => name(value),
        _ => REDACTED.to_owned(),
    }
}

/// A phone number with each digit but its last 4 a `*`, its other
/// characters kept; all of them a `*` when it has no more than 4 places.
fn phone(value: &str) -> String {
    let digits = value.chars().filter(char::is_ascii_digit).count();
    let places = value
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '*')
        .count();
    let hidden = if places > PHONE_KEPT {
        digits.saturating_sub(PHONE_KEPT)
    } else {
        digits
    };
    let mut seen: usize = 0;
    let mut masked = String::new();
    for c in value.chars() {
        if c.is_ascii_digit() {
            seen = seen.saturating_add(1);
            masked.push(if seen > hidden { c } else { '*' });
        } else {
            masked.push(c);
        }
    }
    masked
}

/// An email address as the first character of its local part, `***`, and
/// its domain; [`REDACTED`] when it is not `<local>@<domain>`.
fn email(value: &str) -> String {
    let Some((local, domain)) = value.rsplit_once('@') else {
        return REDACTED.to_owned();
    };
    match local.chars().next() {
        Some(first) if !domain.is_empty() => format!("{first}***@{domain}"),
        _ => REDACTED.to_owned(),
    }
}

/// A name as its first character, each other one a `*`.
fn name(value: &str) -> String {
    let first = value.chars().next();
    first
        .into_iter()
        .chain(value.chars().skip(1).map(|_| '*'))
        .collect()
}

/// Whether an operator of role `has` may reveal personal fields, which the
/// tool lets role `needs` and the roles above it do, `roles` its own, least
/// first: refused `reveal_forbidden`, naming the role it needs.
pub fn reveals(roles: &[&str], has: &str, needs: &str) -> Result<(), Refusal> {
    permits(roles, has, needs).map_err(|_| Refusal::RevealForbidden {
        needs: needs.to_owned(),
        has: has.to_owned(),
    })
}

/// The AI models a server admits, as its configuration lists them:
/// comma-separated, each trimmed, the empty ones left out. None listed
/// admits any.
pub fn models(listed: Option<&str>) -> Vec<String> {
    let mut found = Vec::new();
    for model in listed.unwrap_or_default().split(',') {
        let model = model.trim();
        if !model.is_empty() {
            found.push(model.to_owned());
        }
    }
    found
}

/// Whether a client driven by `model`, as it declares it, may call a server
/// that admits `allowed`: any may when the list is empty; otherwise one
/// listed, and a client that declares none is refused `model_not_allowed`
/// as one not listed is.
pub fn model_allowed(allowed: &[String], model: Option<&str>) -> Result<(), Refusal> {
    if allowed.is_empty() || model.is_some_and(|model| allowed.iter().any(|known| known == model)) {
        return Ok(());
    }
    Err(Refusal::ModelNotAllowed {
        model: model.unwrap_or_default().to_owned(),
        allowed: allowed.join(", "),
    })
}
