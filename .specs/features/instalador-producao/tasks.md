# Instalador de produção Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: none - inline abaixo
**Status**: Approved
**Approved**: 2026-12-07 - user: "Tasks aprovadas pelo Tech Lead em 2026-12-07, com os ajustes da T1"
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`
**Run package**: `dev/package.sh 2>&1`
**Run accept**: `dev/accept.sh 2>&1`
**Run audit**: `dev/audit-publicacao.sh --selftest 2>&1`

Linha de base em b449053: 347 testes passam, 2 `#[ignore]`; clippy e fmt limpos. Os nomes de teste e as linhas `ok …` citados nas Checks são contrato.

### Design inline

- **Artefato**: `dist/sentinel-vX.Y.Z-x86_64-linux.tar.gz` (os dois binários na raiz) e `dist/SHA256SUMS`. `dev/package.sh` é o único lugar que monta o pacote; CI e teste local o usam. Roda no host e chama o Docker.
- **`sentinel` musl, `sentinel-widget` glibc**: dois builds na mesma imagem de `dev/Dockerfile`.
- **Instalador** (`src/installer/widget.rs`): `System` ganha o teste de carga (`ldd -r` sobre o binário já conferido), iniciar e encerrar o widget; os testes usam o `System` falso. Encerrar compara `/proc/<pid>/exe` do mesmo uid com `~/.local/bin/sentinel-widget`, com ou sem ` (deleted)`.
- **Cópia dos dois binários**: se a cópia do widget falha, o `sentinel` anterior volta (o mesmo `.sentinel.prev` de hoje) e nada mais muda.
- **Script**: tudo dentro de `main`, chamada na última linha; baixa `SHA256SUMS`, imprime URL, arquivos, hashes e destino, baixa o tarball em `mktemp -d`, confere, extrai, roda `sentinel install`; `trap` apaga o temporário.
- **`sentinel version`** (`src/version.rs`): a base da API é parâmetro da função, para os testes; o binário não tem variável que a troque, para o token não poder ir a outro host.

---

## Test Coverage Matrix

> Gerada das matrizes anteriores (`instalador-binario`, `notificador-mvp`) e da amostra de `tests/`. Guidelines found: none (sem `AGENTS.md`, `CONTRIBUTING.md` ou CI).

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Instalador Rust (`src/installer`) | integration | `HOME` temporário e `System` falso; 1:1 com os ACs; feliz e falha | `tests/install.rs` | `dev/cargo test --workspace --all-targets` |
| Comando `version` | integration | Servidor HTTP local; sucesso, falha, timeout, token | `tests/version_cli.rs` | `dev/cargo test --workspace --all-targets` |
| Scripts `sh` do produto | integration | `/bin/dash` real com `curl`, `wget`, `uname` substitutos; sucesso e cada falha | `tests/*_sh.rs` | `dev/cargo test --workspace --all-targets` |
| Scripts de release que usam Docker | e2e | O próprio script imprime `ok <caso>` por critério | `dev/package.sh`, `dev/accept.sh`, `dev/audit-publicacao.sh` | o script |
| Workflows | integration | Gatilhos, ordem dos jobs e permissões lidos do arquivo; a execução real é um walk | `tests/workflows.rs` | `dev/cargo test --workspace --all-targets` |
| Config, licença, docs | none | - | - | build gate |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks com testes Rust | `dev/cargo test --workspace --all-targets` |
| Full | Tasks com script que usa Docker | o script da task + `dev/cargo test --workspace --all-targets` |
| Build | Fim de fase e tasks sem teste | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Um PR por fase, base `main`. Setas = `Depends on` dentro da fase.

### Phase 1: Repositório pronto para abrir (PR 1)

```
T1
T2
```

### Phase 2: Build de release (PR 2)

```
T3
T4 → T5
T6
T5 → T7
T6 → T7
```

### Phase 3: Install e uninstall do widget (PR 3)

```
T8 → T9
T8 → T10
T9 → T11
```

