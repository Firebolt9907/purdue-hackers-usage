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


def jl(path):
    with open(path, errors="ignore") as f:
        for line in f:
            try:
                yield json.loads(line)
            except ValueError:
                pass


class Agg:
    def __init__(self):
        self.d = defaultdict(lambda: dict(input=0, cache_read=0, cache_write=0, output=0, messages=0))

    def add(self, source, day, model, inp=0, cr=0, cw=0, out=0, msgs=1):
        r = self.d[(day, source, model or "unknown")]
        r["input"] += inp; r["cache_read"] += cr; r["cache_write"] += cw
        r["output"] += out; r["messages"] += msgs


GEM = Path(os.environ.get("GEMINI_HOME", HOME / ".gemini"))


def _electron_dir():
    if sys.platform == "darwin":
        return HOME / "Library/Application Support/Antigravity"
    if sys.platform.startswith("win"):
        return Path(os.environ.get("APPDATA", HOME / "AppData/Roaming")) / "Antigravity"
    return Path(os.environ.get("XDG_CONFIG_HOME", HOME / ".config")) / "Antigravity"


AUTH_RE = re.compile(r"applyAuthResult: email=([^\s,]+)")
# Surfaces share one Go backend but keep separate data dirs and separate sign-ins:
#   CLI (agy):        ~/.gemini/antigravity-cli   account from its glog logs
#   Desktop app 2.x:  ~/.gemini/antigravity       account from Electron app_storage.json / language_server.log
#   ACP (e.g. T3):    ~/.gemini/antigravity-acp & ~/.t3/userdata/providers/antigravity/*/antigravity-acp
def _acp_roots():
    roots = [GEM / "antigravity-acp"]
    roots.extend(Path(p) for p in sorted(glob.glob(str(HOME / ".t3/userdata/providers/antigravity/*/antigravity-acp"))))
    return [r for r in roots if r.exists()]


SURFACES = {
    "agy": dict(data=GEM / "antigravity-cli", logs=[GEM / "antigravity-cli/log/*.log"]),
    "antigravity-app": dict(data=GEM / "antigravity", logs=[_electron_dir() / "logs/language_server.log",
                                                           HOME / "Library/Logs/Antigravity/language_server.log"]),
    "antigravity-acp": dict(roots=_acp_roots),
}


def _account_from_logs(log_globs):
    files = [p for g in log_globs for p in glob.glob(str(g))]
    for p in sorted(files, key=os.path.getmtime, reverse=True):
        try:
            m = AUTH_RE.findall(open(p, errors="ignore").read())
        except OSError:
            continue
        if m:
            return m[-1].lower()
    return ""


def surface_account(name):
    """Email the surface is signed in as, read locally from its own files; never transmitted."""
    sf = SURFACES[name]
    if "roots" in sf:
        fallback = ""
        for root in sf["roots"]():
            em = _account_from_logs([root / "log/*.log"])
            if is_purdue(em):
                return em
            if em and not fallback:
                fallback = em
        return fallback
    if name == "antigravity-app":
        try:
            value = datetime.fromisoformat(raw[:-1] + "+00:00" if raw.endswith("Z") else raw)
            if value.tzinfo is not None:
                return value.astimezone(timezone.utc)
        except (ValueError, OverflowError):
            pass
    return _account_from_logs(sf["logs"])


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


def _collect_root(steps, root):
    db = root / "token-stats.db"  # optional: written by wrappers that outlive `agy conversations clean`
    if db.exists():
        try:
            with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as con:
                for conv, idx, ts, model, i, cr, o in con.execute(
                        "select conv, idx, ts, model, input, cache_read, output from steps"):
                    steps[(conv, idx)] = (ts, model, i or 0, cr or 0, o or 0)
        except sqlite3.Error:
            pass
    for p in glob.glob(str(root / "brain/*/.system_generated/logs/transcript_full.jsonl")):
        conv = Path(p).parts[-4]
        for e in jl(p):
            if "input_tokens" in e:
                steps[(conv, e.get("step_index", 0))] = (
                    e.get("created_at", ""), e.get("model"), e.get("input_tokens", 0),
                    e.get("cache_read_tokens", 0), e.get("output_tokens", 0))


def collect_surface(a, name):
    """Add one surface's usage iff that surface is signed in with a purdue.edu account."""
    sf = SURFACES[name]
    steps = {}
    if "roots" in sf:
        matched = False
        for root in sf["roots"]():
            if is_purdue(_account_from_logs([root / "log/*.log"])):
                matched = True
                _collect_root(steps, root)
        if not matched:
            return False
    else:
        if not is_purdue(surface_account(name)):
            return False
        _collect_root(steps, sf["data"])
    for ts, model, i, cr, o in steps.values():
        if ts[:10]:
            a.add(name, ts[:10], model if model not in (None, "?") else "unknown", i, cr, 0, o)
    return True


def build(cfg):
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
