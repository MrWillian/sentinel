# instalador-producao proofs

Provas geradas no head 52f4f29. O commit que traz este arquivo muda só ele, então o gate não foi refeito depois dele.

**HEAD**: 52f4f29
**Tree**: clean
**Shell**: /bin/sh
**Result**: 60 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run package / ok build locked na imagem de dev/Dockerfile` | pass |
| C2 | `run package / ok tarball e SHA256SUMS` | pass |
| C3 | `run package / ok sentinel estatico` | pass |
| C4 | `run accept / ok debian:12 widget carrega` | pass |
| C5 | `run unit / test check_version_rejects_a_tag_that_differs_from_either_manifest ... ok` | pass |
| C6 | `run unit / test release_publishes_only_after_version_and_acceptance ... ok` | pass |
| C7 | `run unit / test ci_runs_on_pull_requests_and_cannot_publish ... ok` | pass |
| C8 | `run unit / test announces_url_files_and_hashes_before_the_tarball ... ok` | pass |
| C9 | `run unit / test verifies_the_checksum_before_extracting ... ok` | pass |
| C10 | `run unit / test bad_or_missing_checksum_leaves_home_untouched ... ok` | pass |
| C11 | `run accept / ok ubuntu:24.04 instala completo` | pass |
| C12 | `run unit / test sentinel_version_pins_the_download ... ok` | pass |
| C13 | `run unit / test failed_download_names_the_url_and_changes_nothing ... ok` | pass |
| C14 | `run unit / test unsupported_machine_stops_before_downloading ... ok` | pass |
| C15 | `run unit / test names_the_missing_program_and_accepts_wget ... ok` | pass |
| C16 | `run unit / test truncated_script_does_nothing ... ok` | pass |
| C17 | `run unit / test temporary_files_are_removed_on_success_and_failure ... ok` | pass |
| C18 | `run unit / test propagates_the_install_exit_code ... ok` | pass |
| C19 | `run unit / test runs_under_dash_without_dev_tools_or_sudo ... ok` | pass |
| C20 | `run accept / ok ubuntu:24.04 atualizacao preserva configuracao` | pass |
| C21 | `run unit / test unloadable_widget_is_skipped_and_install_succeeds ... ok` | pass |
| C22 | `run unit / test unloadable_widget_warning_names_libraries_and_versions ... ok` | pass |
| C23 | `run unit / test unloadable_widget_removes_the_old_one ... ok` | pass |
| C24 | `run unit / test uninstall_removes_both_binaries_and_restores_settings ... ok` | pass |
| C25 | `run unit / test uninstall_keeps_binaries_outside_local_bin ... ok` | pass |
| C26 | `run unit / test uninstall_leaves_only_config_state_and_backups ... ok` | pass |
| C27 | `run unit / test install_sh_builds_then_installs ... ok` | pass |
| C28 | `run unit / test install_keeps_the_installed_widget_and_says_so ... ok` | pass |
| C29 | `run unit / test install_copies_the_sibling_widget ... ok` | pass |
| C30 | `rm -f target/release/sentinel-widget && dev/cargo build --release && test -x target/release/sentinel-widget &&` | pass |
| C31 | `run unit / test install_without_any_widget_warns_and_succeeds ... ok` | pass |
| C32 | `run unit / test install_starts_the_widget_in_a_graphical_session ... ok` | pass |
| C33 | `run unit / test update_restarts_the_running_widget ... ok` | pass |
| C34 | `run unit / test uninstall_stops_only_the_installed_widget ... ok` | pass |
| C35 | `run unit / test without_a_display_the_widget_waits_for_next_login ... ok` | pass |
| C36 | `run accept / ok sem GTK suficiente instala sem widget` | pass |
| C37 | `run accept / ok ubuntu:24.04 desinstala` | pass |
| C38 | `run unit / test version_shows_installed_latest_and_update_command ... ok` | pass |
| C39 | `run unit / test version_survives_failure_and_timeout ... ok` | pass |
| C40 | `run unit / test only_version_talks_to_github ... ok` | pass |
| C41 | `run unit / test version_sends_the_token_when_set ... ok` | pass |
| C42 | `run unit / test version_never_prints_the_token ... ok` | pass |
| C43 | `run audit / ok segredo em outra branch relatado sem o valor` | pass |
| C44 | `run unit / test tarball_without_sentinel_changes_nothing ... ok` | pass |
| C45 | `run unit / test home_with_spaces_installs ... ok` | pass |
| C46 | `run unit / test failed_widget_copy_changes_nothing ... ok` | pass |
| C47 | `run audit / ok dados pessoais com arquivo e linha` | pass |
| C48 | `run unit / test license_is_apache_2_in_file_manifests_and_readme ... ok` | pass |
| C49 | `run audit / ok textos de PRs e issues varridos` | pass |
| C50 | `run audit / ok documentos de estrategia listados` | pass |
| C51 | `run audit / ok relatorio dentro do git recusado` | pass |
| C52 | `run audit / ok commit e refs lidos registrados` | pass |
| C53 | `run unit / test update_stops_every_sentinel_widget_of_the_user ... ok` | pass |
| C54 | `run unit / test install_without_a_new_widget_leaves_the_running_one ... ok` | pass |
| C55 | `run unit / test widget_stop_or_start_failure_warns_and_install_succeeds ... ok` | pass |
| C56 | `run package / ok widget exige glibc 2.34 (piso 2.34)` | pass |
| C57 | `run unit / test a_graphical_session_is_display_or_wayland_display_not_empty ... ok` | pass |
| Build | `dev/cargo build --workspace --all-targets` | pass |
| Build | `dev/cargo clippy --workspace --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --all --check` | pass |

## Output

`Run package` - exit 0

```
Compiling sentinel v0.1.0 (/work)
    Finished `release` profile [optimized] target(s) in 7.56s
   Compiling sentinel v0.1.0 (/work)
   Compiling sentinel-widget v0.1.0 (/work/widget)
    Finished `release` profile [optimized] target(s) in 7.21s
ok build locked na imagem de dev/Dockerfile
ok tarball e SHA256SUMS
ok sentinel estatico
ok widget exige glibc 2.34 (piso 2.34)
pacote: dist/sentinel-v0.1.0-x86_64-linux.tar.gz
```

`Run accept` - exit 0

```
ok ubuntu:24.04 instala completo
ok ubuntu:24.04 atualizacao preserva configuracao
ok ubuntu:24.04 desinstala
tempo do comando: 0s
tempo do comando: 0s
ok ubuntu:24.04 widget abre, reinicia e fecha
ok debian:12 widget carrega
ok ubuntu:22.04 widget abre, reinicia e fecha
ok sem GTK suficiente instala sem widget
```

`Run unit` - exit 0

```
test sse::tests::retries_every_two_seconds_when_down ... ok

test result: ok. 67 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 2.01s

     Running unittests src/main.rs (target/debug/deps/sentinel_widget-df1a3b847968019e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests examples/minimal.rs (target/debug/examples/minimal-46cddd2a56075cfa)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`Run audit` - exit 0

```
ok segredo em outra branch relatado sem o valor
ok segredo so em ref remota relatado sem o valor
ok dados pessoais com arquivo e linha
ok textos de PRs e issues varridos
ok documentos de estrategia listados
ok relatorio dentro do git recusado
ok sem argumento grava num diretorio temporario novo, fora do git
ok commit e refs lidos registrados
```

`rm -f target/release/sentinel-widget && dev/cargo build --release && test -x target/release/sentinel-widget &&` - exit 0

```
Compiling sentinel v0.1.0 (/work)
    Finished `release` profile [optimized] target(s) in 1.38s
```