### Phase 4: Um comando e release (PR 4)

```
T12 → T13
T13 → T14
T14 → T15
```

### Phase 5: Versão e documentação (PR 5)

```
T16 → T17
T17 → T18
```

---

## Task Breakdown

### T1: Varredura antes de abrir o repositório ✅

**What**: Script que roda o gitleaks em container sobre todas as branches e sobre os textos de PRs, issues e comentários (via `gh api`), procura caminhos `/home/`, e-mails e nomes de máquina em `.specs/`, `docs/` e nesses textos, e lista os documentos com estratégia de produto; grava o relatório num caminho fora do git. Depois de criado, rodar e mandar o relatório ao coordenador. Nada é reescrito.
**Where**: `dev/audit-publicacao.sh`
**Depends on**: None
**Requirement**: PROD-41, PROD-42, PROD-44, PROD-45

**Done when**:
- [x] `--selftest` passa: segredo falso numa branch aparece sem o valor; dados pessoais aparecem com arquivo e linha
- [x] Relatório real enviado ao coordenador

**Tests**: e2e
**Gate**: full
**Commit**: `chore(dev): scan history before going public`

### T2: Licença Apache-2.0 ✅

**What**: `LICENSE` com o texto oficial, `license = "Apache-2.0"` em `Cargo.toml` e `widget/Cargo.toml`, linha no README e AD-033 (repositório público e Apache-2.0).
**Where**: `LICENSE`
**Depends on**: None
**Requirement**: PROD-43

**Done when**:
- [x] `tests/license.rs::license_is_apache_2_in_file_manifests_and_readme` passa
- [x] Nenhum cabeçalho de licença nos arquivos de código

**Tests**: integration
**Gate**: quick
**Commit**: `docs: license under Apache-2.0`

### T3: Os dois binários no build padrão ✅

**What**: `default-members = [".", "widget"]`, para `dev/cargo build --release` (usado por `./install.sh`) gerar os dois.
**Where**: `Cargo.toml`
**Depends on**: None
**Requirement**: PROD-36, PROD-27

**Done when**:
- [x] Depois de apagar `target/release/sentinel-widget`, `dev/cargo build --release` o recria
- [x] `tests/install_sh.rs` passa sem alteração

**Tests**: none
**Gate**: build
**Commit**: `build: build the widget by default`

### T4: Alvo musl na imagem ✅

**What**: `musl-tools` e o alvo `x86_64-unknown-linux-musl` na imagem; tag nova em `dev/cargo`. `dev/perf/` não muda e continua construindo a própria tag.
**Where**: `dev/Dockerfile`
**Depends on**: None
**Requirement**: PROD-03

**Done when**:
- [x] `dev/cargo build --release -p sentinel --target x86_64-unknown-linux-musl` termina com 0

**Tests**: none
**Gate**: build
**Commit**: `build(dev): add the musl target to the image`

### T5: Montar o pacote do release ✅

**What**: Compila os dois binários com `--locked`, monta tarball e `SHA256SUMS` em `dist/` e confere ligação e piso de glibc.
**Where**: `dev/package.sh`
**Depends on**: T4
**Requirement**: PROD-01, PROD-02, PROD-03, PROD-04

**Done when**:
- [x] Imprime as linhas `ok` de C1 a C4 e termina com 0

**Tests**: e2e
**Gate**: full
**Commit**: `build(release): package the binaries with checksums`

### T6: Conferir a versão da tag ✅

**What**: Sai diferente de 0 quando a tag não é igual à `version` dos dois `Cargo.toml`.
**Where**: `dev/check-version.sh`
**Depends on**: None
**Requirement**: PROD-05

**Done when**:
- [x] `tests/check_version_sh.rs` cobre igual, diferente em cada manifesto e tag mal formada

**Tests**: integration
**Gate**: quick
**Commit**: `build(release): reject a tag that differs from the manifests`

### T7: CI de pull request ✅

