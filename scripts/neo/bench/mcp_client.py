"""MCP client for the neo v2 benchmark suite.

Deliberately separate from `scripts/neo/harness`: those are the old open/read gates.
These benches test the daily-driver complaints instead:

  * agent tabs that come up blank while the browser window is in the background
  * tab groups an agent cannot join, hold, or trust while other agents work
  * parallel agents in one window
  * a stray new browser window

Every open made here is closed by the same process, pass or fail: finished tasks'
tabs are retained by design, so a leaked tab crowds the shared window and poisons
later runs (that is what made the 2026-12-18 cold runs fail).

Run against the live endpoint (override with NEO_MCP_URL).
"""

import json
import os
import re
import time
import urllib.request

DEFAULT_URL = os.environ.get("NEO_MCP_URL", "http://127.0.0.1:9010/mcp")
HDRS = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}


class NeoError(RuntimeError):
    pass


class Neo:
    """One MCP session. A tool call returns (text, structured_or_None)."""

    def __init__(self, url=None, name="bench"):
        self.url = url or DEFAULT_URL
        self.name = name
        self.sid = None
        self._id = 0
        self._closed = []

    # ---------------------------------------------------------------- transport
    def _post(self, payload, timeout):
        headers = dict(HDRS)
        if self.sid:
            headers["Mcp-Session-Id"] = self.sid
        req = urllib.request.Request(
            self.url, data=json.dumps(payload).encode(), headers=headers, method="POST"
        )
        resp = urllib.request.urlopen(req, timeout=timeout)
        sid = resp.headers.get("Mcp-Session-Id")
        if sid:
            self.sid = sid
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
        if data is None:
            try:
                data = json.loads(body)
            except json.JSONDecodeError:
                data = None
        return data

    def init(self):
        self._id += 1
        r = self._post(
            {
                "jsonrpc": "2.0",
                "id": self._id,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": self.name, "version": "1"},
                },
            },
            timeout=60,
        )
        self._post({"jsonrpc": "2.0", "method": "notifications/initialized"}, timeout=30)
        return (r or {}).get("result", {}).get("serverInfo", {}).get("version")

    def call(self, tool, args, timeout=180):
        self._id += 1
        payload = {
            "jsonrpc": "2.0",
            "id": self._id,
            "method": "tools/call",
            "params": {"name": tool, "arguments": dict(args)},
        }
        r = self._post(payload, timeout=timeout)
        if r is None:
            raise NeoError("no response")
        if "error" in r:
            raise NeoError(str(r["error"].get("message", r["error"])))
        res = r.get("result") or {}
        text = "\n".join(
            c.get("text", "") for c in res.get("content", []) if isinstance(c, dict)
        )
        if res.get("isError"):
            raise NeoError(text.strip() or "tool error")
        data = res.get("structuredContent")
        if not isinstance(data, dict) or not data:
            data = None
        return text, data

    # ------------------------------------------------------------------- tools
    def run(self, code, timeout=60, max_chars=None):
        args = {"code": code, "timeout": timeout * 1000}
        if max_chars:
            args["maxChars"] = max_chars
        text, data = self.call("run", args, timeout=timeout + 45)
        value = (data or {}).get("value")
        if isinstance(value, str):
            try:
                value = json.loads(value)
            except json.JSONDecodeError:
                pass
        return value if data else text

    def tabs_raw(self):
        return self.call("tabs", {"action": "list"})

    def tabs(self):
        """Parsed listing: [{'id','url','title','group'}], ownership ignored."""
        text, _ = self.tabs_raw()
        out = []
        for line in text.splitlines():
            m = re.match(r"\[(\d+)\] (\S+)(?: \((.*)\))?", line.strip())
            if not m:
                continue
            group = re.search(r"\[group ([0-9A-F]+)\]", line)
            out.append(
                {
                    "id": int(m.group(1)),
                    "url": m.group(2),
                    "title": m.group(3) or "",
                    "group": group.group(1) if group else None,
                }
            )
        return out

    def windows(self):
        text, data = self.call("windows", {"action": "list"})
        if data and data.get("windows"):
            return data["windows"]
        out = []
        for m in re.finditer(r"Window (\d+) \(([^,]+), (\d+) tabs", text):
            out.append(
                {"windowId": int(m.group(1)), "type": m.group(2), "tabCount": int(m.group(3))}
            )
        return out

    def window_ids(self):
        return sorted(w.get("windowId", w.get("window_id")) for w in self.windows())

    def open(self, url=None, group_id=None, timeout=180):
        args = {"action": "new"}
        if url:
            args["url"] = url
        if group_id:
            args["groupId"] = group_id
        text, _ = self.call("tabs", args, timeout=timeout)
        m = re.search(r"page (\d+)", text) or re.search(r"\[\s*(\d+)\]", text)
        if not m:
            raise NeoError(f"open: no page id in reply: {text.strip()[:120]}")
        pid = int(m.group(1))
        self._closed.append(pid)
        return pid

    def read(self, page, timeout=60):
        text, _ = self.call("read", {"page": page}, timeout=timeout)
        return text

    def close(self, page):
        try:
            self.call("tabs", {"action": "close", "page": page}, timeout=60)
        except NeoError:
            pass
        if page in self._closed:
            self._closed.remove(page)

    def close_all(self):
        for pid in list(self._closed):
            self.close(pid)

    # ------------------------------------------------------------------- groups
    def group_create(self, pages, title=None, group_id=None, color=None, timeout=120):
        args = {"action": "create", "pages": list(pages)}
        if title:
            args["title"] = title
        if color:
            args["color"] = color
        if group_id:
            args["groupId"] = group_id
        return self.call("tab_groups", args, timeout=timeout)

    def group_list(self):
        return self.call("tab_groups", {"action": "list"}, timeout=120)

    def group_update(self, group_id, **kw):
        args = {"action": "update", "groupId": group_id}
        args.update(kw)
        return self.call("tab_groups", args, timeout=120)

    def group_close(self, group_id):
        try:
            self.call("tab_groups", {"action": "close", "groupId": group_id}, timeout=90)
        except NeoError:
            pass

    def group_ungroup(self, pages):
        try:
            self.call("tab_groups", {"action": "ungroup", "pages": list(pages)}, timeout=90)
        except NeoError:
            pass


