# sentinel update Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/sentinel-update/design.md`
**Status**: Approved
**Approved**: 2026-12-19 - user: "dono, 2026-12-19"
**Build**: `dev/cargo build --workspace --all-targets --locked; dev/cargo clippy --workspace --all-targets --locked -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets --locked 2>&1`

Toda chamada a `cargo` passa por `dev/cargo` (AD-005). Os nomes de teste citados nas Checks são contrato: cada task cria o teste com exatamente esse nome (os de `src/update/*` imprimem `test update::<módulo>::tests::<nome> ... ok`; os de `tests/update_cli.rs`, `test <nome> ... ok`). **Nenhum teste toca a sessão gráfica nem o systemd do dono:** `update::run` recebe um `FakeSystem`; o `sentinel install` do pacote nos testes é um script `sh` de mentira dentro do pacote de teste; o `install` real, o `systemctl` e o widget só rodam em contêiner (`dev/accept.sh`, que já usa `systemctl` de mentira e Xvfb). Linha de base: contar os testes antes da T1 e conferir que nenhum some.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: `.github/workflows/ci.yml` (build, clippy `-D warnings`, fmt, test, package, accept) e as matrizes de `instalador-binario` e `widget-redesign-v3`; sem `AGENTS.md` nem `CONTRIBUTING.md`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras puras (`update/release`, `update/package`, `update/fetch`) | unit | Todos os ramos; 1:1 com os ACs; cada erro | `#[cfg(test)] mod tests` em `src/update/*.rs` | `dev/cargo test --workspace --lib` |
| Fluxo (`update::run`) | integration | Servidor TCP local, `Env`/`FakeSystem` por parâmetro, pacote de teste gerado; feliz + cada falha; 1:1 com os ACs | `tests/update_cli.rs` | `dev/cargo test --workspace --all-targets --locked` |
| CLI (`main.rs`, clap) | integration | Saída 2 em uso errado; processo real só para o que não precisa de rede | `tests/update_cli.rs` | idem |
| `System::daemon_active` | unit/integration | O `FakeSystem` de `tests/install.rs` compila e os testes do instalador seguem verdes | `tests/install.rs` | idem |
| Ponta a ponta com `install` real, systemd de mentira e Xvfb | acceptance | Atualizar, reverter, falha do install, daemon/widget parados e rodando | `dev/accept.sh` | `dev/accept.sh` (Docker) |
| `version.rs`, README | unit / doc | A linha nova; o README cita os três modos | `tests/version_cli.rs`, `tests/update_cli.rs` | idem |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com testes unit | `dev/cargo test --workspace --lib` |
| Full | Tasks com testes de integração | `dev/cargo test --workspace --all-targets --locked` |
| Build | Fim de fase e tasks sem teste | `dev/cargo build --workspace --all-targets --locked && dev/cargo clippy --workspace --all-targets --locked -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets --locked` |
| Acceptance | T9 e fim da feature | `dev/package.sh && dev/accept.sh` |

---

## Execution Plan

Um PR por fase quando o dono pedir. Nada começa antes de o dono responder as quatro perguntas da spec e aprovar spec e tasks.

### Phase 1: Peças puras

```
T1 → T2 → T3 → T4
```

### Phase 2: Fluxo

```
T4 → T5 → T6 → T7
```

### Phase 3: Superfície, aceitação e versão

```
T7 → T8 → T9 → T10 → T11
```

---

## Task Breakdown

### T1: Versão e SHA256SUMS em `update::release`

**What**: Módulo puro com `Version` (parse com `v` opcional, `Ord`), `parse_sums` e as URLs; `version::is_newer` passa a usá-lo.
**Where**: `src/update/release.rs` (novo; `src/lib.rs` ganha `pub mod update;`)
**Depends on**: None
**Reuses**: regras de `install-release.sh` (`is_version`, `is_sha256`), `src/version.rs`
**Requirement**: UPD-10, UPD-11, UPD-26

**Done when**:

