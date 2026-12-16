#!/usr/bin/env python3
"""tokenpulse: send anonymous daily Antigravity (agy) token COUNTS to Supabase. Stdlib only.

Covers Antigravity Desktop, the CLI, and ACP (including T3 Code). Only usage from time windows
you select is eligible to send. Tokenpulse does not read your credentials.
Sent per (day, source, model): counts + random install id + a required username.
Never sent: prompts, responses, file paths, project names, emails, hostnames.
Run `tokenpulse.py preview` to see the exact payload.
"""
import argparse, json, os, re, sqlite3, sys, time, uuid, urllib.error, urllib.request
from collections import defaultdict
from contextlib import closing
from datetime import datetime, timezone
from pathlib import Path

CFG = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config")) / "tokenpulse" / "config.json"
HOME = Path.home()


# Public by design: the publishable key can only call the post-only submit_usage function.
DEFAULT_URL = "https://rjkskjjkkqymkhzjcnbq.supabase.co"
DEFAULT_KEY = "sb_publishable_xZ7kv1UBbr_6AiAd9prO9g_rP2N1Guo"


def load():
    c = json.loads(CFG.read_text()) if CFG.exists() else {}
    c.setdefault("url", os.environ.get("TOKENPULSE_URL", DEFAULT_URL))
    c.setdefault("key", os.environ.get("TOKENPULSE_KEY", DEFAULT_KEY))
    return c


USER_RE = re.compile(r"^[A-Za-z0-9._\- ]{2,40}$")


def valid_username(u):
    return bool(u) and bool(USER_RE.match(u.strip()))


def ensure_install(c):
    if "install_id" not in c:
        c["install_id"] = str(uuid.uuid4())
        save(c)
    return c


def save(c):
    c = {k: v for k, v in c.items() if not (k == "url" and v == DEFAULT_URL) and not (k == "key" and v == DEFAULT_KEY)}
    CFG.parent.mkdir(parents=True, exist_ok=True)
    CFG.write_text(json.dumps(c, indent=2))
    CFG.chmod(0o600)


def transcript_lines(logs):
    for name in ("transcript_full", "transcript"):
        mirror = logs / f"{name}.jsonl"
        files = [mirror] if mirror.is_file() else sorted((logs / "chunks" / name).glob("*.jsonl"))
        if files:
            break
    # Chunks are byte slices and can split a JSON line or UTF-8 character.
    pending = b""
    for path in files:
        with path.open("rb") as f:
            for line in f:
                if pending:
                    line = pending + line
                    pending = b""
                if line.endswith(b"\n"):
                    yield line
                else:
                    pending = line
    if pending:
        yield pending


class Agg:
    def __init__(self):
        self.d = defaultdict(lambda: dict(input=0, cache_read=0, cache_write=0, output=0, messages=0))

    def add(self, source, day, model, inp=0, cr=0, cw=0, out=0, msgs=1):
        r = self.d[(day, source, model or "unknown")]
        r["input"] += inp; r["cache_read"] += cr; r["cache_write"] += cw
        r["output"] += out; r["messages"] += msgs


GEM = Path(os.environ.get("GEMINI_HOME", HOME / ".gemini"))


SOURCES = {
    "antigravity-app": GEM / "antigravity",
    "agy": GEM / "antigravity-cli",
    "antigravity-acp": GEM / "antigravity-acp",
}
ACP = "antigravity-acp"
NO_USAGE = "No usage selected. Press D in the TUI or run `python3 tokenpulse.py purdue-period --help`."
DATE_ONLY = re.compile(r"\d{4}-\d{2}-\d{2}")


def usage_roots():
    """Return local period keys mapped to (upload source, data directory)."""
    roots = {source: (source, path) for source, path in SOURCES.items()}
    for path in sorted((HOME / ".t3/userdata/providers/antigravity").glob(f"*/{ACP}")):
        if path.is_dir():
            roots[f"{ACP}/{path.parent.name}"] = (ACP, path)
    return roots


def utc_timestamp(raw):
    if isinstance(raw, str):
        try:
            value = datetime.fromisoformat(raw[:-1] + "+00:00" if raw.endswith("Z") else raw)
            if value.tzinfo is not None:
                return value.astimezone(timezone.utc)
        except (ValueError, OverflowError):
            pass
    return None


