# LESSONS - auto-maintained by scripts/lessons.py

> Machine-owned. Do NOT hand-edit. Changes are overwritten on the next `lessons.py` write.
> Canonical state lives in `.specs/lessons.json`. Edit lessons only via the script.
> promote_threshold=2 distinct features · window_days=45 · quarantine_threshold=2

## Confirmed (load these at Plan/Checks)

Corroborated across multiple features. Safe to apply as guidance.

_none_

## Candidates (under observation - do NOT load as guidance yet)

Seen once or not yet corroborated. Tracked, not trusted.

### L-001 - When a rule is ignore-until-X, emit the forbidden input in the window before X; proving X later works is not the same test
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `notifier/dbus` · harmful: 0
- features: endurecimento-aprovacao
- evidence: C24 (notifier/dbus)
- last seen: 2026-11-20T20:38:52Z

### L-002 - Prove a bound of N with an N+1 distinctive payload, not a much larger uniform string that would still cut under N+1
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `render` · harmful: 0
- features: endurecimento-aprovacao
- evidence: C9 (render)
- last seen: 2026-11-20T20:38:52Z

### L-003 - When a criterion names several characters at a boundary, put each one on that boundary in the selected test
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `render` · harmful: 0
- features: endurecimento-aprovacao
- evidence: C14 (render)
- last seen: 2026-11-20T20:38:52Z

### L-004 - When a criterion names two display forms, assert both on the surface the user sees
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `render` · harmful: 0
- features: endurecimento-aprovacao
- evidence: C15 (render)
- last seen: 2026-11-20T20:38:52Z

### L-005 - When a criterion names two entry points, the selected proof must cover both, or each needs its own check
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `hook,status` · harmful: 0
- features: endurecimento-aprovacao
- evidence: C23 (hook,status)
- last seen: 2026-11-20T20:38:52Z

### L-006 - Assert the installed unit ExecStart line against the destination path, not against the function that writes the file
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `installer` · harmful: 0
- features: instalador-binario
- evidence: C3 (installer)
- last seen: 2026-11-27T01:32:14Z

### L-007 - Use a stable temp name in the destination directory so a later process rename replaces an interrupted copy
- signal: `ac_gap` · recurrence: 1 feature(s) · scope: `installer` · harmful: 0
- features: instalador-binario
- evidence: C11 (installer)
- last seen: 2026-11-27T01:32:14Z

### L-008 - A shell check that reads a tool's output must refuse empty output, or a failing tool makes it pass; give each check a selftest case for the empty input.
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `dev/package.sh` · harmful: 0
- features: instalador-producao
- evidence: C3 (dev/package.sh)
- last seen: 2026-12-10T00:56:31Z

### L-009 - When a criterion states a numeric ceiling, cite the proof line that fixes that number, not one that only shows the artifact works on a newer host.
- signal: `spec_precision_gap` · recurrence: 1 feature(s) · scope: `specs` · harmful: 0
- features: instalador-producao
- evidence: C4 (specs)
- last seen: 2026-12-10T00:56:31Z

### L-010 - A rule read from the real environment needs a test of the real reader; pass the environment as a function so the test does not touch process state.
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `src/installer` · harmful: 0
- features: instalador-producao
- evidence: C35 (src/installer)
- last seen: 2026-12-10T00:56:31Z

### L-011 - A scan that proves 'only this file does X' must cover every crate and match the name case-insensitively, not one literal.
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `tests` · harmful: 0
- features: instalador-producao
- evidence: C40 (tests)
- last seen: 2026-12-10T00:56:31Z

### L-012 - Prove a repository scan on each kind of ref it claims to read, including refs that exist only as remote-tracking.
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `dev/audit-publicacao.sh` · harmful: 0
- features: instalador-producao
- evidence: C43 (dev/audit-publicacao.sh)
- last seen: 2026-12-10T00:56:31Z

### L-013 - A keyword list needs selftest documents in every language the repository uses, not just one.
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `dev/audit-publicacao.sh` · harmful: 0
- features: instalador-producao
- evidence: C50 (dev/audit-publicacao.sh)
- last seen: 2026-12-10T00:56:31Z

### L-014 - Both branches of an 'if argument, else default' rule need a test; the default branch is the one that gets skipped.
- signal: `weak_test` · recurrence: 1 feature(s) · scope: `dev/audit-publicacao.sh` · harmful: 0
- features: instalador-producao
- evidence: C51 (dev/audit-publicacao.sh)
- last seen: 2026-12-10T00:56:31Z

### L-015 - When the widget rebuilds state from an incremental stream event, carry every field the snapshot has and test the snapshot plus event sequence
- signal: `ac_gap` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: widget/src/model.rs apply_request
- last seen: 2026-12-24T22:47:54Z

### L-016 - Exercise every registered route in the authentication test
- signal: `weak_test` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: C37
- last seen: 2026-12-24T22:47:54Z

### L-017 - Prove daemon and CLI rules through the real daemon and command, not only the formatter
- signal: `weak_test` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: C24 C32 C46
- last seen: 2026-12-24T22:47:54Z

### L-018 - Include every shipped source, the plugin among them, in a never-reads assertion
- signal: `weak_test` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: C36 C68
- last seen: 2026-12-24T22:47:54Z

### L-019 - When a criterion says a session expires, assert it leaves the list, not only that the process is dead
- signal: `weak_test` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: C19
- last seen: 2026-12-24T22:47:54Z

### L-020 - Test guards on observe-only agents with a session the daemon has never seen
- signal: `ac_gap` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: C76
- last seen: 2026-12-24T22:47:54Z

### L-021 - Write every retention limit of a dedup set into its criterion
- signal: `spec_precision_gap` · recurrence: 1 feature(s) · harmful: 0
- features: multiagente
- evidence: Cursor AC 2
- last seen: 2026-12-24T22:47:54Z

## Quarantined (failed when applied - ignore)

A confirmed lesson that recurred alongside failure. Kept for the maintainer to review.

_none_
