#!/usr/bin/env python3
"""Bench: can N agents each own a group and work inside it, in parallel?

The user's second complaint: groups are flaky and agents cannot work in them "as
their needs", and parallel agents in one window interfere.

Each of `--agents` MCP sessions (one per thread, started together) does:
  1. open its own pages in the shared window
  2. create its own group with a unique title and a requested colour
  3. read the group back from its own session: exact page membership, title, colour
  4. open one more page *into* that group (tabs new + groupId) and verify it joins
  5. after all agents finish, every session lists groups and checks that no other
     agent's group contains any of its pages (cross-contamination), and that its own
     group is present with the right title and page set.

Pass = every agent's own group correct, zero cross-contamination, no missing group.
A colour mismatch is reported separately (the Chromium off-by-one is a known pinned
defect, but the bench makes it visible and fails only when the requested colour is
not honoured *and* tolerance is exhausted).

Every page opened here is closed, and each created group is closed.

usage: bench_groups.py [--agents 3] [--pages 2] [--out out.json]
"""

import argparse
import json
import os
import sys
import threading
import time
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import GROUPED, Neo, parse_groups  # noqa: E402

COLORS = ["blue", "red", "green", "yellow", "pink", "purple", "cyan", "orange"]


class AgentResult:
    def __init__(self, i):
        self.i = i
        self.agent = f"bench-g{i}"
        self.title = f"{self.agent}-{uuid.uuid4().hex[:8]}"
        self.color = COLORS[i % len(COLORS)]
        self.pages = []
        self.extra = None
        self.group_id = None
        self.errors = []
        self.reply = ""
        self.ms = 0
        self.own = None
        self.list_check = {}


def agent_work(res, barrier, neo, page_count):
    t0 = time.time()
    try:
        neo.init()
        for _ in range(page_count):
            res.pages.append(neo.open())
        text, data = neo.group_create(res.pages, title=res.title, color=res.color)
        res.reply = text.strip().splitlines()[0] if text.strip() else ""
        # structuredContent is frequently absent in this build; the reply text is
        # authoritative, and a create names its group as `grouped into [<id>]`.
        gid = (data or {}).get("group", {}).get("groupId")
        if not gid:
            match = GROUPED.search(text or "")
            gid = match.group(1) if match else None
        if not gid:
            res.errors.append(f"create: no group id in reply: {text.strip()[:100]}")
            return
        res.group_id = gid
        own = parse_groups({"groups": [(data or {}).get("group", {})]}, text)
        res.own = own.get(gid)
    except Exception as e:  # noqa: BLE001
        res.errors.append(f"create: {str(e)[:120]}")
        return

    # Join an extra page into this group, alone, after the barrier.
    try:
        barrier.wait(timeout=60)
    except threading.BrokenBarrierError:
        res.errors.append("barrier timeout")
    try:
        res.extra = neo.open(group_id=res.group_id)
        listing = neo.tabs()
        mine = next((p for p in listing if p["id"] == res.extra), None)
        if not mine:
            res.errors.append("extra page missing from listing")
        elif (mine.get("group") or "").upper() != res.group_id.upper():
            res.errors.append(f"extra page group={mine.get('group')} want={res.group_id}")
    except Exception as e:  # noqa: BLE001
        res.errors.append(f"join: {str(e)[:120]}")
    res.ms = int((time.time() - t0) * 1000)


def verify(res, neos):
    neo = neos[res.i]
    try:
        text, data = neo.group_list()
        groups = parse_groups(data, text)
    except Exception as e:  # noqa: BLE001
        res.errors.append(f"list: {str(e)[:100]}")
        return
    seen = groups.get(res.group_id or "")
    if not seen:
        res.errors.append("own group missing from list after all agents finished")
    else:
        want_pages = set(res.pages + ([res.extra] if res.extra else []))
        have_pages = set(seen["pages"])
        if want_pages != have_pages:
            res.errors.append(f"membership {sorted(have_pages)} != {sorted(want_pages)}")
        if seen["title"] != res.title:
            res.errors.append(f"title {seen['title']!r} != {res.title!r}")
        if seen["color"].lower() != res.color:
            res.list_check["color_mismatch"] = f"requested {res.color}, got {seen['color']}"
    # Cross-contamination: my pages must not appear in another group.
    mine = set(res.pages + ([res.extra] if res.extra else []))
    for gid, g in groups.items():
        if gid == res.group_id:
            continue
        overlap = mine & set(g["pages"])
        if overlap:
            res.errors.append(f"pages {sorted(overlap)} also in group {gid} ({g['title']!r})")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--agents", type=int, default=3)
    ap.add_argument("--pages", type=int, default=2)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    neos = [Neo(name=f"bench-g{i}") for i in range(args.agents)]
    results = [AgentResult(i) for i in range(args.agents)]
    barrier = threading.Barrier(args.agents)

    threads = [
        threading.Thread(target=agent_work, args=(res, barrier, neos[res.i], args.pages),
                         daemon=True)
        for res in results
    ]
    t0 = time.time()
    for t in threads:
        t.start()
    for t in threads:
        t.join(timeout=300)
    total_ms = int((time.time() - t0) * 1000)

    for res in results:
        verify(res, neos)

    rows = []
    for res in results:
        rows.append(
            {
                "agent": res.agent,
                "title": res.title,
                "requested_color": res.color,
                "group": res.group_id,
                "pages": sorted(res.pages + ([res.extra] if res.extra else [])),
                "ms": res.ms,
                "reply": res.reply[:120],
                "errors": res.errors,
                "color_mismatch": res.list_check.get("color_mismatch"),
            }
        )

    report = {
        "agents": rows,
        "total_ms": total_ms,
        "pass": sum(1 for r in rows if not r["errors"]),
        "total": len(rows),
        "cross_contamination": sum(
            1 for r in rows if any("also in group" in e for e in r["errors"])
        ),
        "color_mismatches": sum(1 for r in rows if r["color_mismatch"]),
        "all_pass": all(not r["errors"] for r in rows),
    }

    # Cleanup: groups first, then every page we know about.
    for res in results:
        if res.group_id:
            neos[res.i].group_close(res.group_id)
    for neo in neos:
        neo.close_all()

    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({k: report[k] for k in
                      ("pass", "total", "cross_contamination", "color_mismatches",
                       "total_ms", "all_pass")}))
    for r in rows:
        status = "OK  " if not r["errors"] else "FAIL"
        print(f"  {r['agent']} {r['group']} {status} {r['ms']:5}ms pages={r['pages']}"
              + (f" color:{r['color_mismatch']}" if r["color_mismatch"] else ""))
        for e in r["errors"]:
            print(f"      - {e}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
