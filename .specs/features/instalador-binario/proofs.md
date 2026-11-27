# instalador-binario proofs

**HEAD**: 11f5cc4
**Tree**: clean
**Shell**: /bin/sh
**Result**: 23 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run unit / test install_copies_binary_to_local_bin ... ok` | pass |
| C2 | `run unit / test install_hooks_point_to_local_bin ... ok` | pass |
| C3 | `run unit / test install_unit_execs_local_bin ... ok` | pass |
| C4 | `run unit / test install_from_local_bin_keeps_file ... ok` | pass |
| C5 | `run unit / test install_replaces_existing_binary_by_rename ... ok` | pass |
| C6 | `run unit / test install_copy_failure_exits_nonzero_without_changes ... ok` | pass |
| C7 | `run unit / test install_warns_when_local_bin_not_in_path ... ok` | pass |
| C8 | `run unit / test install_prints_installed_binary_path ... ok` | pass |
| C9 | `run unit / test install_restarts_unit_after_enable ... ok` | pass |
| C10 | `run unit / test install_stops_systemctl_calls_after_first_failure ... ok` | pass |
| C11 | `run unit / test install_twice_leaves_only_sentinel_in_local_bin ... ok` | pass |
| C12 | `run unit / test uninstall_removes_binary_after_unit ... ok` | pass |
| C13 | `run unit / test uninstall_never_removes_binary_outside_local_bin ... ok` | pass |
| C14 | `run unit / test uninstall_without_binary_succeeds ... ok` | pass |
| C15 | `run unit / test uninstall_from_local_bin_removes_itself ... ok` | pass |
| C16 | `run unit / test uninstall_warns_when_binary_removal_fails ... ok` | pass |
| C17 | `run unit / test install_sh_builds_then_installs ... ok` | pass |
| C18 | `run unit / test install_sh_stops_when_build_fails ... ok` | pass |
| C19 | `run unit / test install_sh_propagates_install_failure ... ok` | pass |
| C20 | `run unit / test install_sh_runs_under_posix_sh ... ok` | pass |
| Build | `dev/cargo build --all-targets` | pass |
| Build | `dev/cargo clippy --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --check` | pass |

## Output

`Run unit` - exit 0

```

running 3 tests
test bind_uses_loopback_and_configured_port ... ok
test health_returns_200_with_token ... ok
test requests_without_valid_token_get_401_and_no_side_effects ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s

     Running tests/status_cli.rs (target/debug/deps/status_cli-4c6ab0139b341d69)

running 2 tests
test status_prints_daemon_parado_and_exits_1 ... ok
test status_lists_sessions_and_pending_requests ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```