- [x] `Version::parse` recusa `1.2`, `v1.2.3.4`, `v1.2.x`, `latest`, `v1..2`; aceita `0.3.0` e `v0.3.0`
- [x] `parse_sums` usa as mesmas entradas do `tests/install_release_sh.rs` (primeira linha válida, `*` do binário, versão pedida, hash com 63 ou 65 dígitos recusado)
- [x] Testes `version_accepts_optional_v_prefix` e `parse_sums_matches_the_install_release_sh_rules`
- [x] Gate quick passa; nenhum teste removido

**Tests**: unit
**Gate**: quick
**Commit**: `feat(update): parse versions and SHA256SUMS`
**Status**: ✅ Complete

---

### T2: GET https com erro classificado

**What**: `fetch::get` com `Timeouts` por parâmetro (padrão 10 s conectar, 30 s sem dados), a flag `interrupted` lida a cada bloco, sem redirecionamento automático, até 5 saltos conferidos, erro tipado.
**Where**: `src/update/fetch.rs`
**Depends on**: T1
**Reuses**: `ureq::AgentBuilder` de `src/version.rs`; servidor TCP de `tests/version_cli.rs`
**Requirement**: UPD-23, UPD-24, UPD-27

**Done when**:

- [x] 200, 404, 403/429/503, conexão recusada e servidor mudo viram `Ok`, `NotFound`, `Status`, `Network`, `Network`
- [x] Redirecionamento de https para http é recusado (teste com servidor local que responde 302 `Location: http://...`)
- [x] `Timeouts` reduzidos (`read` de 300 ms) fazem o servidor mudo falhar em menos de 2 s; a flag levantada no meio do corpo dá `Interrupted`
- [x] Testes `fetch_refuses_redirect_to_http`, `update_stalled_server_times_out_as_sem_rede`, `update_other_http_status_is_reported` (a parte de `fetch`)
- [x] Gate quick passa; sem dependências novas nesta task

**Tests**: unit
**Gate**: quick
**Commit**: `feat(update): fetch over https with classified errors`
**Status**: ✅ Complete

---

### T3: SHA-256 e extração restrita

**What**: `sha256_hex` e `extract` do `.tar.gz`, que só aceita `sentinel` e `sentinel-widget` regulares na raiz, com limite de 100 MiB por arquivo.
**Where**: `src/update/package.rs` (e `Cargo.toml`, `Cargo.lock`: `sha2`, `flate2`, `tar`)
**Depends on**: T2
**Reuses**: `installer::binary` (modo `0755`)
**Requirement**: UPD-25, UPD-28

**Done when**:

- [x] `sha256_hex` bate com os vetores conhecidos (`""` e `"abc"`) e com `sha256sum` de um arquivo de teste
- [x] `extract` aceita o pacote bom e recusa `../x`, `/x`, pasta, link simbólico, link duro, terceiro arquivo e arquivo acima do limite, citando a entrada
- [x] Teste `extract_rejects_unexpected_entries`
- [x] `dev/cargo build --locked` passa com o `Cargo.lock` novo; o alvo musl continua estático (`dev/package.sh --selftest` e o build do CI)
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(update): verify SHA-256 and extract only the two binaries`
**Status**: ✅ Complete

---

### T4: `System::daemon_active`

**What**: Dois métodos novos do trait, `daemon_active` e `daemon_enabled`; `RealSystem` roda `systemctl --user is-active` e `is-enabled sentinel.service`; os fakes dos testes ganham os campos.
**Where**: `src/installer/mod.rs` (modify); `tests/install.rs` (o `FakeSystem` ganha `daemon_active`)
**Depends on**: T3
**Reuses**: `RealSystem::systemctl`
**Requirement**: UPD-13, UPD-14

**Done when**:

- [x] `daemon_active` e `daemon_enabled` são `true` só quando o `systemctl` sai com 0
- [x] Todos os testes de `tests/install.rs` e `src/installer` seguem verdes, nenhum removido
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): ask whether the daemon is active`
**Status**: ✅ Complete

---

### T5: Resolução e comparação (`--check` e "já está")

