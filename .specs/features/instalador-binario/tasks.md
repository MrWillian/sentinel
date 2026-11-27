# Instalador do binário Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: none - Medium, design inline abaixo
**Status**: Approved
**Approved**: 2026-11-20 - user: "tasks approved, dont execute yet"
**Build**: `dev/cargo build --all-targets; dev/cargo clippy --all-targets -- -D warnings; dev/cargo fmt --check`
**Run unit**: `dev/cargo test --all-targets 2>&1`

Toda chamada a `cargo` passa por `dev/cargo` (AD-005). Os nomes de teste citados nas Checks são contrato: cada task cria o teste com exatamente esse nome. `cargo test` imprime `test <nome> ... ok` para testes de `tests/*.rs` e `test <módulo>::tests::<nome> ... ok` para testes unitários. Linha de base em d957dcd: 101 testes (1 `#[ignore]`).

### Design inline

- `Paths::bin_file()` → `<home>/.local/bin/sentinel`. Fonte única do destino para install, uninstall e testes.
- Novo `src/installer/binary.rs`:
  - `place(src: &Path, dest: &Path) -> Result<(), String>` — se `src` e `dest` são o mesmo arquivo (mesmo `dev`+`ino`), não faz nada; senão cria a pasta, copia para `.sentinel.tmp-<pid>` na mesma pasta, `chmod 0755`, `rename` sobre `dest`. Erro nomeia `dest`.
  - `remove(dest: &Path) -> Option<String>` — apaga `dest`; ausente → `None`; outra falha → aviso com o caminho.
- `System` ganha `fn path_var(&self) -> Option<OsString>` (o `RealSystem` lê `PATH`; o falso dos testes recebe o valor).
- `installer::install(paths, cfg, exe, sys)`: lê e valida o settings (como hoje) **antes** de tocar em `~/.local/bin`; depois `binary::place(exe, bin_file)`; a partir daí hooks e unit usam `bin_file`, nunca `exe`. `Report` ganha `binary: Option<PathBuf>`; `main` imprime `Binário: <caminho>`.
- `systemd::install`: `daemon-reload`, `enable sentinel.service`, `restart sentinel.service`; para na primeira falha (comportamento atual do laço, com a nova lista).
- `installer::uninstall`: depois de `systemd::uninstall`, `binary::remove(bin_file)`.
- `install.sh` na raiz: `#!/bin/sh`, `set -eu`, `ROOT=$(cd "$(dirname "$0")" && pwd)`, `cd "$ROOT"`, `dev/cargo build --release`, `exec target/release/sentinel install`. `set -e` propaga o código do build; `exec` propaga o do install.

---

## Test Coverage Matrix

> Gerada a partir da matriz aprovada do notificador-mvp (`.specs/features/notificador-mvp/tasks.md`) e desta spec. Guidelines found: none (sem `AGENTS.md`, `CONTRIBUTING.md` ou CI) - strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Caminhos (`config`) | unit | Todos os ramos | `#[cfg(test)] mod tests` em `src/config.rs` | `dev/cargo test --lib` |
| Cópia/remoção do binário (`installer/binary`) | unit | Todos os ramos e caminhos de erro | `#[cfg(test)] mod tests` em `src/installer/binary.rs` | `dev/cargo test --lib` |
| Instalador (`installer`, `installer/systemd`, `main`) | integration | `HOME` temporário, `System` falso e binário real (`CARGO_BIN_EXE_sentinel`); 1:1 com os ACs; feliz + falha | `tests/install.rs` | `dev/cargo test --all-targets` |
| Script (`install.sh`) | integration | Processo `/bin/sh` real com `dev/cargo` e `sentinel` substitutos; sucesso + cada falha | `tests/install_sh.rs` | `dev/cargo test --all-targets` |

## Gate Check Commands

> Gerado do repositório - confirmar antes do Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com testes unit | `dev/cargo test --lib` |
| Full | Tasks com testes de integração | `dev/cargo test --all-targets` |
| Build | Fim de fase e última task | `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets` |

---

## Execution Plan

Fases em sequência; dentro da fase, tasks em ordem. Setas = `Depends on` dentro da fase; dependências de fases anteriores estão só no corpo da task.

### Phase 1: Peças

```
T1 → T2
```

### Phase 2: Install e uninstall

```
T2 → T3
T3 → T4
T3 → T5
```

### Phase 3: Script

```
T3 → T6
```

---

## Task Breakdown

### T1: `Paths::bin_file`