**What**: Workflow em PR contra `main`: imagem de `dev/Dockerfile`, build, lint, testes e `dev/package.sh`; sobe `dist/` como artefato do job. `permissions: contents: read`, actions fixadas por SHA.
**Where**: `.github/workflows/ci.yml`
**Depends on**: T5, T6
**Requirement**: PROD-07

**Done when**:
- [x] `tests/workflows.rs::ci_runs_on_pull_requests_and_cannot_publish` passa
- [x] O PR 2 mostra o workflow verde

**Tests**: integration
**Gate**: quick
**Commit**: `ci: build, test and package on pull requests`

### T8: `sentinel install` copia o widget ✅

**What**: Copia o `sentinel-widget` ao lado do binário executado; sem ele, mantém o instalado ou avisa; falha de cópia não altera nada.
**Where**: `src/installer/mod.rs`
**Depends on**: None
**Reuses**: `installer::binary::place`, `.sentinel.prev`
**Requirement**: PROD-35, PROD-28, PROD-37, PROD-11

**Done when**:
- [x] Testes de C28, C27, C29 e C46 passam e os testes existentes de `tests/install.rs` não mudam, com uma exceção decidida pelo coordenador (2026-12-08): a asserção de `install_creates_and_uninstall_removes_autostart` exige exatamente um aviso de "widget não atualizado" quando não há widget ao lado e já existe um instalado

**Tests**: integration
**Gate**: quick
**Commit**: `feat(installer): install the widget next to sentinel`

### T9: Widget que não carrega no host ✅

**What**: Antes de copiar, testa a carga do widget; se falha, não instala (e remove o antigo com o autostart), avisa o que falta e as versões mínimas, sai 0.
**Where**: `src/installer/widget.rs`
**Depends on**: T8
**Requirement**: PROD-21, PROD-22, PROD-23

**Done when**:
- [x] Testes de C21 a C23 passam, mais o parser de `ldd -r` com biblioteca ausente e símbolo ausente

**Tests**: integration
**Gate**: quick
**Commit**: `feat(installer): skip a widget the host cannot load`

### T10: Uninstall remove o widget ✅

**What**: Apaga `~/.local/bin/sentinel-widget`, nunca um binário fora dessa pasta.
**Where**: `src/installer/mod.rs`
**Depends on**: T8
**Requirement**: PROD-24, PROD-25, PROD-26

**Done when**:
- [x] Testes de C24 a C26 passam

**Tests**: integration
**Gate**: quick
**Commit**: `feat(installer): uninstall removes the widget`

### T11: Abrir, reiniciar e fechar o widget ✅

**What**: Install inicia (ou reinicia) o widget quando há sessão gráfica, senão avisa; uninstall o encerra.
**Where**: `src/installer/widget.rs`
**Depends on**: T9
**Requirement**: PROD-29, PROD-30, PROD-31, PROD-40

**Done when**:
- [x] Testes de C32 a C35 passam, com `/proc` falso para a escolha do processo

**Tests**: integration
**Gate**: build
**Commit**: `feat(installer): start and stop the widget`

### T12: Script de instalação ✅

**What**: `install-release.sh` POSIX: detecta, anuncia, baixa, confere SHA-256 e chama `sentinel install`.
**Where**: `install-release.sh`
**Depends on**: None
**Requirement**: PROD-08, PROD-09, PROD-10, PROD-12, PROD-13, PROD-14, PROD-15, PROD-16, PROD-17, PROD-18, PROD-19

**Done when**:
- [x] `tests/install_release_sh.rs` com os testes de C8 a C19, C44 e C45

**Tests**: integration
**Gate**: quick
**Commit**: `feat(installer): one-command install from a release`

### T13: Teste de aceitação em máquina limpa ✅

