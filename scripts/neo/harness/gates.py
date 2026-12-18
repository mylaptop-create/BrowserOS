#!/usr/bin/env python3
"""Acceptance gates for BrowserOS neo — native MCP, persistent session.

Usage: gates.py [--gates seq,par3,par5] [--out file.json]
Exit code 0 = all requested gates passed.
"""
import argparse
import json
import re
import os
import sys
import time
import urllib.request

BASE = os.environ.get("NEO_MCP_URL", "http://127.0.0.1:9010/mcp")
HDRS = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}

SEQ_SITES = [
    ("gemini", "https://gemini.google.com/app"),
    ("chatgpt", "https://chatgpt.com/"),
    ("aistudio", "https://aistudio.google.com/"),
    ("flow", "https://flow.google.com/"),
    ("dokploy_docs", "https://docs.dokploy.com/docs/core"),
    ("dokploy_site", "https://dokploy.com/"),
    ("coolify_docs", "https://docs.coolify.io/"),
]

PAR3 = [
    ("dokploy_docs", "https://docs.dokploy.com/docs/core"),
    ("coolify_docs", "https://docs.coolify.io/"),
    ("flow", "https://flow.google.com/"),
]

PAR5 = PAR3 + [
    ("gemini", "https://gemini.google.com/app"),
    ("chatgpt", "https://chatgpt.com/"),
]


class Client:
    def __init__(self):
        self.sid = None
        self._id = 0

    def _post(self, payload, timeout=90):
        headers = dict(HDRS)
        if self.sid:
            headers["Mcp-Session-Id"] = self.sid
        req = urllib.request.Request(
            BASE, data=json.dumps(payload).encode(), headers=headers, method="POST"
        )
        resp = urllib.request.urlopen(req, timeout=timeout)
        new_sid = resp.headers.get("Mcp-Session-Id")
        if new_sid:
            self.sid = new_sid
        body = resp.read().decode(errors="ignore")
        data = None
        for line in body.splitlines():
            if line.startswith("data: "):
                try:
                    obj = json.loads(line[6:])
                except json.JSONDecodeError:
                    continue
                if obj.get("id") == payload.get("id"):
                    data = obj
        return data

    def init(self):
        self._id += 1
        r = self._post({
            "jsonrpc": "2.0", "id": self._id, "method": "initialize",
            "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "gates", "version": "1"}},
        })
        self._post({"jsonrpc": "2.0", "method": "notifications/initialized"})
        return r["result"]["serverInfo"]["version"] if r else None

    def call(self, tool, args, timeout=90):
        self._id += 1
        payload = {"jsonrpc": "2.0", "id": self._id, "method": "tools/call",
                   "params": {"name": tool, "arguments": dict(args)}}
        r = self._post(payload, timeout=timeout)
        if r is None:
            raise RuntimeError("no response")
        if "error" in r:
            raise RuntimeError(r["error"].get("message", str(r["error"])))
        res = r["result"]
        if res.get("isError"):
            text = res.get("content", [{}])[0].get("text", "")
            raise RuntimeError(text)
        if isinstance(res.get("structuredContent"), dict) and res["structuredContent"]:
            return res["structuredContent"]
        text = res.get("content", [{}])[0].get("text", "")
        try:
            return json.loads(text)
        except json.JSONDecodeError:
            return {"text": text}

    def run(self, code, timeout=120):
        # the tool's `timeout` is in milliseconds
        return self.call("run", {"code": code, "timeout": 60000}, timeout=timeout + 30)

    def tabs(self):
        return self.call("tabs", {"action": "list"})


def parse_value(r):
    v = r.get("value")
    if isinstance(v, str):
        try:
            return json.loads(v)
        except json.JSONDecodeError:
            return v
    return v


def open_and_read(c, url):
    """One run call: open + read (the strict shape that failed before)."""
    return parse_value(c.run(
        'const p = await browser.open(%s); const t = await p.read();'
        'return { id: p.id, head: String(t).slice(0, 40) };' % json.dumps(url)
    ))


def parallel(c, items):
    urls = [u for _, u in items]
    code = (
        "const urls = %s;\n"
        "const res = await Promise.all(urls.map(async (u, i) => {\n"
        "  try { const p = await browser.open(u); const t = await p.read();\n"
        "        return { i, ok: true, id: p.id, head: String(t).slice(0, 20) }; }\n"
        "  catch (e) { return { i, ok: false, err: String(e).slice(0, 70) }; }\n"
        "}));\n"
        "return res;" % json.dumps(urls)
    )
    return parse_value(c.run(code))


def _close(c, pid):
    """Best-effort close so a gate never leaks its page into the shared window."""
    if not pid:
        return
    try:
        c.call("tabs", {"action": "close", "page": pid})
    except Exception:  # noqa: BLE001
        pass


def gate_seq(c):
    res = []
    for name, url in SEQ_SITES:
        t0 = time.time()
        pid = None
        try:
            v = open_and_read(c, url)
            ok = isinstance(v, dict) and v.get("head")
            pid = v.get("id") if isinstance(v, dict) else None
            res.append({"site": name, "ok": bool(ok), "ms": int((time.time() - t0) * 1000)})
        except Exception as e:  # noqa: BLE001
            res.append({"site": name, "ok": False, "ms": int((time.time() - t0) * 1000),
                        "err": str(e)[:90]})
        _close(c, pid)
    return res


def gate_par(c, items, label):
    t0 = time.time()
    try:
        rows = parallel(c, items)
    except Exception as e:  # noqa: BLE001
        rows = [{"i": i, "ok": False, "err": str(e)[:70]} for i in range(len(items))]
    out = [{"site": items[r.get("i", 0)][0], "ok": bool(r.get("ok")),
            "err": r.get("err")} for r in rows]
    for r in rows:
        _close(c, r.get("id"))
    return out, int((time.time() - t0) * 1000)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gates", default="seq,par3,par5")
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    c = Client()
    version = c.init()
    report = {"version": version, "session": c.sid, "gates": {}}

    for g in args.gates.split(","):
        g = g.strip()
        if g == "seq":
            res = gate_seq(c)
            report["gates"]["seq"] = {"rows": res,
                                      "passed": sum(r["ok"] for r in res), "total": len(res)}
        elif g in ("par3", "par5"):
            items = PAR3 if g == "par3" else PAR5
            rows, ms = gate_par(c, items, g)
            report["gates"][g] = {"rows": rows, "ms": ms,
                                  "passed": sum(r["ok"] for r in rows), "total": len(rows)}

    tab_text = c.tabs().get("text", "")
    tab_lines = re.findall(r"^\[(\d+)\] (\S+)", tab_text, re.M)
    report["blanks"] = sum(1 for _, url in tab_lines if url.startswith("about:blank"))
    report["tabs"] = len(tab_lines)

    ok_all = all(v["passed"] == v["total"] for v in report["gates"].values())
    report["all_pass"] = ok_all

    if args.out:
        with open(args.out, "w") as f:
            json.dump(report, f, indent=1)
    print(json.dumps(report, indent=1))
    return 0 if ok_all else 1


if __name__ == "__main__":
    sys.exit(main())