**What**: `update::run` (com `Env.timeouts` e `interrupted`) até a decisão: valida `--version`, plataforma e base, pede o `SHA256SUMS`, compara e imprime `Já está`, `nada a fazer`, `Há versão nova` ou os erros de rede, 404 e status; ainda não baixa o pacote.
**Where**: `src/update/mod.rs`
**Depends on**: T4
**Reuses**: `release`, `fetch`, `Paths`
**Requirement**: UPD-02, UPD-03, UPD-09, UPD-11, UPD-12, UPD-18 a UPD-24, UPD-27, UPD-30

**Done when**:

- [x] Testes de `tests/update_cli.rs` com servidor local: `update_latest_equal_says_ja_esta_and_downloads_no_tarball`, `update_installed_newer_than_latest_does_nothing`, `update_version_equal_says_ja_esta`, `update_invalid_version_exits_1_without_connecting`, `update_missing_version_404_says_does_not_exist`, `check_newer_prints_ha_versao_nova`, `check_equal_prints_mais_recente`, `check_installed_newer_prints_note`, `check_downloads_only_sha256sums_and_writes_nothing` (compara a árvore de `$HOME` e a pasta de estado, sem `update.lock`), `check_leaves_home_tree_identical`, `check_without_network_exits_1`, `update_no_connection_says_sem_rede`, `update_other_http_status_is_reported`, `update_sums_without_the_package_line_is_an_error`, `update_refuses_http_without_insecure_flag`, `update_unsupported_platform_exits_1_without_connecting`
- [x] O servidor de teste conta os pedidos, para provar "zero conexões" e "sem pedido do tarball"
- [x] Gate full passa; contagem de testes só sobe

**Tests**: integration
**Gate**: full
**Commit**: `feat(update): resolve the release and answer --check`
**Status**: ✅ Complete

---

### T6: Baixar, conferir, instalar e reconciliar

**What**: O resto do fluxo: trava `update.lock` (só depois de decidido instalar), pasta temporária `0700`, download, SHA-256, extração, `--version` do pacote, foto do daemon (ativo e habilitado) e do widget, `install` do pacote, reconciliação (`stop` e `disable` do daemon e fechar o widget que não estavam), saída 130 com a flag levantada, mensagem `Atualizado`/`Revertido`, limpeza.
**Where**: `src/update/mod.rs` (modify)
**Depends on**: T5
**Reuses**: `installer::{System, widget, systemd}`, `package`
**Requirement**: UPD-01, UPD-04 a UPD-08, UPD-37, UPD-13 a UPD-17, UPD-25, UPD-29, UPD-31, UPD-32

**Done when**:

- [x] Pacote de teste gerado em `tests/update_cli.rs` com um `sentinel` em `sh` que imprime `sentinel X.Y.Z` em `--version` e registra os argumentos e o ambiente ao rodar `install`
- [x] Testes: `update_latest_newer_installs_and_prints_atualizado`, `update_writes_nothing_before_sha_verified`, `update_installs_by_running_the_package_install`, `update_failed_package_install_reports_and_exits_1`, `update_unwritable_bin_dir_names_the_path`, `update_version_older_prints_revertido`, `update_rollback_below_0_4_0_prints_the_wget_note` (também confere que `v0.4.0` e acima não imprimem o aviso), `update_version_newer_prints_atualizado`, `update_restarts_active_daemon`, `update_stops_daemon_that_was_inactive`, `update_replaces_and_reopens_running_widget`, `update_closes_widget_the_installer_opened_when_none_ran`, `update_keeps_disabled_daemon_disabled`, `update_interrupt_removes_temp_dir_and_reconciles` (o `install` de mentira cria um marcador e dorme; uma thread do teste levanta a flag ao ver o marcador; esperado: o `install` termina, a reconciliação roda, a pasta some, saída 130), `update_sha_mismatch_refuses_and_never_runs_the_package`, `update_package_version_mismatch_refuses`, `update_concurrent_run_is_refused`, `update_removes_its_temp_dir_on_success_and_on_error`
- [x] `update_writes_nothing_before_sha_verified` compara a árvore de `$HOME` (nomes, tamanhos e conteúdo) antes e depois de um SHA errado
- [x] A pasta temporária `0700` é apagada também quando a task falha ou é interrompida (coberto por `update_removes_its_temp_dir_on_success_and_on_error`)
- [x] `fetch::get` recebe `max_bytes`: tarball e `SHA256SUMS` usam tetos próprios e `TooLarge` vira erro com a URL; `daemon_enabled` deve ser conferido para unit `static`/alias
- [x] Gate full passa; contagem de testes só sobe

