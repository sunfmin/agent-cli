//! Issuing and verifying operators' credentials, checking each command
//! against its caller's role, planning and confirming the irreversible
//! ones, and appending every write to the audit: [`Operators`], in the
//! tool's store, and [`Guard`], the authenticator of its server. What it
//! decides is in the pure crate.
//!
//! A credential is 32 random bytes in base64url after `op_`; the store
//! holds only its SHA-256. A plan's id is 16 random bytes in base64url.

#[cfg(feature = "db")]
use std::path::PathBuf;
use std::{path::Path, time::Duration};

use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use super::{
    AI_MODEL_HEADER, AI_SESSION_HEADER, Audit, Credentials, Held, ISSUED_IRREVERSIBLE, Issued,
    Mode, Operated, Operator, OperatorCommand, Planned, REVEAL_HEADER, REVOKED_IRREVERSIBLE, Reply,
    Revoked, Row, TOKEN_HEADER, ai_model, ai_session,
    personal::audited,
    redact,
    sql::{Param, Sql, rows},
};
use crate::{
    Credential, HeldPlan, Kind, OPERATOR_MS, Outcome, PLAN_MS, Plan, ROLES, Refusal, Refused, Undo,
    admits_operator, confirms, env_name, expiry, known_role, model_allowed, models, permits,
    reveals,
    serve::{Authenticator, Headers},
    summary_len,
    token::{fresh_token, hash, now},
};

/// Where the store is.
#[derive(Clone, Debug)]
enum Place {
    #[cfg(feature = "db")]
    Sqlite(PathBuf),
    #[cfg(feature = "postgres")]
    Postgres(String),
}

/// A tool's operators, in its store: what its `operator` command answers,
/// what its [`Guard`] verifies, and what [`Operators::dispatch`] checks
/// every command against. Clone it to each server thread: it holds where
/// the store is, never a connection.
#[derive(Clone)]
pub struct Operators {
    name: String,
    place: Place,
    steps: &'static [&'static str],
    roles: &'static [&'static str],
    plan_ms: i64,
    reveal_role: Option<&'static str>,
    models: Vec<String>,
}

impl Operators {
    /// Tool `name`'s operators in its SQLite store, found as
    /// [`crate::db::Store::open`] finds it from `db` and migrated by
    /// `steps`, then by the operator tables' own steps; its roles
    /// [`ROLES`] until [`Operators::with_roles`] says.
    #[cfg(feature = "db")]
    pub fn new(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
    ) -> Result<Operators, Refusal> {
        let place = Place::Sqlite(crate::db::Store::path(name, db)?);
        Ok(Operators::at(name, place, steps))
    }

    /// Tool `name`'s operators in its Postgres store, at the connection
    /// string [`crate::pg::Store::url`] finds from `db`, otherwise as
    /// [`Operators::new`]: every server sharing the store verifies the
    /// credentials and confirms the plans any of them issued.
    #[cfg(feature = "postgres")]
    pub fn postgres(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
    ) -> Result<Operators, Refusal> {
        let place = Place::Postgres(crate::pg::Store::url(name, db)?);
        Ok(Operators::at(name, place, steps))
    }