**What**: Método `Paths::bin_file()` que devolve `<home>/.local/bin/sentinel`.
**Where**: `src/config.rs`
**Depends on**: None
**Reuses**: `Paths::token_file` / `events_file`
**Requirement**: INST-01

**Done when**:

- [x] Teste unitário `config::tests::bin_file_is_home_local_bin_sentinel` cobre `HOME` comum e `HOME` com `XDG_CONFIG_HOME` definido (o destino não segue XDG)
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: 102 tests pass (no silent deletions)

**Tests**: unit
**Gate**: quick
**Commit**: `feat(config): add Paths::bin_file`

---

### T2: Módulo `installer::binary`

**What**: `place(src, dest)` (cópia atômica 0755, no-op quando é o mesmo arquivo) e `remove(dest)` (aviso em falha, nada quando ausente).
**Where**: `src/installer/binary.rs` (novo; `pub mod binary;` em `src/installer/mod.rs`)
**Depends on**: T1
**Reuses**: estilo de erro em português de `installer/mod.rs` (`não foi possível gravar <caminho>: <e>`)
**Requirement**: INST-01, INST-03, INST-04, INST-05, INST-09, INST-12

**Done when**:

- [x] Testes unitários: cópia com mesmo conteúdo, modo `0755` e pasta criada; mesmo arquivo → conteúdo e inode intactos; destino existente → inode novo e sem temporário restante; pasta-destino é arquivo → `Err` com o caminho; `remove` ausente → `None`; `remove` em pasta sem escrita → `Some(aviso)` com o caminho
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: 108 tests pass (no silent deletions)

**Tests**: unit
**Gate**: quick
**Commit**: `feat(installer): add atomic binary placement`

---

### T3: `install` copia o binário e usa `~/.local/bin`

**What**: `installer::install` valida o settings, chama `binary::place(exe, bin_file)`, grava hooks e unit com `bin_file`, avisa sobre `PATH` (via `System::path_var`) e informa o caminho no `Report`; `main` imprime `Binário: <caminho>`.
**Where**: `src/installer/mod.rs` (+ linha de saída em `src/main.rs`)
**Depends on**: T2
**Reuses**: `read_settings`, `check_hooks_shape`, `FakeSystem` e `home_with` de `tests/install.rs`
**Requirement**: INST-01, INST-02, INST-03, INST-04, INST-05, INST-06

**Done when**:

- [x] `tests/install.rs`: os testes que usam `EXE`/`COMMAND`/`UNIT_TEXT` passam a usar um binário de origem real numa pasta temporária e o comando `"<HOME>/.local/bin/sentinel" hook`; nenhuma asserção removida
- [x] Novos testes: `install_copies_binary_to_local_bin`, `install_hooks_point_to_local_bin` (com `HOME` contendo espaço), `install_unit_execs_local_bin`, `install_from_local_bin_keeps_file`, `install_replaces_existing_binary_by_rename`, `install_copy_failure_exits_nonzero_without_changes`, `install_warns_when_local_bin_not_in_path`, `install_prints_installed_binary_path`
- [x] `install_rejects_invalid_json_without_writing` continua passando e `~/.local/bin` não é criado nele
- [x] Gate check passes: `dev/cargo test --all-targets`
- [x] Test count: 116 tests pass (no silent deletions)

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): install the binary to ~/.local/bin`

---

### T4: Install reinicia a unit

**What**: `systemd::install` chama `daemon-reload`, `enable sentinel.service`, `restart sentinel.service` e para na primeira falha.
**Where**: `src/installer/systemd.rs`
**Depends on**: T3
**Reuses**: laço atual de `systemd::install`
**Requirement**: INST-07, INST-08, INST-09

**Done when**:

- [x] `install_writes_and_enables_user_unit` atualizado para a nova sequência
- [x] `FakeSystem` ganha falha na N-ésima chamada
- [x] Novos testes: `install_restarts_unit_after_enable`, `install_stops_systemctl_calls_after_first_failure`, `install_twice_leaves_only_sentinel_in_local_bin`
- [x] Gate check passes: `dev/cargo test --all-targets`
- [x] Test count: 119 tests pass (no silent deletions)

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): restart the daemon on install`

---

### T5: Uninstall remove o binário

**What**: `installer::uninstall` chama `binary::remove(bin_file)` depois de `systemd::uninstall` e junta o aviso ao `Report`.
**Where**: `src/installer/mod.rs`
**Depends on**: T3
**Reuses**: `binary::remove` (T2)
**Requirement**: INST-10, INST-11, INST-12

