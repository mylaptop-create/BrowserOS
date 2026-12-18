#!/usr/bin/env python3
"""Bench: does agent work ever open a stray browser window?

The user reports "sometimes it triggers a new window". A new window is expensive
for a human (it is another surface to oversee) and breaks group expectations, so
the window set must stay exactly as it was for: sequential opens, parallel opens,
and group creation from agent pages.

Every checkpoint compares the window id set to the baseline taken before anything
was opened, and reports which operation changed it. Pages are always closed.

usage: bench_windows.py [--opens 6] [--out out.json]
"""

import argparse
import json
import os
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Neo  # noqa: E402


class Watcher:
    def __init__(self, neo):
        self.neo = neo
        self.baseline = None
        self.checkpoints = []

    def start(self):
        self.baseline = self.neo.window_ids()
        return self.baseline

    def check(self, label):
        now = self.neo.window_ids()
        extra = [w for w in now if w not in self.baseline]
        gone = [w for w in self.baseline if w not in now]
        cp = {"op": label, "windows": now, "extra": extra, "gone": gone}
        self.checkpoints.append(cp)
        return extra, gone


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--opens", type=int, default=6)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    neo = Neo(name="bench-windows")
    version = neo.init()
    w = Watcher(neo)
    w.start()
    baseline = w.baseline

    pages = []
    failures = []
    t0 = time.time()

    # 1. Sequential opens: the ordinary path.
    for i in range(args.opens):
        pid = neo.open("https://example.com")
        pages.append(pid)
        extra, gone = w.check(f"seq-open-{i}")
        if extra or gone:
            failures.append(f"seq-open-{i}: extra={extra} gone={gone}")

    # 2. Group the pages we already opened (create has no title/color here on purpose:
    #    the group test owns that; this checks placement).
    if len(pages) >= 2:
        try:
            neo.group_create(pages[:2])
        except Exception as e:  # noqa: BLE001
            failures.append(f"group-create: {str(e)[:100]}")
        extra, gone = w.check("group-create")
        if extra or gone:
            failures.append(f"group-create: extra={extra} gone={gone}")

    # 3. Parallel opens from one session plus a second session creating a group at the
    #    same time: the shape that used to end in a stray window or cross-window group.
    par_pages = []
    lock = threading.Lock()

    def par_open(pid_list):
        for j in range(3):
            pid = neo.open("https://httpbin.org/html")
            with lock:
                pid_list.append(pid)

    def par_group():
        time.sleep(0.2)
        try:
            neo.group_create(par_pages + pages[:1])
        except Exception as e:  # noqa: BLE001
            failures.append(f"par-group: {str(e)[:100]}")

    th1 = threading.Thread(target=par_open, args=(par_pages,), daemon=True)
    th2 = threading.Thread(target=par_group, daemon=True)
    th1.start()
    th2.start()
    th1.join(timeout=180)
    th2.join(timeout=180)
    extra, gone = w.check("parallel-open-and-group")
    if extra or gone:
        failures.append(f"parallel-open-and-group: extra={extra} gone={gone}")

    # 4. Closing everything must not remove the window itself.
    neo.group_ungroup(par_pages + pages[:1])
    neo.close_all()
    time.sleep(1)
    extra, gone = w.check("cleanup")
    if gone:
        failures.append(f"cleanup closed window(s) {gone}")

    final = neo.window_ids()
    report = {
        "version": version,
        "baseline": baseline,
        "final": final,
        "checkpoints": w.checkpoints,
        "failures": failures,
        "ms": int((time.time() - t0) * 1000),
        "all_pass": not failures and baseline == final,
    }
    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({"baseline": baseline, "final": final, "ms": report["ms"],
                      "all_pass": report["all_pass"]}))
    for cp in w.checkpoints:
        flag = "CHANGED" if cp["extra"] or cp["gone"] else "same"
        print(f"  {cp['op']:24} {flag} windows={cp['windows']}")
    for f in failures:
        print(f"  FAIL {f}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
