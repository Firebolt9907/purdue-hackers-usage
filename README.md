# Purdue Hackers · Antigravity Usage (`tokenpulse`)

Run `python3 tokenpulse.py` with no arguments for an interactive terminal UI: see which accounts qualify, what would be shared, set your username, configure Supabase, preview and send. (Needs a terminal; on Windows `pip install windows-curses`.) Scripts can use the subcommands below.

Collects **Antigravity (agy) token counts only**, and only from **purdue.edu** accounts. Python 3 stdlib, no deps.

- **Surfaces** (verified against [DoubleAgent's Antigravity research](https://seanthegeek.net/doubleagent/research/antigravity.html) and a real install): the **agy CLI** (`~/.gemini/antigravity-cli`) and the **desktop app 2.x** (`~/.gemini/antigravity`). Both share a backend and write `brain/<id>/.system_generated/logs/transcript_full.jsonl`; only the token fields are read.
- **Account gate, per surface**: CLI account comes from agy's logs, app account from `app_storage.json` (`agy.onboarding.lastLoginUsername`) or `language_server.log`. A surface is sent only if its own account is `purdue.edu` / `*.purdue.edu`. Email is never transmitted. Nothing found means nothing sent.
- **Sent** (per day, surface, model): input / cache-read / output totals, message count, random install UUID, **required username**. **Never sent**: prompts, responses, paths, projects, email, hostname.
- **Setup-agnostic / cross-platform**: macOS, Linux, Windows paths; `GEMINI_HOME` and `XDG_CONFIG_HOME` override. Merges `token-stats.db` if a wrapper made one.

## Collector setup
1. Either run `SUPABASE_ACCESS_TOKEN=sbp_... python3 supabase/provision.py` (creates the project, applies the schema, prints URL + anon key), or create a project and run `supabase/schema.sql` in the SQL editor.
2. Share the project URL + **anon** key. It can only call `submit_usage` (upsert-only); the table is unreadable to it.
3. Read with the service role / SQL editor: `select * from usage_by_user;`

## Contributor usage (one command)
```
git clone https://github.com/jeffthepineapple/purdue-hackers-antigravity-usage && python3 purdue-hackers-antigravity-usage/tokenpulse.py
```
Opens the TUI, already pointed at the collector. You're asked for a username on first launch (required to send). `P` to preview, `S` to send.

Press `T` for community totals (everyone combined, by model and by day with a running total). Scripts: `tokenpulse.py stats`, `tokenpulse.py send` (idempotent upsert), `preview`, `setup --username NAME` (required before `send`). To point at your own Supabase, run `setup --url … --key …` or set `TOKENPULSE_URL` / `TOKENPULSE_KEY`.

## Community dashboard

`index.html` is a static dashboard that calls the public `public_stats()` Supabase function directly from the browser. Serve the repository root with `python3 -m http.server` and open `http://localhost:8000/`, or enable GitHub Pages for the repository root on the desired branch. No server-side code or service-role key is needed. To use a different project, update the public endpoint and publishable key in `app.js`; apply `supabase/schema.sql` to that project first.

The page uses the Purdue Hackers UI theme and components. `style.css` is the compiled Tailwind v4 output from `src/app.css`; after changing classes or styles, run `npm install` once and then `npm run build:css`.

## Tokenmaxxers leaderboard

The leaderboard is opt-in and ranks the top 20 public usernames by input + cache-read + output tokens. The TUI asks whether to publish your username and cumulative token totals each time you send; Enter defaults to private. Choosing private removes this installation from the rankings. A preference update failure stops the send. From the collector folder, run `python3 tokenpulse.py leaderboard --join` after sending usage. This publishes your chosen username and this installation's cumulative counts, including previous submissions. Run `python3 tokenpulse.py leaderboard --leave` to hide this installation again. Join or leave separately on each device. Opted-in installations using the same username combine; names and counts are self-reported, not authenticated.

Project owners must also apply `supabase/leaderboard.sql` after the base schema. No existing installation is opted in by the migration. Keep your install UUID private; it authorizes changes to that installation's leaderboard preference.

## Guarantees
- **Collector is read-only on your machine**: agy/Antigravity files are opened read-only; the only file written is `~/.config/tokenpulse/config.json` (install id, username, Supabase URL/key).
- **Public read is aggregate-only by default**: `public_stats()` exposes combined totals, by model and day. `public_leaderboard()` exposes only opted-in usernames and cumulative counts. Install IDs are never returned.
- **No direct database access**: the public key can submit usage, change leaderboard preferences using the private install UUID, and read the aggregate RPCs. It cannot read the underlying tables, delete usage or lower counts; re-sends are idempotent and counters only grow.

## Limits
- The gate is client-side: a modified client could claim purdue status. Server-side proof would need Supabase Google sign-in restricted to purdue.edu.
- Within one surface, transcripts carry no account id, so earlier usage from a different account on that surface is included once Purdue is active.
- The pre-2.0 **Antigravity IDE** (`~/.gemini/antigravity-ide`) is not collected: its brain folders hold no token counts (only `overview.txt`), and its conversations are protobuf-only.
- Usernames are unverified.