**What**: Serve `dist/` localmente e roda o script em ubuntu:24.04 e debian:12 (com e sem GTK) e ubuntu:22.04 (GTK 4.6, onde o widget carrega): instala, sobe o daemon à mão, `sentinel status`, atualiza, desinstala, compara `$HOME`.
**Where**: `dev/accept.sh`
**Depends on**: T12
**Requirement**: PROD-04, PROD-11, PROD-19, PROD-20, PROD-21, PROD-22, PROD-26

**Done when**:
- [x] Imprime as linhas `ok` de C11, C20, C36 e C37, com o tempo do comando abaixo de 60 s

**Tests**: e2e
**Gate**: full
**Commit**: `test(release): accept the install on clean containers`

### T14: Aceitação no CI ✅

**What**: O workflow de PR roda `dev/accept.sh` sobre o pacote que acabou de montar.
**Where**: `.github/workflows/ci.yml`
**Depends on**: T13
**Requirement**: PROD-07

**Done when**:
- [x] `tests/workflows.rs::ci_runs_the_acceptance_test` passa e o PR 4 mostra o job verde

**Tests**: integration
**Gate**: quick
**Commit**: `ci: run the clean-machine acceptance`

### T15: Workflow de release ✅

**What**: Em tag `vX.Y.Z`: confere a versão, monta, roda a aceitação e só então publica o release com os dois arquivos. Não é executado sem OK do dono.
**Where**: `.github/workflows/release.yml`
**Depends on**: T14
**Requirement**: PROD-01, PROD-02, PROD-05, PROD-06

**Done when**:
- [x] `tests/workflows.rs::release_publishes_only_after_version_and_acceptance` passa

**Tests**: integration
**Gate**: build
**Commit**: `ci: publish a release from a version tag`

### T16: `sentinel version` ✅

**What**: Subcomando que mostra a versão instalada e a última publicada, com timeout de 5 s e token opcional.
**Where**: `src/version.rs`
**Depends on**: None
**Requirement**: PROD-32, PROD-33, PROD-34, PROD-38, PROD-39

**Done when**:
- [x] `tests/version_cli.rs` com os testes de C38 a C42

**Tests**: integration
**Gate**: quick
**Commit**: `feat(cli): show the installed and the latest version`

### T17: README ✅

**What**: Instalação por um comando (`wget` e `curl`), como ler o script e conferir o checksum antes, versão fixada, requisitos do widget, `sentinel version`; o caminho de desenvolvimento continua.
**Where**: `README.md`
**Depends on**: T16
**Requirement**: PROD-12, PROD-22

**Done when**:
- [x] Os comandos do README são os que `dev/accept.sh` executa

**Tests**: none
**Gate**: build
**Commit**: `docs: document the release install`

### T18: Decisões e doc do widget ✅

**What**: AD-034 (`sentinel` musl, widget dinâmico) e AD-035 (formato do release) no `STATE.md`; `docs/widget.md` passa a dizer que o install copia e abre o widget.
**Where**: `.specs/STATE.md`
**Depends on**: T17
**Requirement**: PROD-35

**Done when**:
- [x] `docs/PRD Instalador de producao.md` commitado sem mudança (dono, 2026-12-07)
- [x] As duas ADs registradas e a seção "Como instalar e iniciar" atualizada

**Tests**: none
**Gate**: build
**Commit**: `docs: record the release decisions`

---

## Checks

**C1** - O pacote é compilado com `--locked` na imagem de `dev/Dockerfile` (PROD-01, AC 1)
Proof: run package | ok build locked na imagem de dev/Dockerfile

**C2** - `dist/` tem o tarball `sentinel-vX.Y.Z-x86_64-linux.tar.gz` com os dois binários e `SHA256SUMS` que confere (PROD-02, AC 2)
Proof: run package | ok tarball e SHA256SUMS

**C3** - O `sentinel` empacotado é estático (PROD-03, AC 3)
Proof: run package | ok sentinel estatico

**C4** - O `sentinel-widget` exige no máximo glibc 2.34 e carrega em debian:12, que tem GTK 4.8 e libadwaita 1.2 (PROD-04, AC 4)
Proof: run accept | ok debian:12 widget carrega

