#!/usr/bin/env python3
"""Bench: N agents opening and reading pages at the same time in one window.

Models what the user actually does: several agents working in parallel. Each
session opens its pages with a real URL, reads them immediately, and reports:
  * did the first read return content (not blank / not a 43 s Page.enable timeout)?
  * how long until content, per agent and overall
  * did any window appear/disappear, and did any page land in another window?

Pass = every page loaded, every open closed, and the window set unchanged.

usage: bench_parallel.py [--agents 3] [--pages 2] [--urls 4] [--out out.json]
"""

import argparse
import json
import os
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Neo, content_ok  # noqa: E402

URLS = [
    "https://example.com",
    "https://httpbin.org/html",
    "https://www.wikipedia.org/",
    "https://developer.mozilla.org/en-US/",
    "https://docs.coolify.io/",
    "https://docs.dokploy.com/docs/core",
]


class Agent:
    def __init__(self, i):
        self.i = i
        self.name = f"bench-p{i}"
        self.pages = []
        self.errors = []
        self.ok = 0
        self.ms = 0
        self.blank = 0
        self.read_ms = []


def work(agent, neo, barrier, pages, url_state):
    t0 = time.time()
    try:
        neo.init()
        barrier.wait(timeout=120)
    except Exception as e:  # noqa: BLE001
        agent.errors.append(f"init/barrier: {str(e)[:100]}")
        return
    try:
        for _ in range(pages):
            url = URLS[url_state[0] % len(URLS)]
            url_state[0] = (url_state[0] + 1) % len(URLS)
            pid = neo.open(url)
            agent.pages.append(pid)
            rt = time.time()
            text = neo.read(pid, timeout=90)
            agent.read_ms.append(int((time.time() - rt) * 1000))
            if content_ok(text):
                agent.ok += 1
            else:
                agent.blank += 1
                agent.errors.append(f"blank read on page {pid} ({url})")
    except Exception as e:  # noqa: BLE001
        agent.errors.append(f"work: {str(e)[:120]}")
    finally:
        agent.ms = int((time.time() - t0) * 1000)
        neo.close_all()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--agents", type=int, default=3)
    ap.add_argument("--pages", type=int, default=2)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    probe = Neo(name="bench-parallel-probe")
    probe.init()
    win0 = probe.window_ids()
    tabs0 = len(probe.tabs())

    neos = [Neo(name=f"bench-p{i}") for i in range(args.agents)]
    agents = [Agent(i) for i in range(args.agents)]
    barrier = threading.Barrier(args.agents)
    url_state = [0]

    threads = [
        threading.Thread(target=work, args=(agents[i], neos[i], barrier, args.pages, url_state),
                         daemon=True)
        for i in range(args.agents)
    ]
    t0 = time.time()
    for t in threads:
        t.start()
    for t in threads:
        t.join(timeout=600)
    total_ms = int((time.time() - t0) * 1000)

    win1 = probe.window_ids()
    listed_after = {p["id"] for p in probe.tabs()}
    ours = {pid for a in agents for pid in a.pages}
    leaked = sorted(ours & listed_after)
    rows = [
        {
            "agent": a.name,
            "pages": a.pages,
            "ok": a.ok,
            "blank": a.blank,
            "errors": a.errors,
            "ms": a.ms,
            "max_read_ms": max(a.read_ms, default=0),
        }
        for a in agents
    ]
    report = {
        "agents": rows,
        "total_ms": total_ms,
        "pages_ok": sum(a.ok for a in agents),
        "pages_total": args.agents * args.pages,
        "blank": sum(a.blank for a in agents),
        "leaked_tabs": len(leaked),
        "leaked_ids": leaked,
        "windows_stable": win0 == win1,
        "windows_before": win0,
        "windows_after": win1,
    # A page this bench opened must never outlive it. Other sessions (the user, other
    # agents) may open or close tabs during the run; their churn is not a failure.
        "all_pass": (all(not a.errors for a in agents) and win0 == win1 and not leaked),
    }
    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({k: report[k] for k in
                      ("pages_ok", "pages_total", "blank", "leaked_tabs",
                       "windows_stable", "total_ms", "all_pass")}))
    for r in rows:
        print(f"  {r['agent']} ok={r['ok']} blank={r['blank']} {r['ms']:5}ms "
              f"max_read={r['max_read_ms']}ms pages={r['pages']}")
        for e in r["errors"]:
            print(f"      - {e}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
