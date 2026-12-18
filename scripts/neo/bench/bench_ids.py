#!/usr/bin/env python3
"""Bench: the ids a create reply hands back must still be usable.

The GUI browser replaces a freshly created tab's `(tabId, targetId)` pair about
20 ms after creation. Before the fix, the registry then allocated a *new* page
id, so the id in `opened page N` became `Unknown page N` while the tab was still
on screen — reads failed, `tab_groups` failed, and a group id minted on such a
tab changed within a second.

This bench checks, per page:
  * the id resolves in a fresh `tabs list` immediately after the reply
  * a `read` on it succeeds (the real usability test)
  * it still resolves after a short settle, and after a sibling tab was created
    (the swap trigger)
and, for a group created from those ids:
  * the returned group id is still present in a re-list one second later
  * the group's members include every page id that was requested

Pass = every id stayed usable, every read worked, every group id survived.
Every page opened here is closed, and created groups are ungrouped.

usage: bench_ids.py [--rounds 4] [--out out.json]
"""

import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import GROUPED, Neo, content_ok, parse_groups  # noqa: E402

URL = "https://example.com"
SETTLE = 1.0  # seconds before the "still resolvable" re-check


def ids_in(neo):
    return {p["id"] for p in neo.tabs()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=4)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    neo = Neo(name="bench-ids")
    version = neo.init()
    tabs0 = len(neo.tabs())
    rows = []
    failures = []

    for i in range(args.rounds):
        row = {"i": i}
        t0 = time.time()
        pid = None
        try:
            pid = neo.open(URL)
            row["page"] = pid
            row["listed_immediately"] = pid in ids_in(neo)
            if not row["listed_immediately"]:
                failures.append(f"round {i}: page {pid} missing from an immediate listing")
        except Exception as e:  # noqa: BLE001
            failures.append(f"round {i}: open failed: {str(e)[:100]}")
            rows.append(row)
            continue

        try:
            text = neo.read(pid)
            row["read_ok"] = content_ok(text)
            row["read_ms"] = int((time.time() - t0) * 1000)
            if not row["read_ok"]:
                failures.append(f"round {i}: read on page {pid} returned no content")
        except Exception as e:  # noqa: BLE001
            row["read_ok"] = False
            failures.append(f"round {i}: read on page {pid} failed: {str(e)[:100]}")

        # The swap trigger: create a sibling while this page is still fresh.
        sibling = None
        try:
            sibling = neo.open("about:blank")
            row["sibling"] = sibling
        except Exception as e:  # noqa: BLE001
            failures.append(f"round {i}: sibling open failed: {str(e)[:100]}")

        time.sleep(SETTLE)
        still = pid in ids_in(neo)
        row["listed_after_swap"] = still
        if not still:
            failures.append(f"round {i}: page {pid} vanished after a sibling was created")

        rows.append(row)

    # Group id stability: create a group from ids that were returned by open
    # replies, then re-list a second later.
    group = {"requested": [], "group_id": None, "stable": None, "members_ok": None}
    live_ids = [r["page"] for r in rows if r.get("listed_after_swap")]
    if live_ids:
        group["requested"] = live_ids[:3]
        try:
            text, data = neo.group_create(group["requested"], title="bench-ids-group")
            gid = (data or {}).get("group", {}).get("groupId") or (
                GROUPED.search(text).group(1) if GROUPED.search(text) else None
            )
            group["group_id"] = gid
            group["reply_first_line"] = text.strip().splitlines()[0][:160]
            time.sleep(SETTLE)
            text2, data2 = neo.group_list()
            groups = parse_groups(data2, text2)
            stable = gid in groups
            group["stable"] = stable
            if not stable:
                failures.append(f"group {gid} returned by create is absent one second later")
            else:
                members = set(groups[gid]["pages"])
                ok = set(group["requested"]) <= members
                group["members_ok"] = ok
                if not ok:
                    failures.append(
                        f"group {gid} members {sorted(members)} lack {sorted(set(group['requested']) - members)}"
                    )
        except Exception as e:  # noqa: BLE001
            failures.append(f"group create from live ids failed: {str(e)[:120]}")

    # Cleanup: ungroup the pages, then close everything this bench opened.
    if group.get("group_id"):
        neo.group_ungroup(live_ids[:3])
    for r in rows:
        if r.get("sibling"):
            neo.close(r["sibling"])
        if r.get("page"):
            neo.close(r["page"])
    listed_after = {p["id"] for p in neo.tabs()}
    ours = {r["page"] for r in rows if r.get("page")} | {
        r["sibling"] for r in rows if r.get("sibling")
    }
    leaked = sorted(ours & listed_after)
    tabs1 = len(listed_after)

    report = {
        "version": version,
        "rounds": rows,
        "group": group,
        "failures": failures,
        "tabs_before": tabs0,
        "tabs_after": tabs1,
        "leaked_tabs": len(leaked),
        "leaked_ids": leaked,
        "all_pass": not failures and not leaked,
    }
    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({
        "rounds": len(rows),
        "failures": len(failures),
        "leaked_tabs": report["leaked_tabs"],
        "group_id": group.get("group_id"),
        "group_stable": group.get("stable"),
        "all_pass": report["all_pass"],
    }))
    for r in rows:
        print(f"  round {r['i']}: page={r.get('page')} listed={r.get('listed_immediately')}"
              f" read={r.get('read_ok')} after_swap={r.get('listed_after_swap')}")
    for f in failures:
        print(f"  FAIL {f}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
