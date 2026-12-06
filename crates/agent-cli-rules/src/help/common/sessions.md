A tool with `session` keeps its users' sessions: its login issues a short access token and a refresh token, any of its servers verifies the access token, and the refresh token is traded once for the next pair.

The capability needs a store, `db` or `postgres`, and `serve`: on Postgres every server behind the load balancer verifies, refreshes and revokes the sessions any of them issued ([serve](help:serve)).

## Issuing

- How a user proves who they are (a password, a code sent to them, another service's token) is the tool's own login command, decided in its own decision record on auth. Once it has verified the user, it has the runtime issue the user a session and answers it, `{"user", "access", "access_expires", "refresh", "refresh_expires"}`, times in milliseconds since the epoch.
- The access token is signed (HMAC-SHA256) and lasts 15 minutes: a server verifies it with the key, then reads one row of the store, its user's last revoke. The refresh token is 32 random bytes; the store keeps only its SHA-256, never the token, and it lasts 30 days. The tool may set both lifetimes.
- The login is open: the tool lists its path among its authenticator's open commands, since its caller has no token yet.

## The session command

The tool mounts the runtime's `session` command in its command tree and its `Request`, and has the runtime answer it:

- `session refresh --refresh <token>`, open: trades the token for a new pair, marking it used. The token used again is a stolen copy (RFC 9700): it is refused `refresh_reused`, and its whole chain, every refresh token since the login, the caller's newest too, is ended. Its user logs in again.
- `session logout --refresh <token>`, open, the token its proof: ends the session's chain.
- `session revoke --user <id>`: ends every session of the user, and refuses every access token issued to them up to now, on every server sharing the store. Who may revoke is `handle`'s to decide, from the caller's identity.
- Logout and revoke take `--dry-run` and are irreversible ([state](help:state)); a session issued answers `"undo": null`, since its undo, a logout, needs its refresh token, a secret no undo line carries.

Over HTTP each verb has its path, `POST /session/refresh`, `/session/logout` and `/session/revoke`, and its body is the tool's whole `Request` ([serve](help:serve)): the tool's own tag names `session`, and the session command's tag, `verb`, the subcommand, beside its flags, `--dry-run` as `"dry_run": <bool>`, false when left out. The path routes and authenticates; the body is the command `handle` takes. With the skeleton's `Request`, tagged `command`, the bodies are:

- refresh, sent with no `Authorization`, answering the shape the login does: `{"command": "session", "verb": "refresh", "refresh": "<token>"}`
- logout, sent with no `Authorization`: `{"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": false}`
- revoke, sent with `Authorization: Bearer <access>`: `{"command": "session", "verb": "revoke", "user": "<id>", "dry_run": false}`

`<name> help openapi` describes them.

The session command answers, untagged, one of two: issued, `{"user", "access", "access_expires", "refresh", "refresh_expires", "changed": true, "undo": null, "irreversible"}`, for a refresh, and ended, `{"ended", "changed", "undo", "irreversible"}`, for a logout or revoke, `"ended": 0, "changed": false` and no `undo` or `irreversible` when it ended nothing. The tool's `Answer` holds that reply as one of its kinds, ahead of any kind that would read its JSON; a refusal answers the refused shape, as every command's does.

An access token is not revoked by a logout: it admits until it expires, at most its lifetime. A revoke moves its user's "not before" to now, and a server refuses every access token issued before it.

## A client

A client, the tool's `remote` build or an app in another language, holds both tokens and keeps the session alive itself:

- On the wire, it sends each command to its path with its body, as "The session command" lists them.
- A client build takes the runtime's session command and its answers alone, with no store.
- It refreshes before `access_expires`, or on a call refused `credential_expired` and then sends that call again, once. It keeps the new refresh token at once: the old one is used up.
- One refresh at a time per session: two sent at once with the same token are a replay, and the second ends the whole chain, `refresh_reused`. A client with several calls in flight shares one refresh among them.
- A refresh refused `refresh_reused`, `bad_credential` (the session ended) or `credential_expired` (the refresh token is past its 30 days) is final: the client drops both tokens and sends its user to the login again.

## Verifying

- The runtime's bearer authenticator is the tool's authenticator ([serve](help:serve)), given the tool's open commands, such as `/login`: its identity is the user an access token in `Authorization: Bearer <access>` names, and none for a caller of an open command. `/session/refresh` and `/session/logout` are open without being listed.
- A missing token is refused `no_credential`, an expired one `credential_expired`, and a forged, unknown-key or revoked one `bad_credential`, each 401.

## Keys

- The signing keys come from the environment, `<NAME>_SESSION_KEYS`, out of the tool's secrets (its optokens profile): `<id>=<key>`, comma-separated, each key at least 32 random bytes in base64 (`openssl rand -base64 32`). Without it the sessions are refused `no_session_keys`; a malformed list `bad_session_keys`.
- The first key signs and every key verifies, the token naming its key's id. To rotate, put the new key first and keep the old after it until the access tokens it signed have expired, then drop it; every server gets the same list.

## The store

- The session tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`: `session_refresh`, one row per refresh token, by hash, with its chain, user, expiry and whether it was used or ended, and `session_revoked`, each revoked user's "not before". Expired rows are dropped as sessions are issued.
- A refresh locks the token's row before it decides, so two servers given the same token at once rotate it once and see the second as the replay.
