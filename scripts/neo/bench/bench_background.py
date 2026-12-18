#!/usr/bin/env python3
"""Bench: does an agent-created tab load while nobody is watching the browser?

This is the user's first complaint: with the neo window in the background, an
agent opens a tab and gets `about:blank` (or a 43 s `Page.enable` timeout); once
the human visits the window the same tab loads. Agent work must not depend on a
human looking at the browser.

What it measures, per page:
  * open -> first `read` (must return real content, not a blank page)
  * if that fails or is blank, how long until a later `read` succeeds (recovery)
  * whether the tab is still sitting at `about:blank` in the listing (stuck)

Failure = any stuck page. A page that only loads after retries is reported as
`recovered` (degraded, still a bug for daily use) but does not by itself fail the
bench, so a regression shows up as a number rather than an opinion.

usage: bench_background.py [--pages 4] [--recover 45] [--out out.json]
"""

import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Neo, content_ok  # noqa: E402

URLS = [
    "https://example.com",
    "https://httpbin.org/html",
    "https://www.wikipedia.org/",
    "https://developer.mozilla.org/en-US/",
    "https://docs.coolify.io/",
    "https://gemini.google.com/app",
]

FIRST_READ_BUDGET = 30.0  # seconds a first read may take before it counts as blank
IMMEDIATE = 10.0  # a page that takes longer than this to answer is "slow"


def page_url(neo, pid, listing=None):
    listing = listing or neo.tabs()
    for p in listing:
        if p["id"] == pid:
            return p["url"]
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pages", type=int, default=4)
    ap.add_argument("--recover", type=float, default=45.0)
    ap.add_argument("--out", default=None)
    ap.add_argument("--label", default="")
    args = ap.parse_args()

    neo = Neo(name="bench-background")
    version = neo.init()
    baseline = len(neo.tabs())
    win0 = neo.window_ids()
    rows = []

    for i in range(args.pages):
        url = URLS[i % len(URLS)]
        t0 = time.time()
        pid = None
        row = {"i": i, "url": url.split("//")[1][:34], "label": args.label}
        try:
            pid = neo.open(url)
        except Exception as e:  # noqa: BLE001
            row.update({"ok": False, "err": f"open: {str(e)[:100]}", "ms": int((time.time() - t0) * 1000)})
            rows.append(row)
            continue

        # First read: the immediate, no-human-looking shape.
        first = None
        try:
            text = neo.read(pid, timeout=FIRST_READ_BUDGET + 15)
            first = content_ok(text)
            row["first_ms"] = int((time.time() - t0) * 1000)
            row["first_chars"] = len(text)
        except Exception as e:  # noqa: BLE001
            row["first_err"] = str(e)[:100]
            row["first_ms"] = int((time.time() - t0) * 1000)

        loaded = bool(first)
        recovered_at = None
        if not loaded:
            deadline = time.time() + args.recover
            while time.time() < deadline:
                try:
                    text = neo.read(pid, timeout=min(25, max(5, deadline - time.time())))
                except Exception:  # noqa: BLE001
                    time.sleep(2)
                    continue
                if content_ok(text):
                    loaded = True
                    recovered_at = round(time.time() - t0, 1)
                    break
                time.sleep(2)

        listing = neo.tabs()
        url_now = page_url(neo, pid, listing)
        stuck_blank = url_now == "about:blank"
        row.update(
            {
                "ok": loaded and not stuck_blank,
                "immediate": bool(first),
                "recovered_s": recovered_at,
                "url_now": (url_now or "(missing)")[:60],
                "stuck_blank": stuck_blank,
                "ms": int((time.time() - t0) * 1000),
            }
        )
        rows.append(row)
        neo.close(pid)

    win1 = neo.window_ids()
    report = {
        "version": version,
        "baseline_tabs": baseline,
        "pages": rows,
        "pass": sum(1 for r in rows if r["ok"]),
        "total": len(rows),
        "immediate": sum(1 for r in rows if r.get("immediate")),
        "recovered": sum(1 for r in rows if r.get("recovered_s")),
        "stuck_blank": sum(1 for r in rows if r.get("stuck_blank")),
        "slow": sum(1 for r in rows if r["ms"] > int(IMMEDIATE * 1000)),
        "max_ms": max((r["ms"] for r in rows), default=0),
        "windows_stable": win0 == win1,
        "all_pass": all(r["ok"] for r in rows) and win0 == win1,
    }
    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({k: report[k] for k in
                      ("pass", "total", "immediate", "recovered", "stuck_blank", "slow",
                       "max_ms", "windows_stable", "all_pass")}))
    for r in rows:
        tag = "OK " if r["ok"] else "FAIL"
        extra = ""
        if r.get("recovered_s"):
            extra = f" recovered={r['recovered_s']}s"
        if r.get("err"):
            extra += f" {r['err']}"
        elif r.get("first_err"):
            extra += f" first_err={r['first_err'][:60]}"
        if r.get("stuck_blank"):
            extra += " STUCK-BLANK"
        print(f"  {r['i']:2} {r['url']:34} {tag} {r['ms']:6}ms{extra}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
