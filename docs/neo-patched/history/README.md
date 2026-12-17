# History archive — BrowserOS neo fixes (public record)

This folder is the public, consolidated record of the neo `0.0.108` fix work:
what was found, fixed, verified, and what remains open. It is kept next to the
patched sources so the whole history travels with the branch.

## What is here

| Path | Contents |
|---|---|
| `reports/MASTER-TRACKER.md` | chronological master log of every wave/agent decision |
| `reports/FINAL-REPORT.md` | first full report (root causes, gates, rollback drill) |
| `reports/FINAL-REPORT-v2.md` | later consolidated report (plus open items) |
| `reports/MANIFEST-0.0.108-backup.md` | manifest of the 0.0.108 build backup archive |
| `2026-12-13-tracking/00-INDEX.md` | index of the tracking set |
| `2026-12-13-tracking/01-ISSUES-FOUND.md` | original issue inventory |
| `2026-12-13-tracking/02-FIXES-IMPLEMENTED.md` | fixes as landed |
| `2026-12-13-tracking/03-FIXES-VERIFIED.md` | live verification evidence |
| `2026-12-13-tracking/04-TESTING-LOG.md` | full test log (T-1 … T-82+) |
| `2026-12-13-tracking/05-GITHUB-ISSUES.md` | upstream issues/PR filing record |
| `2026-12-13-tracking/06-VPS-TESTING-LOG.md` | remote test-instance log |
| `2026-12-13-tracking/07-BACKUP-AND-SAFETY.md` | backup/restore and secrecy rules |
| `2026-12-13-tracking/08-WAVE2-FLEET-PLAN.md` | wave-2 plan |
| `2026-12-13-tracking/09-CONSOLIDATED-STATUS.md` | canonical status board |
| `wave2/*.md` | fix-v5/v6 spec, final wave reports, regression suite report |

## Notes

- Credentials, SSH aliases, profile databases and cookies are **not** part of this
  archive (or are redacted). This folder only carries engineering logs.
- Binary artefacts live outside git in `/media/yash/UbuntuData/Github/_neo-backups/`
  (the two `browseros-neo-build-*.tar.gz` archives, one level above `BrowserOS-Neo`).
- `docs/neo-patched/STATUS.md` is the live, current issue board — read that first.