**C5** - Tag diferente da `version` de qualquer um dos manifestos faz a conferência sair diferente de 0 (PROD-05, AC 5)
Proof: run unit | test check_version_rejects_a_tag_that_differs_from_either_manifest ... ok

**C6** - O job que publica depende do job que roda a aceitação (PROD-06, AC 6)
Proof: run unit | test release_publishes_only_after_version_and_acceptance ... ok

**C7** - O workflow de PR compila, testa, roda lint e aceitação, só com `contents: read` e sem criar release (PROD-07, AC 7)
Proof: run unit | test ci_runs_on_pull_requests_and_cannot_publish ... ok

**C8** - Versão, URL do release, arquivos, SHA-256 e destino aparecem antes do download do tarball (PROD-08, AC 1)
Proof: run unit | test announces_url_files_and_hashes_before_the_tarball ... ok

**C9** - O hash é conferido antes de extrair ou executar (PROD-09, AC 2)
Proof: run unit | test verifies_the_checksum_before_extracting ... ok

**C10** - Hash diferente ou linha ausente: sai diferente de 0, nomeia a conferência e `$HOME` não muda (PROD-10, AC 3)
Proof: run unit | test bad_or_missing_checksum_leaves_home_untouched ... ok

**C11** - Num container limpo o comando deixa os dois binários, hooks, unit e autostart, e `sentinel status` responde com o daemon no ar (PROD-11, AC 4)
Proof: run accept | ok ubuntu:24.04 instala completo

**C12** - `SENTINEL_VERSION` instala a versão pedida (PROD-12, AC 5)
Proof: run unit | test sentinel_version_pins_the_download ... ok

**C13** - Versão inexistente ou download que falha: sai diferente de 0, nomeia a URL, `$HOME` não muda (PROD-13, AC 6)
Proof: run unit | test failed_download_names_the_url_and_changes_nothing ... ok

**C14** - Arquitetura diferente de x86_64 ou sistema diferente de Linux para antes de baixar (PROD-14, AC 7)
Proof: run unit | test unsupported_machine_stops_before_downloading ... ok

**C15** - Sem `curl` e `wget`, ou sem `tar` ou `sha256sum`, sai nomeando o programa; só com `wget` instala (PROD-15, AC 8)
Proof: run unit | test names_the_missing_program_and_accepts_wget ... ok

**C16** - Truncado em qualquer linha, o script não executa passo nenhum (PROD-16, AC 9)
Proof: run unit | test truncated_script_does_nothing ... ok

**C17** - Nenhum temporário sobra, no sucesso e no erro (PROD-17, AC 10)
Proof: run unit | test temporary_files_are_removed_on_success_and_failure ... ok

**C18** - O código de saída de `sentinel install` é o do script (PROD-18, AC 11)
Proof: run unit | test propagates_the_install_exit_code ... ok

**C19** - Roda em `dash` sem chamar `docker`, `cargo`, `rustc`, `git` ou `sudo` (PROD-19, AC 12)
Proof: run unit | test runs_under_dash_without_dev_tools_or_sudo ... ok

**C20** - Atualizar mantém regras do settings, `config.json`, token e `widget.json` e reinicia o daemon pelo systemctl (PROD-20, AC 13)
Proof: run accept | ok ubuntu:24.04 atualizacao preserva configuracao

**C21** - Widget que não carrega: daemon, hooks e CLI instalados, sem widget nem autostart, saída 0 (PROD-21, AC 1)
Proof: run unit | test unloadable_widget_is_skipped_and_install_succeeds ... ok

**C22** - O aviso lista o que falta e cita "GTK 4.8" e "libadwaita 1.2" (PROD-22, AC 2)
Proof: run unit | test unloadable_widget_warning_names_libraries_and_versions ... ok

**C23** - Widget antigo e autostart são removidos quando o novo não carrega (PROD-23, AC 3)
Proof: run unit | test unloadable_widget_removes_the_old_one ... ok

