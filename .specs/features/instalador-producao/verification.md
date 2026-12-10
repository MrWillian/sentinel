# instalador-producao verification

**Verdict**: FAIL
**Proofs**: `proofs.md` at 42d6ffe
**Verifier**: independent sub-agent (author != verifier)

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | dev/package.sh | yes |
| C2 | dev/package.sh | yes |
| C3 | dev/package.sh `is_static` | no - a conferência passa sem ler o binário |
| C4 | dev/accept.sh `ok debian:12 widget carrega` | no - prova o carregamento, não o teto de glibc |
| C5 | tests/check_version_sh.rs `check_version_rejects_a_tag_that_differs_from_either_manifest` | yes |
| C6 | tests/workflows.rs `release_publishes_only_after_version_and_acceptance` | yes |
| C7 | tests/workflows.rs `ci_runs_on_pull_requests_and_cannot_publish` | yes |
| C8 | tests/install_release_sh.rs `announces_url_files_and_hashes_before_the_tarball` | yes |
| C9 | tests/install_release_sh.rs `verifies_the_checksum_before_extracting` | yes |
| C10 | tests/install_release_sh.rs `bad_or_missing_checksum_leaves_home_untouched` | yes |
| C11 | dev/accept.sh `ok ubuntu:24.04 instala completo` | yes |
| C12 | tests/install_release_sh.rs `sentinel_version_pins_the_download` | yes |
| C13 | tests/install_release_sh.rs `failed_download_names_the_url_and_changes_nothing` | yes |
| C14 | tests/install_release_sh.rs `unsupported_machine_stops_before_downloading` | yes |
| C15 | tests/install_release_sh.rs `names_the_missing_program_and_accepts_wget` | yes |
| C16 | tests/install_release_sh.rs `truncated_script_does_nothing` | yes |
| C17 | tests/install_release_sh.rs `temporary_files_are_removed_on_success_and_failure` | yes |
| C18 | tests/install_release_sh.rs `propagates_the_install_exit_code` | yes |
| C19 | tests/install_release_sh.rs `runs_under_dash_without_dev_tools_or_sudo` | yes |
| C20 | dev/accept.sh `ok ubuntu:24.04 atualizacao preserva configuracao` | yes |
| C21 | tests/install.rs `unloadable_widget_is_skipped_and_install_succeeds` | yes |
| C22 | tests/install.rs `unloadable_widget_warning_names_libraries_and_versions` | yes |
| C23 | tests/install.rs `unloadable_widget_removes_the_old_one` | yes |
| C24 | tests/install.rs `uninstall_removes_both_binaries_and_restores_settings` | yes |
| C25 | tests/install.rs `uninstall_keeps_binaries_outside_local_bin` | yes |
| C26 | tests/install.rs `uninstall_leaves_only_config_state_and_backups` | yes |
| C27 | tests/install_sh.rs `install_sh_builds_then_installs` | yes |
| C28 | tests/install.rs `install_keeps_the_installed_widget_and_says_so` | yes |
| C29 | tests/install.rs `install_copies_the_sibling_widget` | yes |
| C30 | `rm -f target/release/sentinel-widget && dev/cargo build --release && test -x ...` | yes |
| C31 | tests/install.rs `install_without_any_widget_warns_and_succeeds` | yes |
| C32 | tests/install.rs `install_starts_the_widget_in_a_graphical_session` | yes |
| C33 | tests/install.rs `update_restarts_the_running_widget` | yes |
| C34 | tests/install.rs `uninstall_stops_only_the_installed_widget` | yes |
| C35 | tests/install.rs `without_a_display_the_widget_waits_for_next_login` | no - a condição real não é provada |
| C36 | dev/accept.sh `ok sem GTK suficiente instala sem widget` | yes |
| C37 | dev/accept.sh `ok ubuntu:24.04 desinstala` | yes |
| C38 | tests/version_cli.rs `version_shows_installed_latest_and_update_command` | yes |
| C39 | tests/version_cli.rs `version_survives_failure_and_timeout` | yes |
| C40 | tests/version_cli.rs `only_version_talks_to_github` | no - mais frouxo que a regra |
| C41 | tests/version_cli.rs `version_sends_the_token_when_set` | yes |
| C42 | tests/version_cli.rs `version_never_prints_the_token` | yes |
| C43 | dev/audit-publicacao.sh `ok segredo em outra branch relatado sem o valor` | no - só branch local |
| C44 | tests/install_release_sh.rs `tarball_without_sentinel_changes_nothing` | yes |
| C45 | tests/install_release_sh.rs `home_with_spaces_installs` | yes |
| C46 | tests/install.rs `failed_widget_copy_changes_nothing` | yes |
| C47 | dev/audit-publicacao.sh `ok dados pessoais com arquivo e linha` | yes |
| C48 | tests/license.rs `license_is_apache_2_in_file_manifests_and_readme` | yes |
| C49 | dev/audit-publicacao.sh `ok textos de PRs e issues varridos` | yes |
| C50 | dev/audit-publicacao.sh `ok documentos de estrategia listados` | no - o filtro é mais estreito que o critério |
| C51 | dev/audit-publicacao.sh `ok relatorio dentro do git recusado` | no - cobre metade do critério |
| C52 | dev/audit-publicacao.sh `ok commit e refs lidos registrados` | yes |
| C53 | tests/install.rs `update_stops_every_sentinel_widget_of_the_user` | yes |
| C54 | tests/install.rs `install_without_a_new_widget_leaves_the_running_one` | yes |
| C55 | tests/install.rs `widget_stop_or_start_failure_warns_and_install_succeeds` | yes |
| C56 | `dev/package.sh` `glibc_floor` (linha `ok widget exige glibc 2.34`) | yes - check criado para fechar o achado do Verifier; recusa lista vazia e acima de 2.34, com selftest |
| C57 | tests/install.rs `a_graphical_session_is_display_or_wayland_display_not_empty` | yes - check criado para fechar o achado do Verifier; seis combinações do ambiente |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| `is_static` aprova um binário sem ler nada | `dev/package.sh`: `is_static ''` sai 0 (reproduzido); a chamada passa `$(objdump_in_image -p ...)` e um `objdump` que falha vira texto vazio, então `ok sentinel estatico` sai; `glibc_floor` recusa lista vazia e tem o caso no selftest, `is_static` não (C3) | recusar entrada vazia em `is_static` e somar `! is_static ''` ao `--selftest` | e70b0a3: C3 `package --selftest` |
| O teto de glibc 2.34 do widget não é parte de nenhum check | C4 aponta `ok debian:12 widget carrega`, e debian:12 tem glibc 2.36, então um widget que exige 2.36 passa; a linha que fixa o teto, `ok widget exige glibc 2.34 (piso 2.34)` em `dev/package.sh`, não é citada por check algum | citar a linha `run package \| ok widget exige glibc 2.34 (piso 2.34)` em C4 (ou num check novo) | e70b0a3: C56 `ok widget exige glibc 2.34` |
| `RealSystem::has_display` sem teste | C35 usa `FakeSystem.has_display`; nada no repositório chama `RealSystem::has_display` (`grep` em `tests/` e `src/`), nem o accept sem `DISPLAY`. Meu exemplo (WAYLAND_DISPLAY só, DISPLAY vazia, ambas vazias, nenhuma) passou em HEAD, mas a regra do PROD-40 não está presa | teste que fixe DISPLAY/WAYLAND_DISPLAY ausentes, vazias e definidas em `RealSystem` (processo próprio, para não disputar o ambiente) | e70b0a3: C57 `a_graphical_session_is_display_or_wayland_display_not_empty` |
| `only_version_talks_to_github` é mais frouxo que a regra | `tests/version_cli.rs` varre só `src/` por `github.com`; `widget/src` e URLs montadas em partes ficam fora (C40) | varrer também `widget/src` e `install.sh`, ou fixar por outro meio que só `version.rs` abre conexão com host externo | e70b0a3: C40 `only_version_talks_to_github` |
| A varredura de segredos não prova as refs remotas | `selftest` cria só a branch local `outra`, sem origin: `fetched` é falso e nem `refs/remotes/*` nem `refs/github/*` entram; o PROD-41 pede branches locais e remotas (C43) | no selftest, clonar o repositório de teste e pôr o segredo numa branch só do remoto (e/ou um origin local com `refs/pull`), e exigir o achado | e70b0a3: C43 `audit --selftest` |
| A lista de documentos de estratégia perde termos | exemplo próprio sobre `STRATEGY`: `business model`, `competitor(s)`, `price`, `paid plan`, `concorrência` não casam (`pricing`, `preço`, `concorrentes` casam); o selftest só tem um documento em português (C50) | ampliar a regex e pôr no selftest ao menos um documento em inglês e um com `concorrência` | e70b0a3: C50 `audit --selftest` |
| PROD-46: o caminho sem argumento não é provado | o selftest só recusa dois caminhos dentro do git; ninguém roda `dev/audit-publicacao.sh` sem argumento para ver que grava num diretório temporário novo, fora do git, e imprime onde (C51) | no selftest, rodar sem argumento (com `audit` trocada por um repositório mínimo) e conferir o caminho impresso e que o arquivo existe fora de um work tree | e70b0a3: C51 `audit --selftest` |

Exemplos próprios que passaram em HEAD (descartáveis, não comitados): restauração do `sentinel` e do `sentinel-widget` anteriores quando `write_hooks` falha depois de copiar os dois; `SENTINEL_VERSION` com `v1.2`, `v1.2.3.4`, `v1.2.3-rc1`, `v1.2.`, `vv1.2.3`, `v1.2.3 ` (recusadas) e `v10.20.30`, `1.2.3` (aceitas); `has_display` com seis combinações de ambiente; a regex de dados pessoais com `/home/Ana.Silva-2`, `a+b@sub.corp.co.uk`, `mesa-01.local`, `mesa-012`.
