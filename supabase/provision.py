#!/usr/bin/env python3
"""Create the Supabase project, apply schema.sql, print the URL + anon key. Stdlib only.

  SUPABASE_ACCESS_TOKEN=sbp_... python3 supabase/provision.py [--name N] [--region R] [--org SLUG]

Get a token at https://supabase.com/dashboard/account/tokens. It is read from the environment,
used for this run only, and never written to disk. Pass --ref to reuse an existing project.
"""
import argparse, json, os, secrets, sys, time, urllib.request, urllib.error
from pathlib import Path

API = "https://api.supabase.com/v1"
TOKEN = os.environ.get("SUPABASE_ACCESS_TOKEN") or sys.exit("set SUPABASE_ACCESS_TOKEN")


def call(method, path, body=None):
    req = urllib.request.Request(API + path, json.dumps(body).encode() if body is not None else None,
                                 {"Authorization": "Bearer " + TOKEN, "Content-Type": "application/json"}, method=method)
    try:
        return json.loads(urllib.request.urlopen(req, timeout=60).read() or "null")
    except urllib.error.HTTPError as e:
        sys.exit(f"{method} {path} -> {e.code}: {e.read().decode()[:300]}")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--name", default="purdue-antigravity-usage")
    p.add_argument("--region", default="us-east-1")
    p.add_argument("--org", help="organization slug (default: your first org)")
    p.add_argument("--ref", help="reuse an existing project ref instead of creating one")
    a = p.parse_args()

    ref = a.ref
    if not ref:
        orgs = call("GET", "/organizations")
        org = next((o for o in orgs if o.get("slug") == a.org or o.get("id") == a.org), None) if a.org else (orgs or [None])[0]
        if not org:
            sys.exit("no organization found; pass --org")
        proj = call("POST", "/projects", {"name": a.name, "organization_id": org.get("id") or org["slug"],
                                          "db_pass": secrets.token_urlsafe(24), "region": a.region})
        ref = proj["id"]
        print(f"created project {ref}; waiting for it to become healthy…", file=sys.stderr)
    for _ in range(60):
        if call("GET", f"/projects/{ref}").get("status") == "ACTIVE_HEALTHY":
            break
        time.sleep(10)
    else:
        sys.exit("project did not become healthy in 10 minutes; rerun with --ref " + ref)

    call("POST", f"/projects/{ref}/database/query", {"query": (Path(__file__).parent / "schema.sql").read_text()})
    anon = next(k["api_key"] for k in call("GET", f"/projects/{ref}/api-keys") if k.get("name") == "anon")
    print(f"\nURL:      https://{ref}.supabase.co\nanon key: {anon}\n\nContributors run:\n"
          f"  python3 tokenpulse.py setup --url https://{ref}.supabase.co --key {anon}")


main()
