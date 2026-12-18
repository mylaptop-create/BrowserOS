#!/usr/bin/env python3
"""Cold-path stress: every iteration uses a brand-new MCP session (worst case).

Each iteration: initialize -> open -> read -> close. Reports per-iteration ms/ok.
usage: cold.py [--n 12]
"""
import argparse
import json
import sys
import time

sys.path.insert(0, "/tmp/opencode")
from gates import Client, parse_value  # noqa: E402

URLS = [
    "https://example.com",
    "https://httpbin.org/html",
    "https://www.wikipedia.org/",
    "https://docs.coolify.io/",
    "https://developer.mozilla.org/en-US/",
    "https://gemini.google.com/app",
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=12)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    rows = []
    for i in range(args.n):
        url = URLS[i % len(URLS)]
        t0 = time.time()
        c = Client()
        try:
            c.init()
            # The read error is returned as data (not thrown) so the created page id is still
            # known: every iteration closes its tab, pass or fail, and never leaks an orphan
            # tab into the shared window (leaked tabs are what made later cold runs fail).
            v = parse_value(c.run(
                'let p; try { p = await browser.open(%s); } catch (e) { return { err: String(e).slice(0, 90) }; }\n'
                'let t; try { t = await p.read(); } catch (e) { return { id: p.id, err: "read failed: " + String(e).slice(0, 80) }; }\n'
                'return { id: p.id, head: String(t).slice(0, 20) };' % json.dumps(url)
            ))
            ok = isinstance(v, dict) and bool(v.get("head"))
            pid = v.get("id") if isinstance(v, dict) else None
            second = None
            if ok and pid:
                try:
                    parse_value(c.run(
                        'const p = browser.page(%s); const t = await p.read();'
                        'return { head: String(t).slice(0, 16) };' % pid
                    ))
                    second = True
                except Exception:  # noqa: BLE001
                    second = False
            if pid:
                try:
                    c.call("tabs", {"action": "close", "page": pid})
                except Exception:  # noqa: BLE001
                    pass
            row = {"i": i, "site": url.split("//")[1][:26], "ok": ok,
                   "second": second, "ms": int((time.time() - t0) * 1000)}
            if not ok and isinstance(v, dict) and v.get("err"):
                row["err"] = v["err"]
            rows.append(row)
        except Exception as e:  # noqa: BLE001
            rows.append({"i": i, "site": url.split("//")[1][:26], "ok": False,
                         "ms": int((time.time() - t0) * 1000), "err": str(e)[:70]})

    report = {"rows": rows,
              "passed": sum(r["ok"] for r in rows),
              "total": len(rows),
              "second": sum(1 for r in rows if r.get("second")),
              "slow": sum(1 for r in rows if r["ms"] > 8000),
              "max_ms": max(r["ms"] for r in rows)}
    report["all_pass"] = report["passed"] == report["total"] and report["slow"] == 0
    if args.out:
        json.dump(report, open(args.out, "w"), indent=1)
    print(json.dumps({k: report[k] for k in ("passed", "total", "second", "slow", "max_ms", "all_pass")}))
    for r in rows:
        print(f"  {r['i']:2} {r['site']:26} {'OK  ' if r['ok'] else 'FAIL'} "
              f"2nd={'ok' if r.get('second') else 'no'} {r['ms']:6}ms {r.get('err','')}")
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