**Done when**:

- [x] `FakeSystem` anota se `~/.local/bin/sentinel` existia em cada chamada `systemctl`
- [x] Novos testes: `uninstall_removes_binary_after_unit`, `uninstall_never_removes_binary_outside_local_bin`, `uninstall_without_binary_succeeds`, `uninstall_from_local_bin_removes_itself`, `uninstall_warns_when_binary_removal_fails`
- [x] Gate check passes: `dev/cargo test --all-targets`
- [x] Test count: 124 tests pass (no silent deletions)

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): remove the binary on uninstall`

---

### T6: `install.sh`

**What**: Script POSIX na raiz que roda `dev/cargo build --release` e depois `target/release/sentinel install`, propagando os códigos de saída.
**Where**: `install.sh` (novo, modo 0755; teste em `tests/install_sh.rs`)
**Depends on**: T3
**Reuses**: padrão de `dev/cargo` (`set -eu`, `ROOT` a partir de `$0`)
**Requirement**: INST-13, INST-14, INST-15

**Done when**:

- [x] `tests/install_sh.rs` copia `install.sh` para uma raiz temporária com `dev/cargo` e `target/release/sentinel` substitutos que registram argumentos, pasta e código de saída
- [x] Novos testes: `install_sh_builds_then_installs`, `install_sh_stops_when_build_fails`, `install_sh_propagates_install_failure`, `install_sh_runs_under_posix_sh`
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: 128 tests pass (no silent deletions)

**Tests**: integration
**Gate**: build
**Commit**: `feat: add install.sh to build and install in one step`

---

## Checks

**C1** - `install` grava em `<HOME>/.local/bin/sentinel` uma cópia byte a byte do binário executado, modo `0755`, criando a pasta (INST-01, P1 Install AC 1)
Proof: run unit | test install_copies_binary_to_local_bin ... ok

**C2** - Os três hooks do Sentinel têm o comando `"<HOME>/.local/bin/sentinel" hook`, também com `HOME` contendo espaço (INST-02, P1 Install AC 2)
Proof: run unit | test install_hooks_point_to_local_bin ... ok

**C3** - A unit tem `ExecStart=<HOME>/.local/bin/sentinel daemon` (INST-02, P1 Install AC 3)
Proof: run unit | test install_unit_execs_local_bin ... ok

**C4** - Install rodado de `~/.local/bin/sentinel` deixa o arquivo com o mesmo conteúdo e conclui (INST-03, P1 Install AC 4)
Proof: run unit | test install_from_local_bin_keeps_file ... ok

**C5** - Um `~/.local/bin/sentinel` existente é substituído por `rename` (inode novo; um descritor aberto no antigo ainda lê o conteúdo antigo) (INST-04, P1 Install AC 5)
Proof: run unit | test install_replaces_existing_binary_by_rename ... ok

**C6** - Com `~/.local/bin` sendo um arquivo, `sentinel install` sai com código ≠ 0, a mensagem cita o caminho, o settings fica byte a byte igual e a unit não existe (INST-05, P1 Install AC 6)
Proof: run unit | test install_copy_failure_exits_nonzero_without_changes ... ok

**C7** - Sem `<HOME>/.local/bin` no `PATH`, install avisa citando a pasta e instala; com ela no `PATH`, não avisa (INST-06, P1 Install AC 7)
Proof: run unit | test install_warns_when_local_bin_not_in_path ... ok

**C8** - `sentinel install` imprime o caminho `<HOME>/.local/bin/sentinel` no stdout (INST-01, P1 Install AC 8)
Proof: run unit | test install_prints_installed_binary_path ... ok

**C9** - Install chama exatamente `daemon-reload`, `enable sentinel.service`, `restart sentinel.service`, nessa ordem, com a unit já gravada (INST-07, P1 Atualizar AC 1)
Proof: run unit | test install_restarts_unit_after_enable ... ok

**C10** - Falha em uma chamada `systemctl` gera aviso com o comando, nenhuma chamada seguinte, hooks/unit/binário instalados e `Ok` (INST-08, P1 Atualizar AC 2)
Proof: run unit | test install_stops_systemctl_calls_after_first_failure ... ok

**C11** - Dois installs seguidos: uma entrada do Sentinel por evento e `~/.local/bin` contendo só `sentinel` (INST-09, P1 Atualizar AC 3)
Proof: run unit | test install_twice_leaves_only_sentinel_in_local_bin ... ok

**C12** - Uninstall apaga `~/.local/bin/sentinel`, que ainda existia durante o `disable --now` (INST-10, P1 Uninstall AC 1)
Proof: run unit | test uninstall_removes_binary_after_unit ... ok

**C13** - Uninstall mantém o binário de origem e um `sentinel` em outra pasta do `HOME` (INST-11, P1 Uninstall AC 2)
Proof: run unit | test uninstall_never_removes_binary_outside_local_bin ... ok

**C14** - Sem `~/.local/bin/sentinel`, uninstall remove hooks e unit e devolve `Ok` (INST-12, P1 Uninstall AC 3)
Proof: run unit | test uninstall_without_binary_succeeds ... ok

**C15** - `~/.local/bin/sentinel uninstall` apaga o próprio arquivo e sai com 0 (INST-10, P1 Uninstall AC 4)
Proof: run unit | test uninstall_from_local_bin_removes_itself ... ok

**C16** - Com `~/.local/bin` sem permissão de escrita, uninstall avisa citando o caminho, devolve `Ok` e hooks e unit já foram removidos (INST-12, P1 Uninstall AC 5)
Proof: run unit | test uninstall_warns_when_binary_removal_fails ... ok

**C17** - `install.sh` chamado de outra pasta roda `dev/cargo build --release` na raiz e depois `target/release/sentinel install` (INST-13, P1 Script AC 1)
Proof: run unit | test install_sh_builds_then_installs ... ok

**C18** - Build com código 3 → `install.sh` sai com 3 e `sentinel` não roda (INST-14, P1 Script AC 2)
Proof: run unit | test install_sh_stops_when_build_fails ... ok

**C19** - `sentinel install` com código 4 → `install.sh` sai com 4 (INST-14, P1 Script AC 3)
Proof: run unit | test install_sh_propagates_install_failure ... ok

**C20** - `install.sh` tem shebang `#!/bin/sh`, roda sob `dash` e não chama `cargo`, `rustc` ou `rustup` fora de `dev/cargo` (INST-15, P1 Script AC 4)
Proof: run unit | test install_sh_runs_under_posix_sh ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** Verifier at c66fa69 returned (FAIL, 2 findings)
**Walked:** none — no screen; Independent Tests ran as `dev/cargo test --all-targets` (temp HOME, FakeSystem, install.sh stubs).

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3