**C24** - Uninstall apaga os dois binários, unit, autostart e ícones e restaura o settings (PROD-24, AC 1)
Proof: run unit | test uninstall_removes_both_binaries_and_restores_settings ... ok

**C25** - Binários fora de `~/.local/bin` continuam no disco (PROD-25, AC 2)
Proof: run unit | test uninstall_keeps_binaries_outside_local_bin ... ok

**C26** - Depois de instalar e desinstalar, só sobram config, estado e backups (PROD-26, AC 3)
Proof: run unit | test uninstall_leaves_only_config_state_and_backups ... ok

**C27** - `./install.sh` mantém INST-13 a INST-15 com os testes inalterados (PROD-27, AC 1)
Proof: run unit | test install_sh_builds_then_installs ... ok

**C28** - Sem widget ao lado e com um instalado, ele e o autostart ficam, com aviso de que não foi atualizado (PROD-28, AC 2)
Proof: run unit | test install_keeps_the_installed_widget_and_says_so ... ok

**C29** - Widget ao lado é copiado com modo 0755 e ganha autostart (PROD-35, AC 3)
Proof: run unit | test install_copies_the_sibling_widget ... ok

**C30** - O build usado por `./install.sh` gera os dois binários (PROD-36, AC 4)
Proof: `rm -f target/release/sentinel-widget && dev/cargo build --release && test -x target/release/sentinel-widget && test -x target/release/sentinel`

**C31** - Sem widget em lugar nenhum: saída 0, aviso "widget não encontrado, autostart não criado" (PROD-37, AC 5)
Proof: run unit | test install_without_any_widget_warns_and_succeeds ... ok

**C32** - Com sessão gráfica o widget instalado é iniciado (PROD-29, AC 1)
Proof: run unit | test install_starts_the_widget_in_a_graphical_session ... ok

**C33** - Com um widget novo, todo `sentinel-widget` do usuário é encerrado e o novo iniciado (PROD-30, AC 2)
Proof: run unit | test update_restarts_the_running_widget ... ok

**C34** - Uninstall encerra só o processo de `~/.local/bin/sentinel-widget` do mesmo uid (PROD-31, AC 3)
Proof: run unit | test uninstall_stops_only_the_installed_widget ... ok

**C35** - Sem `DISPLAY` nem `WAYLAND_DISPLAY` nada é iniciado e o aviso cita o próximo login (PROD-40, AC 4)
Proof: run unit | test without_a_display_the_widget_waits_for_next_login ... ok

**C36** - debian:12 sem GTK: instala sem widget, avisa, sai 0 (PROD-21, AC 1)
Proof: run accept | ok sem GTK suficiente instala sem widget

**C37** - Num container, o `$HOME` depois de desinstalar só difere em config, estado e backups (PROD-26, AC 3)
Proof: run accept | ok ubuntu:24.04 desinstala

**C38** - Com resposta do GitHub: versão instalada, última e, se diferem, o comando de atualização (PROD-32, AC 1)
Proof: run unit | test version_shows_installed_latest_and_update_command ... ok

**C39** - Falha ou mais de 5 s: mostra a instalada, diz que não consultou, saída 0 (PROD-33, AC 2)
Proof: run unit | test version_survives_failure_and_timeout ... ok

**C40** - Só `version` e o script citam o GitHub (PROD-34, AC 3)
Proof: run unit | test only_version_talks_to_github ... ok

**C41** - Com `GITHUB_TOKEN` a consulta leva o cabeçalho `Authorization` (PROD-38, AC 4)
Proof: run unit | test version_sends_the_token_when_set ... ok

**C42** - O token não aparece em saída nem erro (PROD-39, AC 5)
Proof: run unit | test version_never_prints_the_token ... ok

**C43** - A varredura cobre todas as branches e relata regra, arquivo e commit sem o valor (PROD-41, AC 1)
Proof: run audit | ok segredo em outra branch relatado sem o valor

