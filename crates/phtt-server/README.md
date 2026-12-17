# phtt-server

The Purdue Hackers Usage server. It pairs collectors through Purdue Hackers ID, stores their token
usage in SQLite, and serves the dashboard (`web/`, embedded at build time) with its JSON API and
live event stream. The HTTP contract is [`docs/api.md`](../../docs/api.md).

## Build and run

```sh
cargo build -p phtt-server --release
PUBLIC_URL=https://tokens.example.org DATABASE_PATH=/data/phtt.db ./target/release/phtt-server
```

`web/` is embedded when the binary is compiled. Rebuild after changing the dashboard. A build
without `web/` serves a short placeholder page at `/`, and the API still works.

The server stops on SIGINT or SIGTERM. It closes open event streams and finishes in-flight
requests before it exits.

## Environment

| Variable | Default | Meaning |
|---|---|---|
| `PUBLIC_URL` | `http://127.0.0.1:8787` | Public origin, without a path. Sets the OAuth `client_id` (`{PUBLIC_URL}/oauth/web.json`), the redirect URI, the allowed `Origin`, and the cookie `Secure` flag (on for `https`). |
| `BIND` | `0.0.0.0:8787` | Listen address. |
| `DATABASE_PATH` | `./phtt.db` | SQLite file, opened in WAL mode. Created on first start. |
| `PHTT_CLI_CLIENT_ID` | `phtt_core::consts::CLI_CLIENT_ID` | Expected `aud` of id_tokens sent to `/api/pair`. |
| `ID_ISSUER` | `https://id.purduehackers.com/api/auth` | Expected `iss`. The JWKS, authorize, and token endpoints derive from it. |
| `PHTT_DEV_LOGIN` | `0` | `1` mounts `POST /auth/dev-login`. The server refuses to start with it unless `PUBLIC_URL` is a loopback address. |
| `CLIENT_IP_HEADER` | unset | Header that carries the real client address behind a proxy, for example `X-Forwarded-For` behind Caddy. Unset means the socket peer address. Only set it when a proxy you control always writes that header. |
| `RUST_LOG` | `info` | Log filter. Logs never include tokens, cookies, `Authorization` headers, or query strings. |

## Local development

Dev login skips ID entirely. It is for running the dashboard on your own machine.

```sh
PHTT_DEV_LOGIN=1 cargo run -p phtt-server
# In the browser console, or with curl:
curl -i -X POST http://127.0.0.1:8787/auth/dev-login \
  -H 'X-Requested-With: phtt' -H 'Content-Type: application/json' -d '{"name":"ada"}'
```

The response sets `phtt_session`. Dev login signs in as user `dev:<name>`.

To pair a collector without the real ID, run the mock ID provider beside the server. It serves an
Ed25519 JWKS, approves every authorization at once, and mints id_tokens on request.

```sh
cargo run -p phtt-server --example mock_id            # prints: mock ID issuer: http://127.0.0.1:8788
ID_ISSUER=http://127.0.0.1:8788 PHTT_DEV_LOGIN=1 cargo run -p phtt-server

ID_TOKEN=$(curl -s 'http://127.0.0.1:8788/mint?sub=dev:ada&name=ada')
curl -s http://127.0.0.1:8787/api/pair -H 'Content-Type: application/json' \
  -d "{\"id_token\":\"$ID_TOKEN\",\"device_name\":\"laptop\",\"platform\":\"linux\",\"cli_version\":\"0.1.0\"}"
```

Minting with `sub=dev:<name>` pairs the device to the same user that dev login creates, so its
usage shows on that dashboard. With the mock running, `/auth/login` also works end to end in the
browser. The mock answers the device-code grant too (`/device/code`, `/oauth2/token`).

## Behavior the contract leaves open

- Cookie-authenticated writes (`PATCH`/`DELETE /api/me`, `PATCH`/`DELETE /api/devices/{id}`,
  `POST /auth/logout`, `POST /auth/dev-login`) need the header `X-Requested-With: phtt`. When the
  request has an `Origin` header, it must equal `PUBLIC_URL`. Otherwise the answer is 403.
- `range=24h` is a rolling window. `7d` and `30d` start at UTC midnight, so `by_day` holds exactly
  7 or 30 days, today included. `all` starts at 0 and lists only days with usage.
- Ingest skips records that break a rule and does not count them in `accepted`. The rules are an
  unknown agent, an `event_id` that is empty or over 64 characters, a negative `ts_ms` or one more
  than 24 hours ahead, a token count over 2^53, and a host, provider, or model over 128 characters.
  Sources with an unknown agent are skipped too.
- Rate limits are in memory, per process. `/api/pair` allows 20 a minute per IP. `/api/ingest`
  allows 600 a minute per device token (bursts of 120) and 3000 a minute per IP.
- Sessions last 30 days. The sign-in flow cookie lasts 10 minutes.
- SSE `usage` events are one event per accepted record, sent together after each ingest call.

## Tests

```sh
cargo test -p phtt-server
```

The integration tests in `tests/api.rs` start the real router on a local port with a temporary
database and the mock ID from `tests/common/mock_id.rs`.