Phase 1:  T1 ------→ T2
Phase 2:  T3 ------→ T4
          T3 ------→ T5
Phase 3:  T6
```

Execution is strictly sequential - there is no intra-phase parallelism. 6 tasks fit one batch: execução inline, sem sub-agentes de batch. O Verifier roda depois da última task.

---

## Task Granularity Check

| Task | Scope | Status |
| ---- | ----- | ------ |
| T1: `Paths::bin_file` | 1 função | ✅ Granular |
| T2: `installer::binary` | 1 módulo, 2 funções coesas | ✅ Granular |
| T3: install copia e usa `~/.local/bin` | 1 função (`install`) + 1 linha de saída em `main` | ⚠️ OK, coeso |
| T4: reinício da unit | 1 função (`systemd::install`) | ✅ Granular |
| T5: uninstall remove binário | 1 função (`uninstall`) | ✅ Granular |
| T6: `install.sh` | 1 arquivo | ✅ Granular |

## Diagram-Definition Cross-Check

| Task | Depends On (task body) | Diagram Shows | Status |
| ---- | ---------------------- | ------------- | ------ |
| T1 | None | - | ✅ Match |
| T2 | T1 | T1 → T2 | ✅ Match |
| T3 | T2 (phase 1) | T2 → T3 | ✅ Match |
| T4 | T3 | T3 → T4 | ✅ Match |
| T5 | T3 | T3 → T5 | ✅ Match |
| T6 | T3 (phase 2) | T3 → T6 | ✅ Match |

## Test Co-location Validation

| Task | Code Layer Created/Modified | Matrix Requires | Task Says | Status |
| ---- | --------------------------- | --------------- | --------- | ------ |
| T1 | Caminhos (`config`) | unit | unit | ✅ OK |
| T2 | `installer/binary` | unit | unit | ✅ OK |
| T3 | Instalador | integration | integration | ✅ OK |
| T4 | Instalador | integration | integration | ✅ OK |
| T5 | Instalador | integration | integration | ✅ OK |
| T6 | Script | integration | integration | ✅ OK |
