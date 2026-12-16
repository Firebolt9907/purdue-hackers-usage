"""Terminal UI for tokenpulse (curses, stdlib only; Windows needs `pip install windows-curses`)."""
import os, sys, threading, time
from collections import defaultdict
from urllib.parse import urlparse

os.environ.setdefault("ESCDELAY", "25")
try:
    import curses
except ImportError:
    curses = None

import tokenpulse as tp

MENU = [("S", "Send"), ("P", "View"), ("L", "Local"), ("D", "Pick"), ("T", "Sum"),
        ("U", "User"), ("C", "Cfg"), ("R", "Scan"), ("Q", "Exit")]
SPIN = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"
LABEL = {"antigravity-app": "Antigravity app", "agy": "agy CLI", "antigravity-acp": "Antigravity ACP"}


def profile_label(scope):
    source, _, profile = scope.partition("/")
    return f"T3: {profile}" if profile else LABEL[source]


def fmt(n):
    for div, suf in ((1e9, "B"), (1e6, "M"), (1e3, "K")):
        if n >= div:
            return f"{n / div:.1f}{suf}"
    return str(int(n))


class App:
    def __init__(self, scr):
        self.scr, self.cfg = scr, tp.ensure_install(tp.load())
        self.rows = []
        self.scanning, self.sel, self.tick = False, 0, 0
        self.msg, self.kind = "L reviews local history. D picks what to share.", "dim"
        self.busy = ""
        curses.curs_set(0)
        scr.timeout(100)
        curses.start_color()
        try:
            curses.use_default_colors()
        except curses.error:
            pass
        for i, c in enumerate((curses.COLOR_GREEN, curses.COLOR_RED, curses.COLOR_YELLOW,
                               curses.COLOR_CYAN, curses.COLOR_MAGENTA), 1):
            curses.init_pair(i, c, -1)
        self.C = dict(ok=curses.color_pair(1), bad=curses.color_pair(2), warn=curses.color_pair(3),
                      acc=curses.color_pair(4), hi=curses.color_pair(5), dim=curses.A_DIM, none=0)
        self.rescan()
        if not tp.valid_username(self.cfg.get("username")):
            self.a_username(first=True)

    # ---- data -------------------------------------------------------------------------------
    def rescan(self):
        if self.scanning:
            return
        self.scanning = True

        def work():
            try:
                self.rows = tp.build(self.cfg)
                self.say(f"Scanned {len(self.rows)} day/model rows.", "ok")
            except Exception as e:
                self.rows = []
                self.say(f"Scan failed: {e}", "bad")
            self.scanning = False
        threading.Thread(target=work, daemon=True).start()

    def say(self, m, kind="none"):
        self.msg, self.kind = m, kind

    # ---- drawing ----------------------------------------------------------------------------
    def put(self, y, x, text, attr=0):
        h, w = self.scr.getmaxyx()
        if 0 <= y < h and 0 <= x < w - 1:
            try:
                self.scr.addnstr(y, x, text, w - 1 - x, attr)
            except curses.error:
                pass

    def panel(self, y, x, h, w, title):
        self.put(y, x, "┌" + "─" * (w - 2) + "┐", self.C["dim"])
        for r in range(1, h - 1):
            self.put(y + r, x, "│", self.C["dim"]); self.put(y + r, x + w - 1, "│", self.C["dim"])
        self.put(y + h - 1, x, "└" + "─" * (w - 2) + "┘", self.C["dim"])
        self.put(y, x + 2, f" {title} ", curses.A_BOLD | self.C["acc"])

    def totals(self):
        t = defaultdict(lambda: [0, 0, 0, set(), 0])
        m = defaultdict(int)
        for r in self.rows:
            x = t[r["source"]]
            x[0] += r["input"]; x[1] += r["cache_read"]; x[2] += r["output"]; x[3].add(r["day"]); x[4] += r["messages"]
            m[r["model"]] += r["input"] + r["cache_read"] + r["output"]
        return t, sorted(m.items(), key=lambda kv: -kv[1])

    def draw(self):
        scr = self.scr
        scr.erase()
        h, w = scr.getmaxyx()
        if h < 24 or w < 72:
            self.put(0, 0, f"Terminal too small ({w}x{h}); need 72x24.", self.C["warn"])
            scr.refresh(); return
        W = min(w - 1, 99)
        self.put(0, 0, " tokenpulse ".ljust(W), curses.A_REVERSE | curses.A_BOLD)
        self.put(0, W - 31, "Purdue × Antigravity usage  ", curses.A_REVERSE)

        confirmed = defaultdict(int)
        for scope, periods in self.cfg.get("purdue_periods", {}).items():
            if periods:
                confirmed[scope.split("/", 1)[0]] += 1
        n_s = len(LABEL)
        self.panel(2, 0, n_s + 2, W, "Selected for sharing (D to edit)")
        y = 3
        for source, label in LABEL.items():
            count = confirmed[source]
            self.put(y, 5, f"{label:<17}", curses.A_BOLD)
            self.put(y, 23, f"{count} local profile{'s' if count != 1 else ''} selected" if count else "Not selected",
                     self.C["ok" if count else "dim"])
            y += 1
        y = 2 + n_s + 2 + 1

        # Usage
        t, models = self.totals()
        usage_top = y
        usage_rows = max(len(t), 1)
        models = models[:min(5, h - usage_top - usage_rows - 13)]
        uh = 3 + usage_rows + len(models)
        self.panel(y, 0, uh, W, "Usage to be shared")
        y += 1
        if not t:
            self.put(y, 3, "Scanning…" if self.scanning else "No usage selected. Press L to review or D to pick.",
                     self.C["dim"])
            y += 1
        self.put(y, 3, f"{'':<17}{'input':>9}{'cached':>9}{'output':>9}{'days':>7}{'msgs':>8}", self.C["dim"]); y += 1
        for n, (i, c, o, d, ms) in sorted(t.items()):
            self.put(y, 3, f"{LABEL.get(n, n):<17}", curses.A_BOLD)
            self.put(y, 20, f"{fmt(i):>9}{fmt(c):>9}{fmt(o):>9}{len(d):>7}{fmt(ms):>8}"); y += 1
        if models:
            tot = sum(v for _, v in models) or 1
            for name, v in models:
                frac = v / tot
                bar = "█" * max(1, round(frac * 14))
                self.put(y, 3, f"{name[:22]:<23}", self.C["none"])
                self.put(y, 27, bar.ljust(15), self.C["hi"]); self.put(y, 43, f"{fmt(v):>7} {frac*100:4.0f}%", self.C["dim"])
                y += 1
        y = usage_top + uh + 1

        # Sharing
        sh = 6
        self.panel(y, 0, sh, W, "Sharing")
        host = urlparse(self.cfg.get("url", "")).netloc or ""
        user = self.cfg.get("username")
        self.put(y + 1, 3, "Identity    ", self.C["dim"])
        shown = f"@{user}" if user else "not set: press U (required to send)"
        self.put(y + 1, 15, shown, self.C["ok"] if user else self.C["warn"])
        self.put(y + 1, 15 + len(shown) + 4, f"install {self.cfg['install_id'][:8]}", self.C["dim"])
        self.put(y + 2, 3, "Supabase    ", self.C["dim"])
        self.put(y + 2, 15, host or "not configured (press C)", self.C["ok"] if host else self.C["warn"])
        ls = self.cfg.get("last_sent")
        self.put(y + 3, 3, "Last sent   ", self.C["dim"])
        self.put(y + 3, 15, f"{time.strftime('%Y-%m-%d %H:%M', time.localtime(ls))} · {self.cfg.get('last_rows', 0)} rows"
                 if ls else "never", self.C["none"])
        self.put(y + 4, 3, "Sent: token + message counts, day, model, install id, your username."
                 "", self.C["dim"])

        # status + menu (bottom)
        sy = h - 3
        spin = (SPIN[self.tick % len(SPIN)] + " ") if (self.scanning or self.busy) else ""
        self.put(sy, 1, spin + (self.busy or self.msg), self.C[self.kind] if not self.busy else self.C["acc"])
        x = 1
        for i, (k, label) in enumerate(MENU):
            txt = f" {k} {label} "
            self.put(h - 1, x, txt, curses.A_REVERSE if i == self.sel else self.C["none"])
            self.put(h - 1, x + 1, k, (curses.A_REVERSE if i == self.sel else 0) | curses.A_BOLD | self.C["hi"])
            x += len(txt)
        self.put(h - 2, 1, "←/→ select · Enter run · hotkeys work anywhere", self.C["dim"])
        scr.refresh()

    # ---- modals -----------------------------------------------------------------------------
    def prompt(self, title, label, initial="", mask=False, hint=""):
        buf = list(initial)
        scr = self.scr
        scr.timeout(-1)
        curses.curs_set(1)
        try:
            while True:
                h, w = scr.getmaxyx()
                bw = min(w - 4, 70); bx = (w - bw) // 2; by = max(h // 2 - 3, 1)
                for r in range(7):
                    self.put(by + r, bx, " " * bw, curses.A_REVERSE)
                self.put(by, bx + 2, f" {title} ", curses.A_REVERSE | curses.A_BOLD)
                self.put(by + 2, bx + 2, label, curses.A_REVERSE)
                shown = ("•" * len(buf)) if mask else "".join(buf)
                field = shown[-(bw - 6):]
                self.put(by + 3, bx + 2, field.ljust(bw - 4), curses.A_UNDERLINE)
                self.put(by + 5, bx + 2, (hint + "  " if hint else "") + "Enter ok · Esc cancel", curses.A_REVERSE | curses.A_DIM)
                scr.move(by + 3, bx + 2 + min(len(field), bw - 5)); scr.refresh()
                k = scr.get_wch()
                if k in ("\n", "\r") or k == curses.KEY_ENTER:
                    return "".join(buf)
                if k == "\x1b":
                    return None
                if k in ("\x7f", "\b") or k == curses.KEY_BACKSPACE:
                    if buf: buf.pop()
                elif k == "\x15":
                    buf.clear()
                elif isinstance(k, str) and k.isprintable():
                    buf.append(k)
        finally:
            curses.curs_set(0); scr.timeout(100)

    def confirm(self, text, choices="Y send · N cancel", default=True, hint=""):
        scr = self.scr
        scr.timeout(-1)
        try:
            h, w = scr.getmaxyx()
            bw = min(w - 4, 64); bx = (w - bw) // 2; by = h // 2 - 2
            for r in range(7):
                self.put(by + r, bx, " " * bw, curses.A_REVERSE)
            self.put(by + 1, bx + 2, text[:bw - 4], curses.A_REVERSE)
            self.put(by + 3, bx + 2, hint[:bw - 4], curses.A_REVERSE)
            self.put(by + 5, bx + 2, choices, curses.A_REVERSE | curses.A_BOLD)
            scr.refresh()
            while True:
                k = scr.getkey()
                if k in "yY": return True
                if k in ("\n", "\r", "KEY_ENTER"): return default
                if k in "nN\x1b": return False
        finally:
            scr.timeout(100)

    # ---- actions ----------------------------------------------------------------------------
    def a_username(self, first=False):
        cur = self.cfg.get("username", "")
        title = "Pick a username (required)" if first else "Username (required)"
        while True:
            v = self.prompt(title, "Shown next to your usage. Any name, e.g. your agy handle.", cur,
                            hint="2-40 chars: letters, digits, . _ - space.")
            if v is None:
                return self.say("Username still not set. Press U; Send is blocked until then.", "warn")
            v = v.strip()
            if tp.valid_username(v):
                break
            title, cur = "Invalid: use 2-40 of letters, digits . _ - space", v
        self.cfg["username"] = v
        tp.save(self.cfg)
        self.say(f"Username: @{v}", "ok")
        self.rescan()

    def a_supabase(self):
        u = self.prompt("Supabase 1/2", "Project URL", self.cfg.get("url", ""), hint="https://xxx.supabase.co")
        if u is None: return
        k = self.prompt("Supabase 2/2", "anon (public) key", "", mask=True, hint="Blank keeps current.")
        if k is None: return
        if u.strip(): self.cfg["url"] = u.strip().rstrip("/")
        if k.strip(): self.cfg["key"] = k.strip()
        tp.save(self.cfg)
        self.say("Supabase saved.", "ok")

    def a_periods(self):
        if self.scanning or self.busy:
            return self.say("Finish the current operation first.", "warn")
        roots = tp.usage_roots()
        scopes = list(roots)
        selected = 0
        scr = self.scr
        scr.timeout(-1)
        try:
            while True:
                h, w = scr.getmaxyx()
                if h < 5 or w < 10:
                    return
                page = h - 4
                top = (selected // page) * page
                scr.erase()
                self.panel(0, 0, min(len(scopes), page) + 2, w - 1, "Choose a local profile")
                for i, scope in enumerate(scopes[top:top + page], top):
                    label = profile_label(scope)
                    self.put(i - top + 1, 2, label[:w - 4], curses.A_REVERSE if i == selected else 0)
                self.put(h - 1, 1, "↑/↓ choose · Enter edit · Esc cancel", self.C["dim"])
                scr.refresh()
                key = scr.get_wch()
                if key in ("\n", "\r", curses.KEY_ENTER):
                    break
                if key == "\x1b":
                    return
                if key == curses.KEY_UP:
                    selected = (selected - 1) % len(scopes)
                elif key == curses.KEY_DOWN:
                    selected = (selected + 1) % len(scopes)
        finally:
            scr.timeout(100)
        scope = scopes[selected]
        current = self.cfg.get("purdue_periods", {}).get(scope, "")
        text = self.prompt(profile_label(scope)[:58],
                           "'all' or UTC start/end, e.g. 2025-09-01/2025-09-02", current,
                           hint="Use commas between ranges. Blank clears.")
        if text is None:
            return
        text = text.strip()
        question = ("Select all usage on this profile for sharing (any account)?"
                    if text.lower() == "all" else "Select usage from these periods for sharing?")
        if text and not self.confirm(question, choices="Y select · N cancel", default=False):
            return self.say("Periods unchanged.", "dim")
        try:
            tp.set_purdue_periods(self.cfg, scope, text)
        except ValueError as e:
            return self.say(str(e), "warn")
        self.rescan()

    def a_send(self):
        if self.scanning: return self.say("Still scanning…", "warn")
        if not (self.cfg.get("url") and self.cfg.get("key")):
            return self.say("Supabase not configured. Press C.", "warn")
        if not tp.valid_username(self.cfg.get("username")):
            return self.a_username(first=True)
        if not self.rows:
            return self.say("No usage selected. Press D to pick what to share.", "warn")
        host = urlparse(self.cfg["url"]).netloc
        who = "@" + self.cfg["username"]
        if not self.confirm(f"Send {len(self.rows)} rows to {host} as {who}?"):
            return self.say("Cancelled.", "dim")
        leaderboard = self.confirm(
            "Show your usage on the public leaderboard?",
            choices="Y public · N private · Enter private", default=False,
            hint="Public = username + all-time tokens for this install.")
        self.busy = "Sending…"

        def work():
            try:
                tp.set_leaderboard(self.cfg, leaderboard)
            except Exception as e:
                self.say(f"Nothing sent: leaderboard preference failed: {e}", "bad")
                self.busy = ""
                return
            try:
                tp.send_rows(self.cfg, self.rows)
                visibility = "Public leaderboard" if leaderboard else "Private"
                self.say(f"Sent {len(self.rows)} rows. {visibility}. Re-sending is safe.", "ok")
            except Exception as e:
                self.say(f"Send failed (leaderboard preference was saved): {e}", "bad")
            self.busy = ""
        threading.Thread(target=work, daemon=True).start()

    def a_preview(self, *, local=False):
        if local:
            self.say("Reading local history…", "dim")
            self.draw()
            try:
                rows = tp.build(self.cfg, local=True)
            except (OSError, ValueError) as e:
                return self.say(f"Local scan failed: {e}", "bad")
            title = "Local history (not sent)"
            source_key = "profile"
        else:
            rows = self.rows
            title = "Preview: exactly what would be sent"
            source_key = "source"
        if not rows:
            return self.say("No local history found." if local else "No usage selected. Press D to pick.", "warn")
        rows = sorted(rows, key=lambda r: (r["day"], r[source_key], r["model"]), reverse=True)
        top, scr = 0, self.scr
        scr.timeout(-1)
        try:
            while True:
                h, w = scr.getmaxyx()
                scr.erase()
                self.put(0, 0, f" {title} ".ljust(w - 1), curses.A_REVERSE | curses.A_BOLD)
                label_width = 19 if local else 17
                model_width = max(1, min(26, w - 46 - label_width))
                self.put(1, 1, f"{'day':<11}{'profile' if local else 'client':<{label_width}}"
                         f"{'model':<{model_width}}{'input':>9}{'cached':>9}{'output':>9}{'msgs':>6}",
                         self.C["dim"])
                page = h - 4
                for i, r in enumerate(rows[top:top + page]):
                    label = profile_label(r[source_key])
                    self.put(2 + i, 1, f"{r['day']:<11}{label[:label_width - 1]:<{label_width}}"
                             f"{r['model'][:model_width - 1]:<{model_width}}"
                             f"{fmt(r['input']):>9}{fmt(r['cache_read']):>9}{fmt(r['output']):>9}{r['messages']:>6}")
                who = self.cfg.get("username") or "(not set)"
                detail = "Local only. Press D from the main screen to pick." if local else f"Sharing as {who}"
                self.put(h - 2, 1, f"{len(rows)} rows · {detail}", self.C["dim"])
                self.put(h - 1, 1, "↑/↓ PgUp/PgDn scroll · Q/Esc back", self.C["dim"])
                k = scr.getch()
                if k in (ord("q"), ord("Q"), 27): break
                if k == curses.KEY_DOWN or k == ord("j"): top = min(top + 1, max(len(rows) - page, 0))
                elif k == curses.KEY_UP or k == ord("k"): top = max(top - 1, 0)
                elif k == curses.KEY_NPAGE: top = min(top + page, max(len(rows) - page, 0))
                elif k == curses.KEY_PPAGE: top = max(top - page, 0)
        finally:
            scr.timeout(100)

    def a_stats(self):
        scr = self.scr
        self.busy = "Loading community totals…"
        self.draw(); scr.refresh()
        try:
            st = tp.fetch_stats(self.cfg)
        except Exception as e:
            self.busy = ""
            code = getattr(e, "code", None)
            return self.say("Totals not available yet: the server needs the latest schema.sql." if code == 404
                            else f"Could not load totals: {e}", "bad")
        self.busy = ""
        tabs, tab, top = [("Models", "by_model"), ("Days", "by_day")], 0, 0
        scr.timeout(-1)
        try:
            while True:
                h, w = scr.getmaxyx()
                scr.erase()
                tt = st["totals"]; tot = tt["input"] + tt["cache_read"] + tt["output"]
                self.put(0, 0, " Community total ".ljust(w - 1), curses.A_REVERSE | curses.A_BOLD)
                self.put(2, 2, fmt(tot), curses.A_BOLD | self.C["hi"])
                self.put(2, 2 + len(fmt(tot)) + 1, "tokens, everyone combined", self.C["dim"])
                self.put(3, 2, f"{tt['users']} users · {tt['installs']} installs · {fmt(tt['messages'])} messages · "
                         f"since {tt['since']}", self.C["dim"])
                self.put(4, 2, f"input {fmt(tt['input'])} · cached {fmt(tt['cache_read'])} · output {fmt(tt['output'])}",
                         self.C["dim"])
                x = 2
                for i, (name, _) in enumerate(tabs):
                    lab = f" {name} "
                    self.put(6, x, lab, curses.A_REVERSE if i == tab else self.C["acc"]); x += len(lab) + 1
                rows = st[tabs[tab][1]]
                days = tab == 1
                big = max((r["total"] for r in rows), default=1) or 1
                self.put(7, 2, f"{'':<26}{'total':>9}{'input':>9}{'cached':>9}{'output':>9}" + (f"{'running':>10}" if days else ""),
                         self.C["dim"])
                page = h - 10
                for i, r in enumerate(rows[top:top + page]):
                    self.put(8 + i, 2, f"{r['label'][:25]:<26}{fmt(r['total']):>9}{fmt(r['input']):>9}"
                             f"{fmt(r['cache_read']):>9}{fmt(r['output']):>9}"
                             + (f"{fmt(r['cumulative']):>10}" if days else ""))
                    self.put(8 + i, 76 if days else 70, "█" * max(1, round(r["total"] / big * 12)), self.C["hi"])
                if not rows:
                    self.put(8, 4, "No data yet.", self.C["dim"])
                self.put(h - 1, 1, "←/→/Tab switch · ↑/↓ PgUp/PgDn scroll · Q/Esc back", self.C["dim"])
                k = scr.getch()
                if k in (ord("q"), ord("Q"), 27): break
                if k in (curses.KEY_RIGHT, curses.KEY_LEFT, 9): tab, top = 1 - tab, 0
                elif k in (curses.KEY_DOWN, ord("j")): top = min(top + 1, max(len(rows) - page, 0))
                elif k in (curses.KEY_UP, ord("k")): top = max(top - 1, 0)
                elif k == curses.KEY_NPAGE: top = min(top + page, max(len(rows) - page, 0))
                elif k == curses.KEY_PPAGE: top = max(top - page, 0)
        finally:
            scr.timeout(100)

    def run_action(self, key):
        {"S": self.a_send, "P": self.a_preview, "L": lambda: self.a_preview(local=True),
         "D": self.a_periods, "T": self.a_stats,
         "U": self.a_username, "C": self.a_supabase,
         "R": lambda: (self.say("Rescanning…", "dim"), self.rescan())}[key]()

    def loop(self):
        while True:
            self.tick += 1
            self.draw()
            try:
                k = self.scr.get_wch()
            except curses.error:
                continue
            if k == curses.KEY_RESIZE:
                continue
            if k == curses.KEY_LEFT: self.sel = (self.sel - 1) % len(MENU)
            elif k == curses.KEY_RIGHT or k == "\t": self.sel = (self.sel + 1) % len(MENU)
            elif k in ("\n", "\r") or k == curses.KEY_ENTER:
                key = MENU[self.sel][0]
                if key == "Q": return
                self.run_action(key)
            elif isinstance(k, str) and k.upper() in [m[0] for m in MENU]:
                if k.upper() == "Q": return
                self.sel = [m[0] for m in MENU].index(k.upper())
                self.run_action(k.upper())


def run():
    if curses is None:
        sys.exit("curses unavailable. On Windows: py -m pip install windows-curses")
    if not sys.stdout.isatty():
        sys.exit("tokenpulse UI needs a terminal. Use `setup`, `preview`, `send` for scripts.")
    curses.wrapper(lambda scr: App(scr).loop())
