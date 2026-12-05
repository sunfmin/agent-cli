A tool with `session` keeps its users' sessions: its login issues a short access token and a refresh token, any of its servers verifies the access token, and the refresh token is traded once for the next pair.

The capability needs a store, `db` or `postgres`, and `serve`: on Postgres every server behind the load balancer verifies, refreshes and revokes the sessions any of them issued ([serve](help:serve)).

## Issuing

- How a user proves who they are (a password, a code sent to them, another service's token) is the tool's own login command, decided in its own decision record on auth. Once it has verified the user, it calls `Sessions::issue(user)` and answers the session it returns, `{"user", "access", "access_expires", "refresh", "refresh_expires"}`, times in milliseconds since the epoch.
- The access token is signed (HMAC-SHA256) and lasts 15 minutes: a server verifies it with the key, then reads one row of the store, its user's last revoke. The refresh token is 32 random bytes; the store keeps only its SHA-256, never the token, and it lasts 30 days. `Sessions::lasting(access, refresh)` sets both.
- The login is open: the tool lists its path among `Bearer`'s open commands, since its caller has no token yet.

## The session command

The tool mounts the runtime's `session` command, `SessionCommand`, as `Session(SessionCommand)` in its clap tree and its `Request`, and answers it with `Sessions::answer`:

- `session refresh --refresh <token>`, open: trades the token for a new pair, marking it used. The token used again is a stolen copy (RFC 9700): it is refused `refresh_reused`, and its whole chain, every refresh token since the login, the caller's newest too, is ended. Its user logs in again.
- `session logout --refresh <token>`, open, the token its proof: ends the session's chain.
- `session revoke --user <id>`: ends every session of the user, and refuses every access token issued to them up to now, on every server sharing the store. Who may revoke is `handle`'s to decide, from the caller's identity.
- Served, each is `POST /session/<verb>` ([serve](help:serve)), its body the tool's whole `Request`: the tool's own tag names `session`, and `SessionCommand`'s tag, `verb`, the subcommand, beside its flags. With the tool's `Request` tagged `command`, a refresh is `{"command": "session", "verb": "refresh", "refresh": "<token>"}`, a logout `{"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": true}`, a revoke `{"command": "session", "verb": "revoke", "user": "<id>"}`; `dry_run` is a bool, false when left out. The path routes and authenticates; the body is the command `handle` takes. A client in Rust sends `Request::Session(SessionCommand::Refresh { refresh })` with `serve::call`, and takes the feature `session-command` alone, without a store.
- Logout and revoke take `--dry-run` and are irreversible ([state](help:state)); a session issued answers `"undo": null`, since its undo, a logout, needs its refresh token, a secret no undo line carries.

Over HTTP each verb has its path, `POST /session/refresh`, `/session/logout` and `/session/revoke`, and its body is the tool's `Request` with `SessionCommand` in it ([serve](help:serve)). `SessionCommand` is tagged by `verb`, its flags its fields, `--dry-run` as `"dry_run": <bool>`; in a `Request` tagged `command` the bodies are:

- `{"command": "session", "verb": "refresh", "refresh": "<token>"}`
- `{"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": false}`
- `{"command": "session", "verb": "revoke", "user": "<id>", "dry_run": false}`, sent with `Authorization: Bearer <access>`.

`Sessions::answer` answers a `Reply`, untagged: `Issued`, `{"user", "access", "access_expires", "refresh", "refresh_expires", "changed": true, "undo": null, "irreversible"}`, for a refresh, and `Ended`, `{"ended", "changed", "undo", "irreversible"}`, for a logout or revoke, `"ended": 0, "changed": false` and no `undo` or `irreversible` when it ended nothing. The tool's `Answer` holds `Reply` as a variant, `Session(Reply)`, ahead of any variant that would read its JSON; a refusal answers the refused shape, as every command's does.

An access token is not revoked by a logout: it admits until it expires, at most its lifetime. A revoke moves its user's "not before" to now, and a server refuses every access token issued before it.

## A client

A client, the tool's `remote` build or an app in another language, holds both tokens and keeps the session alive itself:

- On the wire, `session refresh` is `POST /session/refresh`, sent with no `Authorization`, its body the tool's `Request`: under the skeleton's `#[serde(tag = "command")]`, `{"command": "session", "verb": "refresh", "refresh": "<token>"}`. It answers the same shape the login does. `session logout` is `POST /session/logout`, `{"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": false}`, and `session revoke` `POST /session/revoke`, `{"command": "session", "verb": "revoke", "user": "<id>", "dry_run": false}`, sent with `Authorization: Bearer <access>`; `dry_run` may be left out, and is then false. `<name> help openapi` describes them ([serve](help:serve)).
- The tool's `Request` holds the variant `Session(SessionCommand)`, `SessionCommand` tagged `verb`; its `Answer`, untagged, holds `Session(Reply)` ahead of any variant that would read its JSON, with `From<Reply>` so `Sessions::answer(command)` answers it, `Reply` being `Issued(Issued)` or `Ended(Ended)`.
- A Rust client takes the runtime's feature `session-command` alone, the command and its answers, `Issued` and `Ended`, with no store, and sends `Request::Session(SessionCommand::Refresh { refresh })` with `serve::call`.
- It refreshes before `access_expires`, or on a call refused `credential_expired` and then sends that call again, once. It keeps the new refresh token at once: the old one is used up.
- One refresh at a time per session: two sent at once with the same token are a replay, and the second ends the whole chain, `refresh_reused`. A client with several calls in flight shares one refresh among them.
- A refresh refused `refresh_reused`, `bad_credential` (the session ended) or `credential_expired` (the refresh token is past its 30 days) is final: the client drops both tokens and sends its user to the login again.

## Verifying

- `Sessions::bearer(&["/login"])` is the tool's `Authenticator` ([serve](help:serve)): its identity is `Option<String>`, the user an access token in `Authorization: Bearer <access>` names, and `None` for a caller of an open command. `/session/refresh` and `/session/logout` are open without being listed.
- A missing token is refused `no_credential`, an expired one `credential_expired`, and a forged, unknown-key or revoked one `bad_credential`, each 401.

## Keys

- The signing keys come from the environment, `<NAME>_SESSION_KEYS`, out of the tool's secrets (its optokens profile): `<id>=<key>`, comma-separated, each key at least 32 random bytes in base64 (`openssl rand -base64 32`). Without it the sessions are refused `no_session_keys`; a malformed list `bad_session_keys`.
- The first key signs and every key verifies, the token naming its key's id. To rotate, put the new key first and keep the old after it until the access tokens it signed have expired, then drop it; every server gets the same list.

## The store

- The session tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`: `session_refresh`, one row per refresh token, by hash, with its chain, user, expiry and whether it was used or ended, and `session_revoked`, each revoked user's "not before". Expired rows are dropped as sessions are issued.
- A refresh locks the token's row before it decides, so two servers given the same token at once rotate it once and see the second as the replay.
