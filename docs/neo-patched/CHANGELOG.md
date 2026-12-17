# Changelog — `neo/0.0.108-patched`

Branch base: upstream `browseros-ai/BrowserOS` `main` @ `8748f36cc`.
All commits below are on top of that base (oldest → newest).

## Stack assembly (rebases onto upstream main)

- `d1d8b7195` — rebase PRs #4053 #4049 #4051 onto main HEAD; run.rs union
- `4062aa1d2` — rebase PR #4052 onto main HEAD + stacked PRs
- `f9195a42f` — rebase PR #4050 onto main HEAD + stacked PRs
- `98c68d803` — rebase PR #4043 onto main HEAD + stacked PRs
- `20c132164` — port local fix-v6 (pages/target/app) onto main+PR stack
- `8bf154be9` — transplant `PageAccess` during-load admission + merged target tests
- `156de2743` — bump claw-server version `0.0.104` → `0.0.108` (custom build > feed `0.0.107`)
- `bb426d265` — transplant `open_gate` module + D7 timeout constants
- `c1c218911` — fix bound-create vs upstream reply projection + single-close on failure
- `fa413f0d4` — `forget_created`: registry cleanup without CDP for failed bound opens
- `18134f88e` — app.rs: drop local `result_stamp` boot-id field; help registry via PR4043
- `0e3d53d65` — cargo fmt
- `d00efc916` — load retry: re-seed `PageAccess` from committed entry
- `c44669322` — swap-during-load test: retry-on-committed contract

## Fix wave (`0de14d003`)

```
fix(neo): session re-attach, list projection, grouping receipts, lazy sessions, download events
```

- **pages**: probe owned cached sessions (trichotomy); timeout-synthesized
  `SessionGone` → `Timeout`; value-conditional drop of dead target
- **session**: `DropForget` eviction survives future drop (exempting
  `Page.setInterceptFileChooserDialog`, whose lease owns restore); case-insensitive
  `no session with given id` matching in CDP errors
- **navigation**: retry acquisition/send once on refusal-class only
- **target**: absent placement (either side) passes `page_matches` / `eligible` /
  `admitted_cached` / `project_reply`; raw close on failed opens; group-join retry loop
  on committed incarnation; retain receipt when load resolves committed tab (restores
  auto-group capture); `placement_compatible`
- **events**: relay skips transient admission errors, exits on terminal scope errors;
  targeted unbounded download event receivers, pinned session in `download()`
- **claw-server**: lazy legacy sessions (ephemeral until real work), dead-handle intent,
  handle reservation only when persisted; fast sweep expiry for empty sessions; cockpit
  pageless filtering; `tab_groups create` applies requested colour
- **tests**: core 486, mcp 272, claw-server lib 1052, canonical 53, routes 56

## Docs & harnesses

- `docs/neo-patched/` — README, STATUS board, TEST-EVIDENCE, this changelog
- `scripts/neo/` — local build recipe, manual install helper, acceptance harnesses
