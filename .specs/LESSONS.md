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

## Quarantined (failed when applied - ignore)

A confirmed lesson that recurred alongside failure. Kept for the maintainer to review.

_none_
