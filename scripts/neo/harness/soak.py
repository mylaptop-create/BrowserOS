#!/usr/bin/env python3
"""Multi-agent soak: N concurrent MCP clients, each doing real browsing work.

Each worker gets its own MCP session (its own logical agent task) and runs
open -> read -> (optional) re-read cycles over real sites, then closes what it
opened. Reports per-worker success rate, latency, and the global blank delta.

usage: soak.py [--agents 4] [--tasks 3] [--out file.json]
"""
import argparse
import json
import sys
import threading
import time

sys.path.insert(0, "/tmp/opencode")
from gates import Client, parse_value  # noqa: E402

SITES = [
    "https://gemini.google.com/app",
    "https://chatgpt.com/",
    "https://aistudio.google.com/",
    "https://flow.google.com/",
    "https://docs.dokploy.com/docs/core",
    "https://dokploy.com/",
    "https://docs.coolify.io/",
    "https://developer.mozilla.org/en-US/",
    "https://www.wikipedia.org/",
    "https://httpbin.org/html",
]

results = {}
lock = threading.Lock()


def worker(idx: int, tasks: int):
    c = Client()
    init_err = None
    for attempt in range(3):
        try:
            version = c.init()
            init_err = None
            break
        except Exception as err:  # noqa: BLE001
            init_err = str(err)[:80]
            c = Client()
            time.sleep(0.5)
    if init_err:
        with lock:
            results[idx] = {"version": None, "rows": [], "passed": 0, "total": tasks,
                            "second": 0, "init_err": init_err}
        return
    sites = [SITES[(idx * tasks + t) % len(SITES)] for t in range(tasks)]
    rows = []
    for t, url in enumerate(sites):
        t0 = time.time()
        try:
            v = parse_value(c.run(
                'const p = await browser.open(%s); const t = await p.read();'
                'return { id: p.id, head: String(t).slice(0, 24) };' % json.dumps(url)
            ))
            ok = isinstance(v, dict) and bool(v.get("head"))
            pid = v.get("id")
            # second touch: proves the handle is still usable
            try:
                parse_value(c.run(
                    'const p = browser.page(%s); const t = await p.read();'
                    'return { head: String(t).slice(0, 20) };' % pid
                ))
                second = True
            except Exception as err:  # noqa: BLE001
                second = False
                second_err = str(err)[:70]
            rows.append({"t": t, "site": url.split("//")[1][:28], "ok": ok,
                         "second_ok": second, "second_err": locals().get("second_err"),
                         "ms": int((time.time() - t0) * 1000)})
            try:
                c.call("tabs", {"action": "close", "page": pid})
            except Exception:  # noqa: BLE001
                pass
        except Exception as e:  # noqa: BLE001
            rows.append({"t": t, "site": url.split("//")[1][:28], "ok": False,
                         "ms": int((time.time() - t0) * 1000), "err": str(e)[:70]})
    with lock:
        results[idx] = {"version": version, "rows": rows, 
                        "passed": sum(r["ok"] for r in rows), "total": len(rows),
                        "second": sum(1 for r in rows if r.get("second_ok") is True)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--agents", type=int, default=4)
    ap.add_argument("--tasks", type=int, default=3)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    probe = Client()
    probe.init()
    before = probe.tabs()
    blanks_before = len([p for p in before.get("pages", []) if p.get("url") == "about:blank"])
    tabs_before = len(before.get("pages", []))

    t0 = time.time()
    threads = [threading.Thread(target=worker, args=(i, args.tasks)) for i in range(args.agents)]
    for th in threads:
        th.start()
    for th in threads:
        th.join()

    after = probe.tabs()
    blanks_after = len([p for p in after.get("pages", []) if p.get("url") == "about:blank"])

    report = {
        "agents": args.agents,
        "tasks": args.tasks,
        "wall_ms": int((time.time() - t0) * 1000),
        "workers": results,
        "tabs_before": tabs_before,
        "tabs_after": len(after.get("pages", [])),
        "blanks_before": blanks_before,
        "blanks_after": blanks_after,
        "blank_delta": blanks_after - blanks_before,
        "passed": sum(w["passed"] for w in results.values()),
        "total": sum(w["total"] for w in results.values()),
        "second": sum(w["second"] for w in results.values()),
    }
    report["all_pass"] = report["total"] > 0 and report["passed"] == report["total"] and report["second"] == report["total"]

    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({k: report[k] for k in ("agents", "tasks", "wall_ms", "passed", "total",
                                             "second", "blanks_before", "blanks_after",
                                             "blank_delta", "all_pass")}, indent=1))
    for i, w in results.items():
        for r in w["rows"]:
            print(f"  agent{i} t{r['t']} {r['site']:30} "
                  f"{'OK  ' if r['ok'] else 'FAIL'} 2nd={'ok' if r.get('second_ok') else 'no ':3} "
                  f"{r['ms']:5}ms {r.get('err','')}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
