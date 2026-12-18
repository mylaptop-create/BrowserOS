#!/usr/bin/env python3
"""Runs the neo v2 bench suite in order and prints one summary.

Each bench is a separate process on purpose: a hang in one must not take the
others down, and each gets its own MCP sessions.

usage: bench_all.py [--agents 3] [--out-dir DIR]
"""

import argparse
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
BENCHES = [
    ("background", ["bench_background.py", "--pages", "4", "--recover", "45"]),
    ("parallel", ["bench_parallel.py", "--agents", "3", "--pages", "2"]),
    ("parallel5", ["bench_parallel.py", "--agents", "5", "--pages", "2"]),
    ("groups", ["bench_groups.py", "--agents", "3", "--pages", "2"]),
    ("windows", ["bench_windows.py", "--opens", "4"]),
    ("ids", ["bench_ids.py", "--rounds", "4"]),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", default="")
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    out_dir = args.out_dir or f"/tmp/opencode/bench-{int(time.time())}"
    os.makedirs(out_dir, exist_ok=True)

    only = {s for s in args.only.split(",") if s}
    results = {}
    for name, argv in BENCHES:
        if only and name not in only:
            continue
        out = os.path.join(out_dir, f"{name}.json")
        cmd = [sys.executable, os.path.join(HERE, argv[0]), *argv[1:], "--out", out]
        print(f"\n=== {name}: {' '.join(argv)}")
        t0 = time.time()
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=1800)
        print(proc.stdout.strip()[-2000:])
        if proc.stderr.strip():
            print("stderr:", proc.stderr.strip()[-500:], file=sys.stderr)
        try:
            results[name] = json.load(open(out))
        except (OSError, json.JSONDecodeError):
            results[name] = {"all_pass": False, "missing_report": out,
                             "exit": proc.returncode}
        results[name]["_seconds"] = round(time.time() - t0, 1)

    print("\n=== SUMMARY")
    ok = True
    for name, r in results.items():
        ok = ok and bool(r.get("all_pass"))
        print(f"  {name:10} {'PASS' if r.get('all_pass') else 'FAIL'} "
              f"({r.get('_seconds')}s)")
        for key in ("pass", "total", "blank", "stuck_blank", "cross_contamination",
                    "color_mismatches", "leaked_tabs", "windows_stable", "failures"):
            if key in r and r[key]:
                print(f"      {key}: {r[key] if not isinstance(r[key], list) else r[key][:3]}")
    print(f"\nreports: {out_dir}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