    fn at(name: &str, place: Place, steps: &'static [&'static str]) -> Operators {
        Operators {
            name: name.to_owned(),
            place,
            steps,
            roles: &ROLES,
            plan_ms: PLAN_MS,
            reveal_role: None,
            models: models(std::env::var(env_name(name, "AI_MODELS")).ok().as_deref()),
        }
    }

    /// The same operators, the personal fields of an answer revealed to
    /// `role` and the roles above it: the tool's highest unless it says.
    pub fn revealing_to(mut self, role: &'static str) -> Operators {
        self.reveal_role = Some(role);
        self
    }

    /// The same operators, admitting only the clients driven by one of
    /// `models`, in place of those `<NAME>_AI_MODELS` lists (comma-separated;
    /// none listed admits any).
    pub fn admitting_models(mut self, models: &[&str]) -> Operators {
        self.models = models.iter().map(|model| (*model).to_owned()).collect();
        self
    }

    /// The same operators, `roles` the tool's own, least first, each
    /// admitting what the ones before it admit. Its last is the role the
    /// `operator` command needs, in place of `admin`, and a local run's.
    pub fn with_roles(mut self, roles: &'static [&'static str]) -> Operators {
        self.roles = roles;
        self
    }

    /// The same operators, a plan confirmable for `lasting` (5 minutes
    /// unless it says).
    pub fn planning_for(mut self, lasting: Duration) -> Operators {
        self.plan_ms = i64::try_from(lasting.as_millis()).unwrap_or(i64::MAX);
        self
    }

    /// Who runs a command in this process, on the host that holds the
    /// store: `local:<user>`, the login of this machine, with the tool's
    /// highest role, and the AI session `<NAME>_AI_SESSION` names.
    pub fn local(&self) -> Operator {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_default();
        Operator {
            name: format!("local:{user}"),
            role: self.top().to_owned(),
            ai_session: ai_session(&self.name),
            ai_model: ai_model(&self.name),
            reveal: false,
        }
    }

    /// Issues `operator` a credential of `role`, one of the tool's,
    /// admitting for `lasting`.
    pub fn issue(&self, operator: &str, role: &str, lasting: Duration) -> Result<Issued, Refusal> {
        known_role(self.roles, role)?;
        let now = now();
        let token = format!("op_{}", fresh_token(32)?);
        let lasting = i64::try_from(lasting.as_millis()).unwrap_or(OPERATOR_MS);
        let expires = expiry(now, lasting);
        self.store()?.write(
            "INSERT INTO operator_credential (hash, operator, role, issued, expires) \
             VALUES ($1, $2, $3, $4, $5)",
            &[
                Param::Text(&hash(&token)),
                Param::Text(operator),
                Param::Text(role),
                Param::Int(now),
                Param::Int(expires),
            ],
        )?;
        Ok(Issued {
            operator: operator.to_owned(),
            role: role.to_owned(),
            token,
            expires,
            changed: true,
            undo: Undo::Irreversible,
            irreversible: ISSUED_IRREVERSIBLE.to_owned(),
        })
    }

    /// The operator `token`, a credential, was issued to, and their role,
    /// if it admits now: issued, not revoked, not expired.
    pub fn verify(&self, token: &str) -> Result<(String, String), Refusal> {
        let found = rows(
            &mut *self.store()?,
            "SELECT operator, role, expires, revoked FROM operator_credential WHERE hash = $1",
            &[Param::Text(&hash(token))],
            |row| {
                let held = Credential {
                    expires: row.int(2),
                    revoked: row.bool(3),
                };
                (row.text(0), row.text(1), held)
            },
        )?;
        let Some((operator, role, held)) = found.into_iter().next() else {
            return Err(Refusal::BadCredential {
                message: String::from("no operator was issued this credential"),
            });
        };
        admits_operator(held, now())?;
        Ok((operator, role))
    }

    /// Revokes every live credential of `operator`, or with `dry_run` says
    /// how many it would.
    pub fn revoke(&self, operator: &str, dry_run: bool) -> Result<Revoked, Refusal> {
        let mut store = self.store()?;
        let revoked = if dry_run {
            let live = rows(
                &mut *store,
                "SELECT count(*) FROM operator_credential WHERE operator = $1 AND NOT revoked",
                &[Param::Text(operator)],
                |row| row.int(0),
            )?;
            u64::try_from(live.first().copied().unwrap_or_default()).unwrap_or(0)
        } else {
            store.write(
                "UPDATE operator_credential SET revoked = true WHERE operator = $1 AND NOT revoked",
                &[Param::Text(operator)],
            )?
        };
        let changed = revoked > 0;
        Ok(Revoked {
            revoked,
            changed,
            undo: if changed {
                Undo::Irreversible
            } else {
                Undo::Unchanged
            },
            irreversible: changed.then(|| REVOKED_IRREVERSIBLE.to_owned()),
        })
    }

    /// Every credential, never its token.
    pub fn credentials(&self) -> Result<Credentials, Refusal> {
        let credentials = rows(
            &mut *self.store()?,
            "SELECT operator, role, issued, expires, revoked FROM operator_credential \
             ORDER BY operator, issued",
            &[],
            |row| Held {
                operator: row.text(0),
                role: row.text(1),
                issued: row.int(2),
                expires: row.int(3),
                revoked: row.bool(4),
            },
        )?;
        Ok(Credentials { credentials })
    }

    /// The audit, newest first, at most `limit` rows, only `operator`'s
    /// when it names one.
    pub fn audit(&self, operator: Option<&str>, limit: u32) -> Result<Audit, Refusal> {
        let rows = rows(
            &mut *self.store()?,
            "SELECT at, operator, role, ai_session, command, request, answer, plan, revealed \
             FROM operator_audit WHERE ($1 = '' OR operator = $1) ORDER BY id DESC LIMIT $2",
            &[
                Param::Text(operator.unwrap_or_default()),
                Param::Int(i64::from(limit)),
            ],
            |row| Row {
                at: row.int(0),
                who: row.text(1),
                role: row.text(2),
                ai_session: row.maybe(3),
                command: row.text(4),
                request: row.text(5),
                answer: row.text(6),
                plan: row.maybe(7),
                revealed: row.bool(8),
            },
        )?;
        Ok(Audit { rows })
    }

    /// Answers an `operator` command in `mode`: a plan of a revoke revokes
    /// nothing. Its refusal is the tool's `Answer`.
    pub fn answer<A: From<Reply> + From<Refused>>(
        &self,
        command: OperatorCommand,
        mode: Mode,
    ) -> A {
        let answered = match command {
            OperatorCommand::Issue {
                operator,
                role,
                days,
            } => self
                .issue(
                    &operator,
                    &role,
                    Duration::from_secs(u64::from(days) * 86_400),
                )
                .map(Reply::Issued),
            OperatorCommand::Revoke { operator, .. } => self
                .revoke(&operator, mode == Mode::Plan)
                .map(Reply::Revoked),
            OperatorCommand::List => self.credentials().map(Reply::Credentials),
            OperatorCommand::Audit { operator, limit } => {
                self.audit(operator.as_deref(), limit).map(Reply::Audit)
            }
        };
        match answered {
            Ok(reply) => A::from(reply),
            Err(refusal) => A::from(Refused::from(refusal)),
        }
    }

    /// Answers `request`, the command at `command` (its path,
    /// `/<command>/<subcommand>`), called by `by`, with `handle`, once its
    /// [`Operated::needs`] allow it: a role below the one it needs is
    /// refused `role_needed`. An irreversible command without `--confirm`
    /// is run as a [`Mode::Plan`] and answers that plan and its id; with
    /// it, the plan is run again and, if the same operator, command,
    /// request and plan still hold within its time, and it ran never
    /// before, the command runs.
    ///
    /// A client driven by a model these operators do not admit is refused
    /// `model_not_allowed` before anything runs. The answer's personal
    /// fields, those `A` marks, are masked ([`redact`]) unless `by` asked
    /// to reveal them: a role that may is answered them whole, and one that
    /// may not is refused `reveal_forbidden`. Every call of a write, and
    /// every call that asked to reveal, answered or refused, is appended to
    /// the audit with its answer masked, its secrets (those `A` marks
    /// [`crate::SECRET`], an issued credential's token among them) too; one
    /// that cannot be is logged, one JSON line on stderr.
    pub fn dispatch<Q, A, H>(&self, by: &Operator, command: &str, mut request: Q, handle: H) -> A
    where
        Q: Operated + Serialize + Clone,
        A: Serialize + DeserializeOwned + JsonSchema + Outcome + From<Reply> + From<Refused>,
        H: Fn(Q, Mode) -> A,
    {
        let needs = request.needs();
        let confirm = request.confirm();
        let json = serde_json::to_string(&request).unwrap_or_default();
        let mut plan = confirm.clone();
        // Whether the answer is given whole: a reveal its role admits, of a
        // command that ran.
        let mut revealed = false;
        let reveal = if by.reveal {
            reveals(self.roles, &by.role, self.reveal_role.unwrap_or(self.top()))
        } else {
            Ok(())
        };
        let answered = model_allowed(&self.models, by.ai_model.as_deref())
            .and_then(|()| permits(self.roles, &by.role, needs.role))
            .and(reveal)
            .and_then(|()| {
                revealed = by.reveal;
                if needs.kind != Kind::Irreversible {
                    return Ok(handle(request, Mode::Run));
                }
                // A confirm plans and runs the request; a plan only plans it.
                let (planning, running) = match confirm {
                    None => (request, None),
                    Some(_) => (request.clone(), Some(request)),
                };
                let planned = handle(planning, Mode::Plan);
                if planned.exit_code() != 0 {
                    return Ok(planned);
                }
                let planned = serde_json::to_value(&planned).unwrap_or_default();
                let given = Plan {
                    operator: by.name.clone(),
                    command: command.to_owned(),
                    request: hash(&json),
                    plan: hash(&planned.to_string()),
                };
                match (&confirm, running) {
                    (Some(id), Some(request)) => {
                        self.take(id, &given)?;
                        Ok(handle(request, Mode::Run))
                    }
                    _ => {
                        let answer = self.plan(&given, planned)?;
                        plan = Some(answer.plan_id.clone());
                        Ok(A::from(Reply::Planned(answer)))
                    }
                }
            });
        let answer = answered.unwrap_or_else(|refusal| A::from(Refused::from(refusal)));
        let whole = serde_json::to_value(&answer).unwrap_or_default();
        let mut masked = whole.clone();
        redact::<A>(&mut masked);
        if needs.audited() || by.reveal {
            let mut kept = masked.clone();
            audited::<A>(&mut kept);
            self.append(by, command, &json, &kept, plan.as_deref(), revealed);
        }
        if revealed || masked == whole {
            return answer;
        }
        serde_json::from_value(masked).unwrap_or_else(|error| {
            let refusal = Refusal::Unredactable {
                message: error.to_string(),
            };
            A::from(Refused::from(refusal))
        })
    }

    /// The authenticator of a server whose tool has these operators: a
    /// caller is the operator its `X-Operator-Token` names, and the
    /// commands at `open` are any caller's.
    pub fn guard(self, open: &[&'static str]) -> Guard {
        Guard {
            operators: self,
            open: open.to_vec(),
        }
    }

    /// Keeps `given` as a plan whose answer is `planned`, and answers it
    /// with its id; plans past their time are dropped.
    fn plan(&self, given: &Plan, planned: Value) -> Result<Planned, Refusal> {
        let now = now();
        // Prefixed, as a credential is: base64url may start with `-`, which
        // `--confirm <id>` would read as a flag.
        let id = format!("plan_{}", fresh_token(16)?);
        let expires = expiry(now, self.plan_ms);
        let mut store = self.store()?;
        store.write(
            "DELETE FROM operator_plan WHERE expires <= $1",
            &[Param::Int(now)],
        )?;
        store.write(
            "INSERT INTO operator_plan (id, operator, command, request, plan, expires) \
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[
                Param::Text(&id),
                Param::Text(&given.operator),
                Param::Text(&given.command),
                Param::Text(&given.request),
                Param::Text(&given.plan),
                Param::Int(expires),
            ],
        )?;
        Ok(Planned {
            plan: planned,
            confirm: format!("--confirm {id}"),
            plan_id: id,
            plan_expires: expires,
            changed: false,
        })
    }

    /// Marks the plan `id` run, if `given` confirms it now; of two confirms
    /// at once, one marks it, and the other is refused `plan_used`.
    fn take(&self, id: &str, given: &Plan) -> Result<(), Refusal> {
        let mut store = self.store()?;
        let held = rows(
            &mut *store,
            "SELECT operator, command, request, plan, expires, used FROM operator_plan \
             WHERE id = $1",
            &[Param::Text(id)],
            |row| HeldPlan {
                planned: Plan {
                    operator: row.text(0),
                    command: row.text(1),
                    request: row.text(2),
                    plan: row.text(3),
                },
                expires: row.int(4),
                used: row.bool(5),
            },
        )?
        .into_iter()
        .next();
        confirms(id, held.as_ref(), given, now())?;
        let taken = store.write(
            "UPDATE operator_plan SET used = true WHERE id = $1 AND NOT used",
            &[Param::Text(id)],
        )?;
        if taken == 0 {
            return Err(Refusal::PlanUsed {
                plan: id.to_owned(),
            });
        }
        Ok(())
    }

    /// Appends a call to the audit: `by` called `command` with `request`,
    /// answered `answer`, its personal fields and secrets masked, of the plan `plan`,
    /// and whether it was `revealed` whole.
    fn append(
        &self,
        by: &Operator,
        command: &str,
        request: &str,
        answer: &Value,
        plan: Option<&str>,
        revealed: bool,
    ) {
        let answer = answer.to_string();
        let summary = &answer[..summary_len(&answer)];
        let at = now();
        let appended = self.store().and_then(|mut store| {
            store.write(
                "INSERT INTO operator_audit \
                 (at, operator, role, ai_session, command, request, answer, plan, revealed) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                &[
                    Param::Int(at),
                    Param::Text(&by.name),
                    Param::Text(&by.role),
                    Param::Maybe(by.ai_session.as_deref()),
                    Param::Text(command),
                    Param::Text(request),
                    Param::Text(summary),
                    Param::Maybe(plan),
                    Param::Bool(revealed),
                ],
            )
        });
        if let Err(refusal) = appended {
            let line = serde_json::json!({
                "audit_failed": refusal.message(),
                "at": at,
                "who": by.name,
                "command": command,
                "request": request,
            });
            eprintln!("{line}");
        }
    }

    /// The tool's highest role.
    fn top(&self) -> &'static str {
        self.roles.last().copied().unwrap_or(ROLES[2])
    }

    /// Its store, open: one connection, held for one read or write.
    fn store(&self) -> Result<Box<dyn Sql>, Refusal> {
        Ok(match &self.place {
            #[cfg(feature = "db")]
            Place::Sqlite(path) => {
                Box::new(crate::db::Store::open(&self.name, Some(path), self.steps)?)
            }
            #[cfg(feature = "postgres")]
            Place::Postgres(url) => Box::new(crate::pg::Store::open(
                &self.name,
                Some(Path::new(url)),
                self.steps,
            )?),
        })
    }
}

/// The authenticator of a server whose tool has [`Operators`]: a caller is
/// `Some(operator)`, the one its `X-Operator-Token` names, with the AI
/// session its `X-AI-Session` names; a caller of an open command is `None`.
#[derive(Clone)]
pub struct Guard {
    operators: Operators,
    open: Vec<&'static str>,
}

impl Authenticator for Guard {
    type Identity = Option<Operator>;

    fn open(&self) -> &[&str] {
        &self.open
    }

    fn anyone(&self) -> Option<Operator> {
        None
    }

    fn authenticate(&self, headers: &Headers<'_>) -> Result<Option<Operator>, Refusal> {
        let token = headers.get(TOKEN_HEADER).ok_or(Refusal::NoCredential)?;
        let (name, role) = self.operators.verify(token)?;
        Ok(Some(Operator {
            name,
            role,
            ai_session: headers.get(AI_SESSION_HEADER).map(str::to_owned),
            ai_model: headers.get(AI_MODEL_HEADER).map(str::to_owned),
            reveal: headers.get(REVEAL_HEADER) == Some("true"),
        }))
    }
}