def parse_periods(text):
    """Return None for all history, otherwise half-open UTC intervals."""
    if text.strip().lower() == "all":
        return None
    periods = []
    now = datetime.now(timezone.utc)
    for item in text.split(",") if text.strip() else ():
        endpoints = [part.strip() for part in item.split("/")]
        bounds = [utc_timestamp(part + "T00:00:00Z" if DATE_ONLY.fullmatch(part) else part)
                  for part in endpoints]
        if len(bounds) != 2 or None in bounds or not bounds[0] < bounds[1] <= now:
            raise ValueError("Enter 'all' or past UTC start/end ranges. End is excluded.")
        periods.append(tuple(bounds))
    return periods


def collect_root(a, source, root, periods, seen_acp):
    steps = {}
    db = root / "token-stats.db"  # optional: written by wrappers that outlive `agy conversations clean`
    if db.exists():
        try:
            with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as con:
                for conv, idx, ts, model, i, cr, o in con.execute(
                        "select conv, idx, ts, model, input, cache_read, output from steps"):
                    steps[(conv, idx)] = (ts, model, i or 0, cr or 0, o or 0)
        except sqlite3.Error:
            pass
    for logs in root.glob("brain/*/.system_generated/logs"):
        conv = logs.parent.parent.name
        for line in transcript_lines(logs):
            try:
                e = json.loads(line)
            except ValueError:
                continue
            if isinstance(e, dict) and "input_tokens" in e and isinstance(e.get("step_index"), int):
                steps[(conv, e["step_index"])] = (
                    e.get("created_at"), e.get("model"), e.get("input_tokens") or 0,
                    e.get("cache_read_tokens") or 0, e.get("output_tokens") or 0)
    for key, (ts, model, i, cr, o) in steps.items():
        at = utc_timestamp(ts)
        if at is None or (periods is not None and not any(start <= at < end for start, end in periods)):
            continue
        if seen_acp is not None and source == ACP:
            if key in seen_acp:
                continue
            seen_acp.add(key)
        a.add(source, at.date().isoformat(), model if model != "?" else None, i, cr, 0, o)


def build(cfg, *, local=False):
    a = Agg()
    seen_acp = set()
    confirmed = cfg.get("purdue_periods", {})
    for scope, (source, root) in usage_roots().items():
        if local:
            collect_root(a, scope, root, None, seen_acp=None)
        elif text := confirmed.get(scope):
            collect_root(a, source, root, parse_periods(text), seen_acp)
    if local:
        return [dict(day=d, profile=p, model=m, **v) for (d, p, m), v in sorted(a.d.items())]
    user = (cfg.get("username") or "").strip() or None
    return [dict(install_id=cfg["install_id"], username=user, day=d, source=s, model=m, **v)
            for (d, s, m), v in sorted(a.d.items())]


def cmd_setup(args):
    c = ensure_install(load())
    c["url"] = (args.url or c.get("url") or input("Supabase project URL: ")).rstrip("/")
    c["key"] = args.key or c.get("key") or input("Supabase anon key: ")
    u = args.username or c.get("username")
    while not valid_username(u):
        if not sys.stdin.isatty():
            sys.exit("a username is required: setup --username NAME (2-40 letters, digits, . _ - space)")
        u = input("Choose a username (required, 2-40 chars: letters, digits, . _ - space): ").strip()
    c["username"] = u.strip()
    save(c)
    print(f"saved {CFG}\nusername: {c['username']}")


def set_purdue_periods(cfg, source, text):
    parse_periods(text)
    cfg.setdefault("purdue_periods", {})[source] = text
    save(cfg)


def cmd_purdue_period(args):
    cfg = load()
    roots = usage_roots()
    if args.source is None:
        if args.clear:
            sys.exit("Specify the source or profile to clear.")
        for scope in roots:
            print(scope)
        return
    if args.source not in roots and args.source not in cfg.get("purdue_periods", {}):
        sys.exit("Unknown source or profile. Run `python3 tokenpulse.py purdue-period` to list choices.")
    if args.ranges is None and not args.clear:
        print(cfg.get("purdue_periods", {}).get(args.source) or "No confirmed periods.")
        return
    try:
        set_purdue_periods(cfg, args.source, "" if args.clear else args.ranges)
    except ValueError as exc:
        sys.exit(str(exc))
    print("Saved locally. Run `python3 tokenpulse.py preview` before sending.")


def cmd_preview(args):
    c = load()
    c.setdefault("install_id", "00000000-0000-0000-0000-000000000000")
    rows = build(c, local=args.all)
    if not rows:
        print("No local token history found." if args.all else NO_USAGE)
    print(json.dumps(rows[-args.n:], indent=2)); print(f"{len(rows)} rows total")


