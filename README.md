# Purdue Hackers · Antigravity Usage (`tokenpulse`)

Run `python3 tokenpulse.py` with no arguments for an interactive terminal UI: see which accounts qualify, what would be shared, set an optional username, configure Supabase, preview and send. (Needs a terminal; on Windows `pip install windows-curses`.) Scripts can use the subcommands below.

Collects **Antigravity (agy) token counts only**, and only from **purdue.edu** accounts. Python 3 stdlib, no deps.

- **Surfaces** (verified against [DoubleAgent's Antigravity research](https://seanthegeek.net/doubleagent/research/antigravity.html) and a real install): the **agy CLI** (`~/.gemini/antigravity-cli`) and the **desktop app 2.x** (`~/.gemini/antigravity`). Both share a backend and write `brain/<id>/.system_generated/logs/transcript_full.jsonl`; only the token fields are read.
- **Account gate, per surface**: CLI account comes from agy's logs, app account from `app_storage.json` (`agy.onboarding.lastLoginUsername`) or `language_server.log`. A surface is sent only if its own account is `purdue.edu` / `*.purdue.edu`. Email is never transmitted. Nothing found means nothing sent.
- **Sent** (per day, surface, model): input / cache-read / output totals, message count, random install UUID, optional username. **Never sent**: prompts, responses, paths, projects, email, hostname.
- **Setup-agnostic / cross-platform**: macOS, Linux, Windows paths; `GEMINI_HOME` and `XDG_CONFIG_HOME` override. Merges `token-stats.db` if a wrapper made one.

## Collector setup
1. Either run `SUPABASE_ACCESS_TOKEN=sbp_... python3 supabase/provision.py` (creates the project, applies the schema, prints URL + anon key), or create a project and run `supabase/schema.sql` in the SQL editor.
2. Share the project URL + **anon** key. It can only call `submit_usage` (upsert-only); the table is unreadable to it.
3. Read with the service role / SQL editor: `select * from usage_by_user;`

## Contributor usage
```
python3 tokenpulse.py setup --url https://xxx.supabase.co --key <anon>   # prompts for optional username
python3 tokenpulse.py setup --username my-agy-name                       # opt in, any custom name
python3 tokenpulse.py setup --anonymous                                  # opt out
python3 tokenpulse.py preview                                            # exact payload, nothing sent
python3 tokenpulse.py send                                               # idempotent upsert
```

## Guarantees
- **Collector is read-only on your machine**: agy/Antigravity files are opened read-only; the only file written is `~/.config/tokenpulse/config.json` (install id, optional username, Supabase URL/key).
- **Post-only on the database**: the public key can call `submit_usage` and nothing else. It can't read, delete or lower any row; re-sends are idempotent and counters only grow.

## Limits
- The gate is client-side: a modified client could claim purdue status. Server-side proof would need Supabase Google sign-in restricted to purdue.edu.
- Within one surface, transcripts carry no account id, so earlier usage from a different account on that surface is included once Purdue is active.
- The pre-2.0 **Antigravity IDE** (`~/.gemini/antigravity-ide`) is not collected: its brain folders hold no token counts (only `overview.txt`), and its conversations are protobuf-only.
- Usernames are unverified.