**C44** - Tarball sem `sentinel`: sai diferente de 0 sem alterar `$HOME` (PROD-10, edge 1)
Proof: run unit | test tarball_without_sentinel_changes_nothing ... ok

**C45** - Com espaços em `HOME` a instalação conclui (PROD-11, edge 3)
Proof: run unit | test home_with_spaces_installs ... ok

**C46** - Falha ao copiar um dos binários: saída diferente de 0, settings, unit e binário anterior intactos (PROD-11, edge 2)
Proof: run unit | test failed_widget_copy_changes_nothing ... ok

**C47** - Caminhos `/home/`, e-mails e nomes de máquina saem com arquivo e linha (PROD-42, AC 2)
Proof: run audit | ok dados pessoais com arquivo e linha

**C48** - `LICENSE` Apache-2.0, campo `license` nos dois manifestos e linha no README (PROD-43, AC 7)
Proof: run unit | test license_is_apache_2_in_file_manifests_and_readme ... ok

**C49** - Segredos e dados pessoais em PRs, issues e comentários saem com o número da PR ou issue (PROD-44, AC 3)
Proof: run audit | ok textos de PRs e issues varridos

**C50** - Documentos que citam modelo de negócio, planos, preço ou concorrentes são listados (PROD-45, AC 4)
Proof: run audit | ok documentos de estrategia listados

**C51** - Relatório dentro do git é recusado sem gravar, também num diretório ignorado (PROD-46, AC 5)
Proof: run audit | ok relatorio dentro do git recusado

**C52** - O relatório registra o commit lido e cada ref com seu commit (PROD-47, AC 6)
Proof: run audit | ok commit e refs lidos registrados

**C53** - O encerramento do install alcança `sentinel-widget` em qualquer caminho, só do mesmo uid (PROD-30, AC 2)
Proof: run unit | test update_stops_every_sentinel_widget_of_the_user ... ok

**C54** - Sem widget novo, o que está rodando fica; parado, é aberto (PROD-48, AC 5)
Proof: run unit | test install_without_a_new_widget_leaves_the_running_one ... ok

**C55** - Falha ao encerrar ou iniciar vira aviso e o install termina com sucesso (PROD-49, AC 6)
Proof: run unit | test widget_stop_or_start_failure_warns_and_install_succeeds ... ok

**C56** - O `sentinel-widget` empacotado exige no máximo glibc 2.34 (PROD-04, AC 4)
Proof: run package | ok widget exige glibc 2.34 (piso 2.34)

**C57** - Sessão gráfica é `DISPLAY` ou `WAYLAND_DISPLAY` definida e não vazia, lida do ambiente real (PROD-40, AC 4)
Proof: run unit | test a_graphical_session_is_display_or_wayland_display_not_empty ... ok

---

## Handoff

**Settled mid-build:** coordenador, 2026-12-07: "pode usar um sub-agente, só para a verificação independente"; PR seguinte parte da branch anterior, base main, descrição diz qual PR inclui e quais commits são novos; merge sempre com merge commit; walk na sessão do dono só avisando antes, com o que muda e como desfazer; PR #33 aprovado pelo coordenador; o PRD do instalador só entra no PR 5 depois da decisão do dono sobre estratégia e dados pessoais; dono, 2026-12-07: e-mail dos commits e caminho do home podem ficar públicos sem reescrever histórico, documentos de negócio fora do git continuam fora (sem citar os nomes no repositório), o PRD do instalador entra no PR 5; sem mudança de código
**Dispatched:** Verifier (sub-agente independente) sobre HEAD 42d6ffe, returned; 7 achados fechados em um commit
**Walked:** none

Walks pendentes: (1) PR 2 e PR 4 com o workflow verde no GitHub; (2) na sessão do dono, com aviso antes: instalar o pacote local, serviço `systemd --user` ativo, widget abre na hora, abre sozinho num novo login, `uninstall` o fecha; (3) o release real, só com OK do dono (tag, tempo do comando).
