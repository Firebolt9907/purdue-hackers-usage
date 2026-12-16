# Purdue Hackers · Antigravity Usage (`tokenpulse`)

Run `python3 tokenpulse.py` to review all local Antigravity usage, pick what to share, preview it, and send it. In Windows PowerShell, run `py -m pip install windows-curses` and then `py tokenpulse.py`. The Antigravity CLI is not required to collect desktop usage.

Collects **Antigravity token counts** from the clients and dates you pick. Nothing is shared by default. The command-line subcommands use only the Python 3 standard library.

- **Local sources**: On Windows, macOS, and Linux, Tokenpulse looks under your home directory in `.gemini/antigravity` (Desktop), `.gemini/antigravity-cli` (CLI), and `.gemini/antigravity-acp` (standalone ACP). It also discovers default [T3 Code](https://t3.codes/docs/providers-antigravity) profiles under `.t3/userdata/providers/antigravity/<profile>/antigravity-acp`. For remote or WSL agents, run Tokenpulse where the agent stores its transcripts. See [Google's storage paths](https://antigravity.google/docs/hooks/#input-and-output-contract) and [transcript layouts observed on all three platforms](https://seanthegeek.net/doubleagent/research/antigravity.html#transcript-stores).
- **You pick what is shared**: Transcripts have no account label, so Tokenpulse does not guess. Press `L` to see all local usage, then `D` to select a client or T3 Code profile as `all` or as date ranges. Selections stay on your device and everything else is excluded.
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
Choose a username. Press `L` to review all local usage. Press `D`, select the client or T3 Code profile, and enter `all` or date ranges. Press `P` to preview and `S` to send.

Enter `2026-12-01/2026-12-03` to include December 1 and 2 UTC. If you switched accounts during a day, use UTC timestamps such as `2026-12-01T14:00:00Z/2026-12-01T18:30:00Z`. The end is excluded and cannot be in the future. Separate windows with commas. Leave the field blank to clear the saved windows for that client. Skip periods where you cannot tell which account you used.

Without the TUI, run `python3 tokenpulse.py purdue-period` to list available clients and profiles. `python3 tokenpulse.py preview --all` shows everything locally. To select dates, run `python3 tokenpulse.py purdue-period antigravity-app 2025-09-01/2025-09-03`. To clear a client or profile, pass its ID followed by `--clear`. T3 Code profile IDs and confirmed windows stay on your device.

Press `T` for community totals (everyone combined, by model and by day with a running total). Scripts: `tokenpulse.py stats`, `tokenpulse.py send` (idempotent upsert), `preview`, `setup --username NAME` (required before `send`). To point at your own Supabase, run `setup --url … --key …` or set `TOKENPULSE_URL` / `TOKENPULSE_KEY`.

## Community dashboard

`index.html` is a static dashboard that calls the public `public_stats()` Supabase function directly from the browser. Serve the repository root with `python3 -m http.server` and open `http://localhost:8000/`, or enable GitHub Pages for the repository root on the desired branch. No server-side code or service-role key is needed. To use a different project, update the public endpoint and publishable key in `app.js`; apply `supabase/schema.sql` to that project first.

The page uses the Purdue Hackers UI theme and components. `style.css` is the compiled Tailwind v4 output from `src/app.css`; after changing classes or styles, run `npm install` once and then `npm run build:css`.

## Tokenmaxxers leaderboard

The leaderboard is opt-in and ranks the top 20 public usernames by input + cache-read + output tokens. The TUI asks whether to publish your username and cumulative token totals each time you send; Enter defaults to private. Choosing private removes this installation from the rankings. A preference update failure stops the send. From the collector folder, run `python3 tokenpulse.py leaderboard --join` after sending usage. This publishes your chosen username and this installation's cumulative counts, including previous submissions. Run `python3 tokenpulse.py leaderboard --leave` to hide this installation again. Join or leave separately on each device. Opted-in installations using the same username combine; names and counts are self-reported, not authenticated.

Project owners must also apply `supabase/leaderboard.sql` after the base schema. No existing installation is opted in by the migration. Keep your install UUID private; it authorizes changes to that installation's leaderboard preference.

## Guarantees
- **Antigravity files are read-only**: Tokenpulse saves your selections in its local config. It does not read credentials or upload the windows.
- **Public read is aggregate-only by default**: `public_stats()` exposes combined totals, by model and day. `public_leaderboard()` exposes only opted-in usernames and cumulative counts. Install IDs are never returned.
- **No direct database access**: the public key can submit usage, change leaderboard preferences using the private install UUID, and read the aggregate RPCs. It cannot read the underlying tables, delete usage or lower counts; re-sends are idempotent and counters only grow.

## Limits
- Attribution is self-reported. Transcripts do not label steps with an account ID. Tokenpulse cannot automatically separate old Purdue and personal usage from the same local profile.
- Changing a period changes future previews and sends. It does not lower or remove previously submitted totals.
- The pre-2.0 **Antigravity IDE** (`~/.gemini/antigravity-ide`) is not collected: its brain folders hold no token counts (only `overview.txt`), and its conversations are protobuf-only.
- Usernames are unverified.