**Tests**: integration
**Gate**: full
**Commit**: `feat(update): download, verify and install the release`
**Status**: ✅ Complete

---

### T7: Subcomando `update` no `main`

**What**: `Command::Update { check, version }` com `conflicts_with`, `Env::from_process`, o handler de SIGINT/SIGTERM/SIGHUP (`signals::install`, `libc::sigaction`) e a saída de `update::run`.
**Where**: `src/main.rs` (modify); `src/update/signals.rs` (novo)
**Depends on**: T6
**Reuses**: `Command::Version` como molde
**Requirement**: UPD-22, UPD-23, UPD-27

**Done when**:

- [x] Processo real: `sentinel update --check --version v0.3.0` sai com 2 e o clap explica (teste `check_with_version_is_usage_error_exit_2`)
- [x] `sentinel --help` lista `update`
- [x] Teste de processo `update_sigint_during_download_removes_temp_and_exits_130`: servidor local lento, `SIGINT` ao processo (`SENTINEL_RELEASE_BASE` + `SENTINEL_INSECURE_TEST=1`), saída 130 e nenhuma pasta `update-*` sobra; nenhuma chamada ao `systemctl` real, porque o sinal chega antes da foto do daemon
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(cli): add the update subcommand`
**Status**: ✅ Complete

---

### T8: `version` e README

**What**: `Para atualizar: sentinel update` no lugar do `wget`; README descreve os três modos e a base de teste.
**Where**: `src/version.rs` (modify), `README.md` (modify)
**Depends on**: T7
**Reuses**: `UPDATE_COMMAND`
**Requirement**: UPD-33, UPD-34

**Done when**:

- [x] `tests/version_cli.rs` espera a linha nova; `readme_documents_update` confere `sentinel update`, `--version`, `--check` e o `wget` na primeira instalação
- [x] O README troca "To update, run the install command again" por `sentinel update` e mantém "Sentinel never updates itself" (só roda quando o usuário digita)
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `docs(update): point version and the readme at sentinel update`
**Status**: ✅ Complete

---

### T9: Aceitação em contêiner

**What**: Casos novos em `dev/accept.sh`: instalar a versão A, atualizar para B com `sentinel update`, reverter com `--version`, `--check`, versão inexistente, SHA errado, daemon e widget parados e rodando (Xvfb), falha do install com binários intactos.
**Where**: `dev/accept.sh` (modify)
**Depends on**: T8
**Reuses**: a release local, o `systemctl` de mentira e o Xvfb do próprio script
**Requirement**: UPD-06, UPD-13 a UPD-17

**Done when**:

- [x] Cada caso imprime `ok <caso>`; o `systemctl.log` prova `restart` (ativo) e `stop` (inativo)
- [x] O `settings.json` do usuário mantém hooks de terceiros depois do update, e o backup existe
- [x] `dev/package.sh && dev/accept.sh` passa; nada roda na sessão gráfica do dono (só no contêiner)

**Tests**: none (a própria aceitação é o teste)
**Gate**: acceptance
**Commit**: `test(accept): sentinel update on clean containers`
**Status**: ✅ Complete

---

### T10: Auditoria de rede

**What**: Teste que garante que só `version.rs` e `src/update/` falam com as releases: nenhum outro arquivo usa `ureq`, salvo os quatro clientes do daemon local (`src/hook.rs`, `src/status.rs`, `widget/src/api.rs`, `widget/src/sse.rs`), que só podem usar URLs `http://127.0.0.1`.
**Where**: `tests/update_cli.rs` (modify)
**Depends on**: T9
**Reuses**: varredura de arquivos como a de `tests/widget_audit.rs`
**Requirement**: UPD-35

