import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).with_name("tokenpulse.py").resolve()


class CollectorTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.home = Path(directory.name)
        self.env = {**os.environ, "HOME": str(self.home), "USERPROFILE": str(self.home),
                    "XDG_CONFIG_HOME": str(self.home / ".config"), "PATH": str(self.home)}
        self.env.pop("GEMINI_HOME", None)
        self.desktop = self.home / ".gemini/antigravity"
        self.cli = self.home / ".gemini/antigravity-cli"

    def run_command(self, *args, check=True):
        return subprocess.run([sys.executable, str(SCRIPT), *args], env=self.env,
                              capture_output=True, text=True, check=check)

    def logs(self, root, conversation="conv"):
        logs = root / "brain" / conversation / ".system_generated/logs"
        logs.mkdir(parents=True, exist_ok=True)
        return logs

    def step(self, index, at, tokens, model="gemini"):
        return json.dumps(dict(step_index=index, created_at=at, input_tokens=tokens, model=model),
                          ensure_ascii=False) + "\n"

    def preview(self):
        text = self.run_command("preview").stdout
        return json.JSONDecoder().raw_decode(text[text.index("["):])[0]

    def test_all_selection_and_local_review(self):
        (self.logs(self.desktop) / "transcript.jsonl").write_text(
            self.step(0, "2025-09-01T00:00:00Z", 12) + self.step(1, "2025-09-02T00:00:00Z", 8), encoding="utf-8")
        (self.logs(self.cli) / "transcript.jsonl").write_text(self.step(0, "2025-09-01T00:00:00Z", 5), encoding="utf-8")
        self.assertEqual([], self.preview())
        local = json.loads(self.run_command("preview", "--all", "-n", "9").stdout.split("\n]\n")[0] + "\n]")
        self.assertEqual(20 + 5, sum(r["input"] for r in local))
        self.run_command("purdue-period", "antigravity-app", "all")
        self.assertEqual(20, sum(r["input"] for r in self.preview()))
        self.run_command("purdue-period", "antigravity-app", "--clear")
        self.assertEqual([], self.preview())

    def test_desktop_switch_without_agy(self):
        logs = self.logs(self.desktop)
        (logs / "transcript.jsonl").write_text(
            self.step(0, "2025-09-01T00:00:00Z", 12)
            + self.step(1, "2025-09-01T01:59:59Z", 8)
            + self.step(2, "2025-09-01T02:00:00Z", 90)
            + self.step(3, "2025-09-01T02:30:00Z", 99)
            + self.step(4, "2025-09-01T00:30:00", 999), encoding="utf-8")
        self.assertEqual([], self.preview())
        self.run_command("purdue-period", "antigravity-app", "2025-08-31T20:00:00-04:00/2025-09-01T02:00:00Z")
        for email in ("person@purdue.edu", "person@example.com"):
            with self.subTest(email=email):
                config = self.home / ".config/Antigravity/app_storage.json"
                config.parent.mkdir(parents=True, exist_ok=True)
                config.write_text(json.dumps({"agy.onboarding.lastLoginUsername": email}))
                self.assertEqual(
                    [("antigravity-app", "2025-09-01", 20, 2)],
                    [(r["source"], r["day"], r["input"], r["messages"]) for r in self.preview()])

    def test_chunks_mirrors_and_wrapper_do_not_duplicate_usage(self):
        logs = self.logs(self.desktop)
        chunks = logs / "chunks/transcript_full"
        chunks.mkdir(parents=True)
        at = "2025-09-01T12:00:00Z"
        raw = (self.step(0, at, 12, "gémini") + "malformed\n").encode("utf-8")
        split = raw.index("é".encode()) + 1
        (chunks / "00000000.jsonl").write_bytes(raw[:split])
        (chunks / "00000001.jsonl").write_bytes(raw[split:])
        (logs / "transcript.jsonl").write_text(self.step(0, at, 999), encoding="utf-8")
        with sqlite3.connect(self.desktop / "token-stats.db") as db:
            db.execute("create table steps (conv, idx, ts, model, input, cache_read, output)")
            db.executemany("insert into steps values (?, ?, ?, ?, ?, ?, ?)", [
                ("conv", 0, at, "gémini", 77, 0, 0), ("deleted", 1, at, "gémini", 8, 0, 0)])
        db.close()
        self.run_command("purdue-period", "antigravity-app", "2025-09-01/2025-09-02,2025-09-01/2025-09-03")
        self.assertEqual([("gémini", 20, 2)], [(r["model"], r["input"], r["messages"]) for r in self.preview()])

    def test_periods_are_independent_and_invalid_edit_preserves_them(self):
        (self.logs(self.cli) / "transcript_full.jsonl").write_text(self.step(0, "2025-09-02T03:00:00Z", 7))
        (self.logs(self.desktop) / "transcript_full.jsonl").write_text(self.step(0, "2025-09-02T03:00:00Z", 50))
        self.run_command("purdue-period", "agy", "2025-09-02/2025-09-03")
        self.run_command("purdue-period", "antigravity-app", "2025-09-01/2025-09-02")
        for invalid in ("2025-09-03/2025-09-02", "2025-09-02/9999-01-01", "bad"):
            with self.subTest(invalid=invalid):
                self.assertNotEqual(0, self.run_command("purdue-period", "agy", invalid, check=False).returncode)
        self.assertEqual([("agy", 7)], [(r["source"], r["input"]) for r in self.preview()])
        self.run_command("purdue-period", "agy", "--clear")
        self.assertEqual([], self.preview())

    def test_acp_profile_switch_does_not_count_personal_history_or_other_profiles(self):
        t3 = self.home / ".t3/userdata/providers/antigravity"
        purdue = t3 / "school/antigravity-acp"
        personal = t3 / "personal/antigravity-acp"
        global_acp = self.home / ".gemini/antigravity-acp"
        at = "2025-09-01T12:00:00Z"
        first = self.step(0, at, 12)
        (self.logs(purdue) / "transcript.jsonl").write_text(
            first + self.step(1, "2025-09-01T13:00:00Z", 90))
        (self.logs(personal) / "transcript_full.jsonl").write_text(self.step(0, at, 100))
        (self.logs(global_acp) / "transcript_full.jsonl").write_text(first)
        (self.logs(global_acp, "other-conv") / "transcript_full.jsonl").write_text(self.step(0, at, 7))
        (purdue / "log").mkdir()
        auth_log = purdue / "log/auth.log"
        school = "antigravity-acp/school"
        self.assertIn(school, self.run_command("purdue-period").stdout.splitlines())
        self.run_command("purdue-period", school, "2025-09-01T12:00:00Z/2025-09-01T13:00:00Z")
        for account in ("student@purdue.edu", "student@example.com"):
            with self.subTest(account=account):
                auth_log.write_text(f"applyAuthResult: email={account}\n")
                self.assertEqual([("antigravity-acp", 12, 1)],
                                 [(r["source"], r["input"], r["messages"]) for r in self.preview()])
        self.run_command("purdue-period", "antigravity-acp", "2025-09-01/2025-09-02")
        self.assertEqual([("antigravity-acp", 19, 2)],
                         [(r["source"], r["input"], r["messages"]) for r in self.preview()])

    def test_custom_data_home_with_spaces(self):
        custom = self.home / "Antigravity data"
        self.env["GEMINI_HOME"] = str(custom)
        logs = self.logs(custom / "antigravity")
        (logs / "transcript_full.jsonl").write_text(self.step(0, "2025-09-01T14:00:00Z", 42))
        self.run_command("purdue-period", "antigravity-app", "2025-09-01/2025-09-02")
        self.assertEqual([42], [r["input"] for r in self.preview()])


if __name__ == "__main__":
    unittest.main()