# `[<id>] "<title>" (<color>)[ [COLLAPSED]] window <n> pages: <ids>`, and on
# builds without the window field, the same line up to ` pages:`.
GROUP_LINE = re.compile(
    r'\[([0-9A-Fa-f]+)\] "([^"]*)" \(([a-z]+)\)(?: \[COLLAPSED\])?'
    r'(?: window (\d+))? pages: ([0-9, ]+|\(none\))'
)
GROUPED = re.compile(r"grouped into \[([0-9A-Fa-f]+)\]")


def parse_groups_text(text):
    """Parse the text form of `tab_groups list` / create replies into dicts."""
    out = {}
    for line in (text or "").splitlines():
        m = GROUP_LINE.search(line)
        if not m:
            continue
        pages = [] if m.group(5).strip() == "(none)" else [
            int(p) for p in re.findall(r"\d+", m.group(5))
        ]
        out[m.group(1)] = {
            "title": "" if m.group(2) == "(unnamed)" else m.group(2),
            "color": m.group(3),
            "collapsed": "[COLLAPSED]" in line,
            "windowId": int(m.group(4)) if m.group(4) else None,
            "pages": pages,
        }
    return out


def parse_groups(data, text=""):
    """Normalize a group reply to a dict keyed by group id.

    This build often omits `structuredContent`, so the text form is the
    authoritative input and the structured form is only preferred when it is
    actually present.
    """
    structured = {}
    for g in (data or {}).get("groups", []):
        gid = g.get("groupId") or g.get("group_id")
        pages = g.get("pageIds") or g.get("page_ids") or []
        structured[gid] = {
            "title": g.get("title", ""),
            "color": g.get("color", ""),
            "collapsed": bool(g.get("collapsed")),
            "windowId": g.get("windowId") or g.get("window_id"),
            "pages": [int(p) for p in pages],
        }
    return structured or parse_groups_text(text)


def wait_for(fn, timeout=15, interval=0.5):
    """Poll fn() until it returns truthy; returns (value, elapsed) or (None, elapsed)."""
    t0 = time.time()
    while time.time() - t0 < timeout:
        value = fn()
        if value:
            return value, time.time() - t0
        time.sleep(interval)
    return None, time.time() - t0


def content_ok(text):
    """A read counts as loaded content when it has real text, not an empty/blank page."""
    stripped = re.sub(r"\s+", " ", (text or "")).strip()
    if len(stripped) < 40:
        return False
    return "about:blank" not in stripped.lower()[:60]