**Done when**:

- [x] `only_version_and_update_touch_the_network` varre `src/` e `widget/src/` e falha se outro arquivo usa `ureq`; os quatro clientes do daemon local são a lista fechada de exceções e falham se citam https, as releases, ou qualquer `http://` que não seja `http://127.0.0.1`
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `test(update): only version and update touch the network`
**Status**: ✅ Complete

---

### T11: Versão 0.4.0

**What**: Sobe o minor (AD-046) nos dois `Cargo.toml` e no `Cargo.lock`; último commit da entrega.
**Where**: `Cargo.toml`, `widget/Cargo.toml` e `Cargo.lock`
**Depends on**: T10
**Reuses**: `dev/check-version.sh`
**Requirement**: UPD-35

**Done when**:

- [x] `0.4.0` nos dois manifestos e no lock; `dev/check-version.sh v0.4.0` sai 0
- [x] Gate build passa
- [x] A tag e o release são do dono (AD-035); a task não publica

**Tests**: none
**Gate**: build
**Commit**: `chore: bump the version to 0.4.0`
**Status**: ✅ Complete

---

## Checks

**C1** - `sentinel update` com release mais nova instala e imprime `Atualizado de vA para vB.`, saída 0 (UPD-01, P1 AC 1)
Proof: run unit | test update_latest_newer_installs_and_prints_atualizado ... ok

**C2** - release igual: `Já está na versão vX.Y.Z.`, saída 0, nenhum pedido do `.tar.gz` (UPD-02, P1 AC 2)
Proof: run unit | test update_latest_equal_says_ja_esta_and_downloads_no_tarball ... ok

**C3** - instalada mais nova que a última: mensagem de nada a fazer, saída 0, nada alterado (UPD-03, P1 AC 3)
Proof: run unit | test update_installed_newer_than_latest_does_nothing ... ok

**C4** - antes do SHA-256 conferir, `~/.local/bin`, `~/.config`, `~/.claude` e `~/.local/state` ficam idênticos (UPD-04, P1 AC 4)
Proof: run unit | test update_writes_nothing_before_sha_verified ... ok

**C5** - o `update` roda `sentinel install` do pacote, com stdin fechado, e os dois binários vêm de lá (UPD-05, P1 AC 5)
Proof: run unit | test update_installs_by_running_the_package_install ... ok

**C6** - install do pacote com erro: mensagem `a instalação de vB falhou; a vA continua instalada`, saída 1 (UPD-06, P1 AC 6)
Proof: run unit | test update_failed_package_install_reports_and_exits_1 ... ok

**C7** - depois da falha do install, os binários de `~/.local/bin` são os de antes, byte a byte (contêiner, `dev/accept.sh`) (UPD-06, P1 AC 6)
Proof: `dev/accept.sh`

**C8** - `~/.local/bin` sem escrita: `não foi possível gravar <caminho>`, saída 1, nada trocado (UPD-07, P1 AC 7)
Proof: run unit | test update_unwritable_bin_dir_names_the_path ... ok

**C9** - `--version` mais antiga instala essa e imprime `Revertido de vA para vX.Y.Z.` (UPD-08, --version AC 1)
Proof: run unit | test update_version_older_prints_revertido ... ok

**C10** - `--version` mais nova instala essa e imprime `Atualizado de vA para vX.Y.Z.` (UPD-08, --version AC 1)
Proof: run unit | test update_version_newer_prints_atualizado ... ok

**C11** - `--version` igual à instalada: `Já está na versão vX.Y.Z.`, nada alterado (UPD-09, --version AC 2)
Proof: run unit | test update_version_equal_says_ja_esta ... ok

**C12** - `0.3.0` e `v0.3.0` dão a mesma versão e a mesma URL (UPD-10, --version AC 3)
Proof: run unit | test version_accepts_optional_v_prefix ... ok

**C13** - `--version 1.2` ou `latest`: `versão inválida: use vX.Y.Z`, saída 1, zero conexões (UPD-11, --version AC 4)
Proof: run unit | test update_invalid_version_exits_1_without_connecting ... ok

