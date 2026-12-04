# A session is a signed access token and a refresh token rotated in the store

iMealAgent's production backend (the owner, 2026-12-04, Q13): a user's session is an agent-cli capability, the same for every agent-cli tool that serves people. Its servers run behind a load balancer, many at once, so a session must be verified by any of them without asking the one that issued it, and a revoke must still take effect. Its clients are phones, which RFC 9700 asks to rotate their refresh tokens and to detect a replay.

So the runtime has a feature `session`, beside a store and `serve`:

- **The access token** is `<key id>.<claims>.<signature>`, HMAC-SHA256 over base64url claims `{"sub", "iat", "exp"}`, lasting 15 minutes. A server checks it with the key, then reads one row: its user's "not before", which a revoke moves to now. A revoked access token is refused at once; one only logged out admits until it expires.
- **The refresh token** is 32 random bytes, kept only as its SHA-256. `session refresh` locks its row, marks it used and keeps the next of its chain; a token used again is a stolen copy, and its whole chain is ended, `refresh_reused`.
- **The keys** are `<NAME>_SESSION_KEYS`, `<id>=<key>`, the first signing and every one verifying, so a key rotates by going first and the old one leaves once its tokens expired.
- **`session::Bearer`** is the `Authenticator`, its identity the user's id, `None` for an open command; `session refresh` and `session logout` are open, the refresh token their proof.

How a user proves who they are stays the tool's: its login verifies, then calls `Sessions::issue`. The skeleton's `login` pattern verifies no one, so only the operator runs it, in its own process.

## Considered Options

- **Opaque access tokens looked up in the store**: one row per request either way, but the token itself proves nothing without the store, and every expiry is a write.
- **JWT through a library**: the format's choices (algorithms, headers) are attack surface a tool never uses; the runtime signs and verifies one shape, with one algorithm.
- **No store read on verify, revocation by expiry alone**: a revoked user would keep calling for up to 15 minutes; the brief asks a revoke to take effect.
- **Ending the access tokens of a replayed chain too**: each access token would carry its chain and each request read it; the access token's short life bounds it, as RFC 9700 allows.

## Consequences

The skeleton's version is 11: `agent-cli new --with session` brings `serve`, and `db` unless it has `postgres`; its server is guarded, its client sends `--token` (`<NAME>_TOKEN`) on every command, streams too (`stream::call_with`). The gate's Postgres sample has `session`.
