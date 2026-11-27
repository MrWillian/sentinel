# instalador-binario verification

**Verdict**: FAIL
**Proofs**: `proofs.md` at c66fa69
**Verifier**: independent sub-agent (author != verifier)

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `tests/install.rs` `install_copies_binary_to_local_bin` | yes |
| C2 | `tests/install.rs` `install_hooks_point_to_local_bin` | yes |
| C3 | `tests/install.rs` `install_unit_execs_local_bin` | no - expected bytes are `systemd::unit_text`, the function that writes the file |
| C4 | `tests/install.rs` `install_from_local_bin_keeps_file` | yes |
| C5 | `tests/install.rs` `install_replaces_existing_binary_by_rename` | yes |
| C6 | `tests/install.rs` `install_copy_failure_exits_nonzero_without_changes` | yes |
| C7 | `tests/install.rs` `install_warns_when_local_bin_not_in_path` | yes |
| C8 | `tests/install.rs` `install_prints_installed_binary_path` | yes |
| C9 | `tests/install.rs` `install_restarts_unit_after_enable` | yes |
| C10 | `tests/install.rs` `install_stops_systemctl_calls_after_first_failure` | yes |
| C11 | `tests/install.rs` `install_twice_leaves_only_sentinel_in_local_bin` | yes |
| C12 | `tests/install.rs` `uninstall_removes_binary_after_unit` | yes |
| C13 | `tests/install.rs` `uninstall_never_removes_binary_outside_local_bin` | yes |
| C14 | `tests/install.rs` `uninstall_without_binary_succeeds` | yes |
| C15 | `tests/install.rs` `uninstall_from_local_bin_removes_itself` | yes |
| C16 | `tests/install.rs` `uninstall_warns_when_binary_removal_fails` | yes |
| C17 | `tests/install_sh.rs` `install_sh_builds_then_installs` | yes |
| C18 | `tests/install_sh.rs` `install_sh_stops_when_build_fails` | yes |
| C19 | `tests/install_sh.rs` `install_sh_propagates_install_failure` | yes |
| C20 | `tests/install_sh.rs` `install_sh_runs_under_posix_sh` | yes |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| C3 stays green when `ExecStart` is wrong | `tests/install.rs:605` asserts the unit file equals `systemd::unit_text(&paths.bin_file())`. That function is what `systemd::install` writes (`src/installer/systemd.rs:40`). HOME in the test is `unit-bin`, so the whitespace-quoting branch never runs. Dropping `daemon`, or the quotes the edge case requires when HOME contains a space, leaves this assertion true. | Assert the file contains `ExecStart=<HOME>/.local/bin/sentinel daemon`, and the quoted form of that line, on a HOME that contains a space | c67b8c9 (C3) |
| A temp left by an interrupted copy stays in `~/.local/bin` | Edge case: the next `sentinel install` overwrites that temp and removes it by `rename` (INST-09). `place` uses `.sentinel.tmp-{pid}` (`src/installer/binary.rs:19`), so a later process renames a different name. Throwaway at HEAD `f5e2c35`: pre-seeded `$HOME/.local/bin/.sentinel.tmp-0` with `stale-temp` (10 bytes), ran `target/debug/sentinel install`, exit 0, and the file was still there beside `sentinel`. C11 runs both installs in one process, so the pid matches and the leftover never appears. | Use one stable temp name in that directory so `rename` replaces the interrupted file, and pre-seed that name in the INST-09 test | 11f5cc4 (C11) |