**C14** - 404 no `SHA256SUMS`: `a versão vX.Y.Z não existe nas releases`, saída 1 (UPD-12, --version AC 5)
Proof: run unit | test update_missing_version_404_says_does_not_exist ... ok

**C15** - daemon ativo no início: ao fim a unit foi reiniciada (a chamada `restart` do install do pacote vem depois do `is-active`) (UPD-13, Reinício AC 1)
Proof: run unit | test update_restarts_active_daemon ... ok

**C16** - daemon inativo no início: a última chamada ao `systemctl` é `stop sentinel.service` (UPD-14, Reinício AC 2)
Proof: run unit | test update_stops_daemon_that_was_inactive ... ok

**C17** - widget rodando: o widget antigo é encerrado e o instalador abre o novo, sem `stop` extra (UPD-15, Reinício AC 3)
Proof: run unit | test update_replaces_and_reopens_running_widget ... ok

**C18** - nenhum widget rodava: o widget que o install abriu é fechado, não sobra nenhum (UPD-16, Reinício AC 4)
Proof: run unit | test update_closes_widget_the_installer_opened_when_none_ran ... ok

**C19** - o install do pacote roda também sem processos rodando (unit, atalho e hooks refeitos); contêiner em `dev/accept.sh` (UPD-17, Reinício AC 5)
Proof: `dev/accept.sh`

**C20** - `--check` com release mais nova imprime `Há versão nova: vB (instalada: vA). Rode: sentinel update`, saída 0 (UPD-18, --check AC 1)
Proof: run unit | test check_newer_prints_ha_versao_nova ... ok

**C21** - `--check` igual: `Já está na versão vX.Y.Z, a mais recente.`, saída 0 (UPD-19, --check AC 2)
Proof: run unit | test check_equal_prints_mais_recente ... ok

**C22** - `--check` com instalada mais nova: `A versão instalada (vA) é mais nova que a última publicada (vB).`, saída 0 (UPD-20, --check AC 3)
Proof: run unit | test check_installed_newer_prints_note ... ok

**C23** - `--check` pede só o `SHA256SUMS` e não escreve no disco (nem a trava) (UPD-21, --check AC 4)
Proof: run unit | test check_downloads_only_sha256sums_and_writes_nothing ... ok

**C24** - `--check --version v0.3.0`: erro de uso do clap, saída 2 (UPD-22, --check AC 5)
Proof: run unit | test check_with_version_is_usage_error_exit_2 ... ok

**C25** - `--check` sem rede: `sem rede: ...`, saída 1 (UPD-23, --check AC 6)
Proof: run unit | test check_without_network_exits_1 ... ok

**C26** - porta fechada: `sem rede: não foi possível baixar <url>`, saída 1, nada alterado (UPD-23, Falhas AC 1)
Proof: run unit | test update_no_connection_says_sem_rede ... ok

**C27** - servidor que não responde passa do prazo e vira `sem rede` (`Env.timeouts.read` de 300 ms no teste, que termina em menos de 2 s) (UPD-23, Falhas AC 1)
Proof: run unit | test update_stalled_server_times_out_as_sem_rede ... ok

**C28** - 403, 429 e 503: `o servidor respondeu <status> para <url>`, saída 1 (UPD-24, Falhas AC 2)
Proof: run unit | test update_other_http_status_is_reported ... ok

**C29** - um byte trocado: `SHA-256 não confere`, saída 1, nada extraído nem executado (UPD-25, Falhas AC 3)
Proof: run unit | test update_sha_mismatch_refuses_and_never_runs_the_package ... ok

**C30** - `SHA256SUMS` sem a linha x86_64 ou com hash de 63 dígitos: `não tem a linha do pacote x86_64`, saída 1 (UPD-26, Falhas AC 4)
Proof: run unit | test update_sums_without_the_package_line_is_an_error ... ok

**C31** - `parse_sums` aceita e recusa as mesmas linhas que o `install-release.sh` (primeira válida, `*` do modo binário, versão pedida) (UPD-26, Falhas AC 4)
Proof: run unit | test parse_sums_matches_the_install_release_sh_rules ... ok

