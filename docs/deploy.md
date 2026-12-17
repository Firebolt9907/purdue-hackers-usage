# Deploying the server

`phtt-server` is one binary with an embedded dashboard and a SQLite file. It needs one
persistent volume and one public https origin.

## Configuration

| Variable | Default | Meaning |
|---|---|---|
| `PUBLIC_URL` | `http://127.0.0.1:8787` | Public origin of the server |
| `BIND` | `0.0.0.0:8787` | Listen address |
| `DATABASE_PATH` | `./phtt.db` | SQLite file (the image uses `/data/phtt.db`) |
| `PHTT_CLI_CLIENT_ID`, `ID_ISSUER` | built in | Only change these when testing against another identity provider |

### Why `PUBLIC_URL` must be exact

`PUBLIC_URL` is the dashboard's OAuth identity. Purdue Hackers ID fetches
`{PUBLIC_URL}/oauth/web.json` to learn about the dashboard (the client id is that URL), and the
sign-in redirect goes back to `{PUBLIC_URL}/auth/callback`. Use the exact public https origin
with no trailing slash and no path. A mismatch makes sign-in fail with a redirect or client
metadata error. An https origin also turns on the `Secure` flag on the session cookie.

Use `https://usage.purduehackers.com` only after Purdue Hackers assigns the DNS name and TLS
works. GitHub Pages at
[jeffthepineapple.github.io/purdue-hackers-usage](https://jeffthepineapple.github.io/purdue-hackers-usage/)
hosts the install page and the CLI client metadata. It does not host the server or accept uploads.
The separate [AGY tracker](https://jeffthepineapple.github.io/purdue-hackers-antigravity-usage/)
continues to use its own storage. Do not send `phtt` events or Purdue Hackers ID credentials to it.

## Docker

```sh
docker build -t phtt-server .
docker run -d --name phtt --restart unless-stopped \
  -p 8787:8787 \
  -v phtt-data:/data \
  -e PUBLIC_URL=https://tokens.example.com \
  phtt-server
curl -fsS http://127.0.0.1:8787/healthz
```

The container runs as a non-root user, keeps data in the `/data` volume, and has a healthcheck
that calls `/healthz`. Put a TLS-terminating proxy in front of it and set `PUBLIC_URL` to the
proxy's public origin. For local work without Docker, see "Development" in the README.

## Fly.io

The repository ships a `fly.toml` (internal port 8787, volume at `/data`, `/healthz` check,
auto-stop off because the dashboard keeps SSE connections open). Run it as a single machine:
SQLite lives on one volume.

```sh
fly launch --no-deploy --copy-config --name <your-app>
fly volumes create phtt_data --region ord --size 1
fly secrets set PUBLIC_URL=https://<your-app>.fly.dev    # or edit [env] PUBLIC_URL in fly.toml
fly deploy
curl -fsS https://<your-app>.fly.dev/healthz
```

`PUBLIC_URL` is not secret, so setting it under `[env]` in `fly.toml` works as well. Pick one
place; a secret overrides `[env]`. With a custom domain, run `fly certs add <domain>` and set
`PUBLIC_URL` to `https://<domain>` before you redeploy.

## Point shipped binaries at your server

The collector's default server is compiled in from `PHTT_SERVER_URL` when the release workflow
builds it. After the server is live:

1. In the GitHub repository go to Settings, Secrets and variables, Actions, Variables.
2. Add the repository variable `PHTT_SERVER_URL` with the same value as `PUBLIC_URL`.
3. Tag a release, for example `git tag v0.1.0 && git push origin v0.1.0`.

The release workflow refuses a tag build when the variable is missing, so a release can never
default to localhost. Running the workflow by hand (`workflow_dispatch`) builds without
publishing. Binaries that are already installed keep the URL they were built with, so users upgrade
with `phtt update` or by re-running the installer.

## Back up the SQLite file

Do not copy a live database file alone. Use SQLite's online backup, which is consistent while
the server runs.

Docker:

```sh
docker exec phtt sqlite3 /data/phtt.db ".backup /data/backup.db"
docker cp phtt:/data/backup.db ./phtt-$(date +%F).db
docker exec phtt rm /data/backup.db
```

Fly:

```sh
fly ssh console -C "sqlite3 /data/phtt.db '.backup /data/backup.db'"
fly ssh sftp get /data/backup.db ./phtt-$(date +%F).db
fly ssh console -C "rm /data/backup.db"
```

Fly also snapshots volumes daily by default (`fly volumes snapshots list`). To restore, stop the
app, put the backup at `/data/phtt.db`, and start it again.