def send_rows(c, rows):
    """POST rows to Supabase in chunks; records last-sent in config. Raises on HTTP/network error."""
    for i in range(0, len(rows), 2000):
        req = urllib.request.Request(
            c["url"] + "/rest/v1/rpc/submit_usage",
            json.dumps({"rows": rows[i:i + 2000]}).encode(),
            {"apikey": c["key"], "Authorization": "Bearer " + c["key"], "Content-Type": "application/json"})
        urllib.request.urlopen(req, timeout=30).read()
    c["last_sent"], c["last_rows"] = int(time.time()), len(rows)
    save(c)


def fetch_stats(c):
    """Community aggregates from the public, read-only public_stats() RPC."""
    req = urllib.request.Request(c["url"] + "/rest/v1/rpc/public_stats", b"{}",
                                 {"apikey": c["key"], "Content-Type": "application/json"})
    return json.loads(urllib.request.urlopen(req, timeout=30).read())


def cmd_stats(args):
    try:
        st = fetch_stats(load())
    except urllib.error.HTTPError as e:
        sys.exit(f"stats unavailable (HTTP {e.code}); has the latest supabase/schema.sql been applied?")
    t = st["totals"]
    tot = t["input"] + t["cache_read"] + t["output"]
    print(f"Community total: {tot:,} tokens")
    print(f"  input {t['input']:,} · cached {t['cache_read']:,} · output {t['output']:,}")
    print(f"  {t['users']} users · {t['installs']} installs · {t['messages']:,} messages · since {t['since']}")
    for r in st["by_model"][:args.n]:
        print(f"  {r['label']:<28}{r['total']:>18,}")


def set_leaderboard(c, enabled):
    req = urllib.request.Request(
        c["url"] + "/rest/v1/rpc/set_leaderboard_preference",
        json.dumps({"installation": c["install_id"], "display_name": c["username"],
                    "enabled": enabled}).encode(),
        {"apikey": c["key"], "Content-Type": "application/json"})
    urllib.request.urlopen(req, timeout=30).read()


def cmd_leaderboard(args):
    c = ensure_install(load())
    if not valid_username(c.get("username")):
        sys.exit("choose a username first: python3 tokenpulse.py setup --username NAME")
    save(c)
    try:
        set_leaderboard(c, args.join)
    except urllib.error.HTTPError as e:
        sys.exit(f"leaderboard update failed (HTTP {e.code}); ask the project owner to apply supabase/leaderboard.sql")
    except urllib.error.URLError as e:
        sys.exit(f"leaderboard update failed: {e.reason}")
    print("Leaderboard joined: your username and this installation's cumulative token counts are public."
          if args.join else "Leaderboard left: this installation's usage is no longer ranked.")


def cmd_send(args):
    c = ensure_install(load())
    if not valid_username(c.get("username")):
        sys.exit("a username is required first: python3 tokenpulse.py setup --username NAME")
    rows = build(c)
    if not rows:
        sys.exit(NO_USAGE)
    send_rows(c, rows)
    print(f"sent {len(rows)} rows")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = p.add_subparsers(dest="cmd")
    x = s.add_parser("setup"); x.set_defaults(f=cmd_setup)
    x.add_argument("--url"); x.add_argument("--key")
    x.add_argument("--username", help="required: any custom name (e.g. your agy/antigravity handle)")
    x = s.add_parser("preview"); x.set_defaults(f=cmd_preview); x.add_argument("-n", type=int, default=5)
    x.add_argument("--all", action="store_true", help="show all local profiles for review; does not select or send them")
    x = s.add_parser("send"); x.set_defaults(f=cmd_send)
    x = s.add_parser("purdue-period", help="choose what a client or profile will share")
    x.set_defaults(f=cmd_purdue_period)
    x.add_argument("source", nargs="?", help="client or ACP profile; omit to list available choices")
    ranges = x.add_mutually_exclusive_group()
    ranges.add_argument("ranges", nargs="?", help="enter 'all' for the entire profile, or comma-separated "
                        "UTC start/end pairs (end excluded). Choose only usage you intend to share.")
    ranges.add_argument("--clear", action="store_true", help="remove all saved windows for the source")
    x = s.add_parser("leaderboard", help="opt in or out of public username and token rankings")
    x.set_defaults(f=cmd_leaderboard)
    choice = x.add_mutually_exclusive_group(required=True)
    choice.add_argument("--join", action="store_true", help="publish your username and installation token totals")
    choice.add_argument("--leave", dest="join", action="store_false", help="remove this installation from rankings")
    x = s.add_parser("stats", help="cumulative community totals"); x.set_defaults(f=cmd_stats)
    x.add_argument("-n", type=int, default=10)
    a = p.parse_args()
    if not a.cmd:  # no subcommand: interactive UI
        from tui import run
        return run()
    a.f(a)


if __name__ == "__main__":
    main()