**C32** - base `http://` sem `SENTINEL_INSECURE_TEST=1`: `só https`, saída 1, zero conexões (UPD-27, Falhas AC 5)
Proof: run unit | test update_refuses_http_without_insecure_flag ... ok

**C33** - redirecionamento de https para http é recusado (UPD-27, Falhas AC 5)
Proof: run unit | test fetch_refuses_redirect_to_http ... ok

**C34** - pacote com `../x`, `/x`, pasta, link simbólico ou terceiro arquivo: recusado com o nome da entrada (UPD-28, Falhas AC 6)
Proof: run unit | test extract_rejects_unexpected_entries ... ok

**C35** - pacote cujo `sentinel --version` não é o pedido: `o pacote não é da versão vX.Y.Z`, saída 1, sem install (UPD-29, Falhas AC 7)
Proof: run unit | test update_package_version_mismatch_refuses ... ok

**C36** - sistema ou arquitetura diferente de Linux x86_64: mensagem e zero conexões (UPD-30, Falhas AC 8)
Proof: run unit | test update_unsupported_platform_exits_1_without_connecting ... ok

**C37** - com `update.lock` travada por outro processo: `já há outra atualização em andamento`, saída 1 (UPD-31, Falhas AC 9)
Proof: run unit | test update_concurrent_run_is_refused ... ok

**C38** - pasta temporária `0700` removida no sucesso e no erro (UPD-32, Falhas AC 10)
Proof: run unit | test update_removes_its_temp_dir_on_success_and_on_error ... ok

**C39** - `sentinel version` com release mais nova imprime `Para atualizar: sentinel update` (UPD-33, version AC 1)
Proof: run unit | test version_hints_sentinel_update ... ok

**C40** - README descreve `update`, `--version`, `--check` e mantém o `wget` só para a primeira instalação (UPD-34, version AC 2)
Proof: run unit | test readme_documents_update ... ok

**C41** - só `src/version.rs` e `src/update/` falam com as releases: nenhuma outra fonte do crate ou do widget usa `ureq`, exceto os clientes do daemon local (`hook`, `status`, `widget/src/api.rs`, `widget/src/sse.rs`), que só têm URLs `http://127.0.0.1` (UPD-35, invariante)
Proof: run unit | test only_version_and_update_touch_the_network ... ok

**C42** - `--check` e "Já está na versão" deixam `$HOME` e a pasta de estado idênticos, sem `update.lock` (UPD-21, UPD-31)
Proof: run unit | test check_leaves_home_tree_identical ... ok

**C43** - com a flag de interrupção levantada durante o `install` do pacote, o `update` espera o `install`, reconcilia, remove a pasta temporária e sai com 130 (UPD-32, Falhas AC 10)
Proof: run unit | test update_interrupt_removes_temp_dir_and_reconciles ... ok

**C44** - SIGINT ao processo durante o download: saída 130 e nenhuma pasta `update-*` sobra (UPD-32, Falhas AC 10)
Proof: run unit | test update_sigint_during_download_removes_temp_and_exits_130 ... ok

**C45** - unit existente e desabilitada: ao fim continua desabilitada, com `disable` sem `--now` (UPD-36, Reinício AC 6)
Proof: run unit | test update_keeps_disabled_daemon_disabled ... ok

**C46** - `--version` anterior a `v0.4.0` imprime, depois de `Revertido`, o aviso de que a versão não tem `sentinel update` com o comando `wget`; `v0.4.0` e acima não imprimem (UPD-37, --version AC 6)
Proof: run unit | test update_rollback_below_0_4_0_prints_the_wget_note ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3

Phase 1:  T1 → T2 → T3 → T4
Phase 2:  T4 → T5 → T6 → T7
Phase 3:  T7 → T8 → T9 → T10 → T11
```

Execução sequencial, uma task por vez, um commit por task. Onze tasks: o Execute oferece sub-agentes em lotes de ~7 tasks (fases inteiras) antes de começar.
