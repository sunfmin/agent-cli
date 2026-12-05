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
- Logout and revoke take `--dry-run` and are irreversible ([state](help:state)); a session issued answers `"undo": null`, since its undo, a logout, needs its refresh token, a secret no undo line carries.

An access token is not revoked by a logout: it admits until it expires, at most its lifetime. A revoke moves its user's "not before" to now, and a server refuses every access token issued before it.

## From a client

A client of the server, in any language (a mobile app's, for one), calls each verb as `POST /session/<verb>`, `Content-Type: application/json`, its body the tool's `Request` ([serve](help:serve)):

- Refresh, with no `Authorization`: `{"command": "session", "verb": "refresh", "refresh": "<token>"}`. It answers 200 and the next session, `{"user", "access", "access_expires", "refresh", "refresh_expires", "changed": true, "undo": null, "irreversible"}`; the client keeps the new refresh token and drops the old one, which is used up.
- Logout, with no `Authorization`: `{"command": "session", "verb": "logout", "refresh": "<token>"}`, `"dry_run": true` to only see it. It answers `{"ended", "changed", "undo": null, "irreversible"}`.
- Revoke, with the caller's access token: `{"command": "session", "verb": "revoke", "user": "<id>"}`.
- A refused refresh is 401, the refused shape ([output](help:output)): `refresh_reused` for a refresh token used before, whose chain is now ended, `credential_expired` for one expired, and `bad_credential` for one ended or unknown. On any of them, the client logs its user in again. When another call is refused `credential_expired` for its access token, the client refreshes, then calls again with the new access token.

## Verifying

- `Sessions::bearer(&["/login"])` is the tool's `Authenticator` ([serve](help:serve)): its identity is `Option<String>`, the user an access token in `Authorization: Bearer <access>` names, and `None` for a caller of an open command. `/session/refresh` and `/session/logout` are open without being listed.
- A missing token is refused `no_credential`, an expired one `credential_expired`, and a forged, unknown-key or revoked one `bad_credential`, each 401.

## Keys

- The signing keys come from the environment, `<NAME>_SESSION_KEYS`, out of the tool's secrets (its optokens profile): `<id>=<key>`, comma-separated, each key at least 32 random bytes in base64 (`openssl rand -base64 32`). Without it the sessions are refused `no_session_keys`; a malformed list `bad_session_keys`.
- The first key signs and every key verifies, the token naming its key's id. To rotate, put the new key first and keep the old after it until the access tokens it signed have expired, then drop it; every server gets the same list.

## The store

- The session tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`: `session_refresh`, one row per refresh token, by hash, with its chain, user, expiry and whether it was used or ended, and `session_revoked`, each revoked user's "not before". Expired rows are dropped as sessions are issued.
- A refresh locks the token's row before it decides, so two servers given the same token at once rotate it once and see the second as the replay.
