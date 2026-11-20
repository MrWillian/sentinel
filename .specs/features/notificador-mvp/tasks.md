# Notificador de agentes (MVP) Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/notificador-mvp/design.md`
**Status**: Approved
**Approved**: 2026-11-17 - user: "tasks approved"
**Build**: `dev/cargo build --all-targets; dev/cargo clippy --all-targets -- -D warnings; dev/cargo fmt --check`
**Run unit**: `dev/cargo test --all-targets 2>&1`

Toda chamada a `cargo` passa por `dev/cargo`, que roda no container `dev/Dockerfile` (nada instalado no home do usuário). Os nomes de teste citados nas Checks são contrato: cada task cria o teste com exatamente esse nome. `cargo test` imprime uma linha `test <caminho>::<nome> ... ok` por teste; os testes de `tests/*.rs` aparecem sem prefixo de módulo.

---

## Test Coverage Matrix

> Gerada a partir do design aprovado (Tech Decisions → Testes) e da spec; o repositório não tem testes nem guias de qualidade. Guidelines found: none - strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras visíveis (`render`, `hook/translate`) | unit | Todos os ramos; 1:1 com os ACs; todos os edge cases listados | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| Estado e dados (`daemon/state`, `transcript`, `eventlog`, `config`, `token`, `protocol`, `installer/settings`, `focus`) | unit | Todos os ramos e caminhos de erro | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| Daemon HTTP (`daemon/server`, `daemon/permission`, `daemon/events`) | integration | Todas as rotas: feliz + edge + falha, com daemon em `127.0.0.1:0` e `FakeNotifier` | `tests/server_api.rs`, `tests/permission_flow.rs`, `tests/event_flow.rs` | `dev/cargo test --all-targets` |
| Binário (`main`, `hook`, `daemon` cmd, `status`) | integration | Processo real via `CARGO_BIN_EXE_sentinel`: códigos de saída, stdout, tempos | `tests/hook_cli.rs`, `tests/daemon_bin.rs`, `tests/status_cli.rs` | `dev/cargo test --all-targets` |
| Instalador (`installer`, `installer/systemd`) | integration | `HOME` temporário, `System` falso; feliz + JSON inválido + ausente + repetido | `tests/install.rs` | `dev/cargo test --all-targets` |
| `notifier/dbus` | none (automático) | D-Bus real só em teste `#[ignore]` manual + walk | `src/notifier/dbus.rs` | `dev/cargo test --lib --no-run` no container, depois o binário de teste em `target/debug/deps/` com `--ignored dbus_` no host (manual) |
| Scaffolding / spike | none | build gate | - | build gate only |

## Gate Check Commands

> Gerado do design - confirmar antes do Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com testes unit | `dev/cargo test --lib` |
| Full | Tasks com testes de integração | `dev/cargo test --all-targets` |
| Build | Fim de fase e tasks sem testes | `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets` |

---

## Execution Plan

Fases em sequência; dentro da fase, tasks em ordem. Setas = `Depends on` dentro da fase; dependências de fases anteriores estão só no corpo da task.

### Phase 1: Foundation

```
T1 → T3
T1 → T4 → T5
T2
```

### Phase 2: Regras puras

```
T3 → T6
T3 → T7
T1 → T8
T3 → T9
T3 → T10
T3 → T11
T4 → T11
```

### Phase 3: Daemon

```
T3 → T12
T12 → T13 → T14 → T15 → T17
T12 → T16 → T17
```

### Phase 4: Hook e CLI

```
T9 → T18
T17 → T18
T1 → T19 → T20 → T21
T17 → T22
T15 → T23
```

---

## Task Breakdown

### T1: Criar o crate `sentinel`

**What**: Ambiente de build em container (`dev/Dockerfile` a partir de `rust:<versão estável>-bookworm` + clippy + rustfmt; `dev/cargo` roda `docker run --rm -u $(id -u):$(id -g)` com o repo em `/work` e `CARGO_HOME=/work/.cargo`), e o crate binário+lib com dependências do design e CLI clap com os subcomandos `daemon`, `hook`, `install`, `uninstall`, `status` ainda vazios (saem com 0).
**Where**: `Cargo.toml`
**Depends on**: None
**Reuses**: AD-004
**Requirement**: RNF-07

**Done when**:

- [x] `dev/Dockerfile` e `dev/cargo` criados; `.cargo/` e `target/` no `.gitignore`; nada instalado no home do usuário
- [x] Binário de `target/debug/sentinel` roda no host (glibc do bookworm ≤ 2.39)
- [x] `Cargo.toml` com tokio, axum, zbus (sem `libdbus`), ureq, serde, serde_json (`preserve_order`), clap, getrandom, hex, time, x11rb; `src/lib.rs` e `src/main.rs`
- [x] `dev/cargo run -- --help` lista os 5 subcomandos
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `chore(sentinel): scaffold crate and CLI`

---

### T2: Spike do GNOME e do `PermissionRequest`

**What**: Registrar em `spike.md` (1) se o GNOME 46 mostra 3 ações sem expandir a notificação e se urgência crítica a mantém na tela, via `gdbus call ... Notify`; (2) com um hook `PermissionRequest` de teste que dorme 30 s numa pasta descartável, se o Claude Code 2.1.326 mostra o diálogo em paralelo e o que acontece com o hook quando o usuário responde no terminal.
**Where**: `.specs/features/notificador-mvp/spike.md`
**Depends on**: None
**Reuses**: -
**Requirement**: RF-10, RF-13, RNF-05

**Done when**:

- [ ] `spike.md` responde às duas perguntas com o que foi observado
- [ ] A linha "Diálogo do terminal enquanto o hook espera" das Assumptions da spec é atualizada com o resultado
- [ ] O hook de teste é removido do settings (settings igual ao de antes)

**Tests**: none
**Gate**: build
**Commit**: `docs(spec): record GNOME and PermissionRequest spike`

---

### T3: Tipos do protocolo

**What**: `HookInput`, `PermissionBody`, `EventBody`, `DecisionResponse`, `SessionsResponse`, `NotificationSpec` com serde, e fixtures JSON dos três eventos copiadas da doc de hooks.
**Where**: `src/protocol.rs`
**Depends on**: T1
**Reuses**: contrato do PRD; exemplos da doc de hooks (`tests/fixtures/`)
**Requirement**: RF-06, RF-07

**Done when**:

- [x] Teste `hook_input_parses_documented_fixtures` lê as 3 fixtures; campos desconhecidos são ignorados
- [x] `DecisionResponse` serializa `{ "decision": null }` quando sem decisão
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(protocol): define hook and daemon contract types`

---

### T4: Config e caminhos XDG

**What**: `Paths::from_env` e `Config::load` com padrões `port 7777`, `timeout_secs 120`, `session_ttl_mins 60`.
**Where**: `src/config.rs`
**Depends on**: T1
**Reuses**: -
**Requirement**: RF-01, RF-16

**Done when**:

- [x] Testes `defaults_are_port_7777_timeout_120_ttl_60`, `config_json_overrides_defaults`, `xdg_vars_override_home_defaults`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(config): load config and XDG paths`

---

### T5: Token local

**What**: `token::ensure`, `token::read`, `token::matches` (tempo constante).
**Where**: `src/token.rs`
**Depends on**: T4
**Reuses**: `Paths`
**Requirement**: RNF-03

**Done when**:

- [x] Testes `ensure_creates_32_byte_hex_token_mode_600`, `ensure_keeps_existing_token`, `matches_rejects_wrong_or_missing_bearer`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(token): generate and check local bearer token`

---

### T6: Render da notificação de permissão

**What**: `render::permission` e `render::subject`: título com nome da sessão, corpo com ferramenta e assunto truncado (199 + "…"), texto escapado, botões conforme sugestões, urgência crítica.
**Where**: `src/render.rs`
**Depends on**: T3
**Reuses**: `NotificationSpec`
**Requirement**: RF-10, RF-15

**Done when**:

- [x] Testes das Checks C2, C3, C47, C58
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(render): build permission notification`

---

### T7: Render das notificações de status

**What**: `render::status`: tipos que notificam, trecho de 200 caracteres do Stop (campo ou fallback recebido), "Turno encerrado.", botões "Abrir sessão"/"Dispensar".
**Where**: `src/render.rs` (adiciona)
**Depends on**: T3
**Reuses**: `render::truncate`
**Requirement**: RF-11, RF-12

**Done when**:

- [x] Testes das Checks C15, C16, C17, C18
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(render): build Stop and Notification notifications`

---

### T8: Leitor de transcrição

**What**: `transcript::last_assistant_text`: últimos 256 KiB, de trás para frente, última mensagem `assistant` com texto.
**Where**: `src/transcript.rs`
**Depends on**: T1
**Reuses**: -
**Requirement**: RF-11

**Done when**:

- [x] Testes `last_assistant_text_reads_last_text_message`, `last_assistant_text_skips_tool_only_and_invalid_lines`, `last_assistant_text_none_for_missing_file`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(transcript): read last assistant text from session JSONL`

---

### T9: Tradução daemon → saída de hook

**What**: `translate::permission_body`, `event_body`, `permission_output` (allow, deny + message, allow + `updatedPermissions` com `userSettings`, `None` para null).
**Where**: `src/hook/translate.rs`
**Depends on**: T3
**Reuses**: formato da doc de hooks
**Requirement**: RF-06, RF-14, RF-15, RF-16

**Done when**:

- [x] Testes `allow_maps_to_behavior_allow`, `deny_maps_to_behavior_deny_with_message`, `always_maps_suggestions_to_user_settings`, `null_decision_maps_to_no_output`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(hook): translate daemon decisions to hook output`

---

### T10: Estado de sessões e pedidos

**What**: `State` com sessões, pendentes com `oneshot`, `resolve` único, `expire`, `snapshot`, `display_name`, id da notificação de status por sessão.
**Where**: `src/daemon/state.rs`
**Depends on**: T3
**Reuses**: -
**Requirement**: RF-03, RF-13

**Done when**:

- [x] Testes das Checks C36, C40, C59 e `expire_drops_idle_sessions_without_pending`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(daemon): track sessions and pending requests`

---

### T11: Log de eventos

**What**: `EventLog::append` e `LogEntry` sem conteúdo de arquivo; falha de escrita ignorada.
**Where**: `src/eventlog.rs`
**Depends on**: T3, T4
**Reuses**: `Paths`
**Requirement**: RF-04

**Done when**:

- [x] Testes da Check C49 e `append_ignores_unwritable_path`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(eventlog): append JSONL events without file contents`

---

### T12: Trait `Notifier` e `FakeNotifier`

**What**: Trait `Notifier`, `NotifierEvent`, e `FakeNotifier` que grava show/close, permite `click`/`close_by_user` e simular falha ou atraso.
**Where**: `src/notifier/mod.rs`
**Depends on**: T3
**Reuses**: `NotificationSpec`
**Requirement**: RNF-05

**Done when**:

- [x] Testes `fake_records_show_and_close`, `fake_emits_action_and_closed_events`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(notifier): add notifier trait and fake`

---

### T13: Servidor, autenticação, health e sessions

**What**: `bind` (só 127.0.0.1), `serve`, middleware de token, `GET /v1/health`, `GET /v1/sessions`.
**Where**: `src/daemon/server.rs`
**Depends on**: T12
**Reuses**: `State` (T10), `token::matches` (T5), `Config` (T4)
**Requirement**: RF-01, RF-03, RNF-03

**Done when**:

- [x] `tests/server_api.rs` com os testes das Checks C33, C34, C43
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): serve authenticated health and sessions endpoints`

---

### T14: Endpoint de permissão

**What**: `POST /v1/permission`: registra pendente, notifica, `select!` entre clique/fechada/timeout/shutdown, `PendingGuard` para desconexão, dispatcher de ações por id de pedido, log.
**Where**: `src/daemon/permission.rs`
**Depends on**: T13
**Reuses**: `render::permission` (T6), `EventLog` (T11)
**Requirement**: RF-06, RF-13, RF-14, RF-15, RF-16, RNF-01, RNF-02

**Done when**:

- [x] `tests/permission_flow.rs` com os testes das Checks C8, C9, C10, C11, C37, C38, C39, C46, C48, C50
- [x] Se o teste de desconexão (C39) falhar com o hyper, o fallback do design é aplicado na mesma task (não falhou: o hyper descarta a future do handler quando o cliente fecha o socket; fallback não necessário)
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): resolve permission requests via notification`

---

### T15: Endpoint de eventos e notificação de status

**What**: `POST /v1/event` com `202` imediato, notificação de status por sessão com `replaces_id`, ações `dismiss` e `open` (encaminha para `focus`, ainda no-op), fallback do transcript.
**Where**: `src/daemon/events.rs`
**Depends on**: T14
**Reuses**: `render::status` (T7), `transcript` (T8)
**Requirement**: RF-07, RF-11, RF-12

**Done when**:

- [x] `tests/event_flow.rs` com os testes das Checks C14, C19, C20
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): notify Stop and waiting events per session`

---

### T16: `DbusNotifier`

**What**: Notifier real via zbus: `Notify` (actions, hints de urgência, `replaces_id`), `CloseNotification`, sinais `ActionInvoked`/`NotificationClosed`; sem barramento, `show` retorna erro (daemon segue funcionando).
**Where**: `src/notifier/dbus.rs`
**Depends on**: T12
**Reuses**: resultado do spike (T2)
**Requirement**: RNF-05

**Done when**:

- [x] Teste `#[ignore]` `dbus_shows_three_actions_and_reports_click` para rodar à mão
- [x] Teste `connect_without_session_bus_yields_error_not_panic`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(notifier): send freedesktop notifications over D-Bus`

---

### T17: Subcomando `sentinel daemon`

**What**: Liga config, token, `DbusNotifier`, estado e servidor; SIGINT/SIGTERM respondem `null` aos pendentes; porta ocupada sai ≠0 nomeando a porta.
**Where**: `src/daemon/mod.rs`
**Depends on**: T15, T16
**Reuses**: `serve`, `bind`
**Requirement**: RF-01, RF-02, RNF-01, RNF-04, RNF-06

**Done when**:

- [x] `tests/daemon_bin.rs` com os testes das Checks C35, C41, C42, C53
- [x] Gate build passa

**Tests**: integration
**Gate**: build
**Commit**: `feat(daemon): run daemon process with graceful shutdown`

---

### T18: Subcomando `sentinel hook`

**What**: `hook::run`: stdin → health (200 ms) → `/v1/permission` ou `/v1/event` (80 ms) → stdout traduzido; qualquer falha = sem saída e código 0.
**Where**: `src/hook.rs`
**Depends on**: T9, T17
**Reuses**: `translate` (T9), `token::read` (T5)
**Requirement**: RF-06, RF-07, RF-08, RF-14, RF-15, RF-16, RNF-01, RNF-02

**Done when**:

- [x] `tests/hook_cli.rs` com os testes das Checks C1, C4, C5, C6, C7, C12, C13, C21, C45, C55, C56, C57
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(hook): bridge Claude Code hooks to the daemon`

---

### T19: Merge de hooks no settings

**What**: `settings::add_hooks`, `remove_hooks`, `is_ours`; timeout do `PermissionRequest` = `timeout_secs + 10`; registro de chaves vazias pré-existentes.
**Where**: `src/installer/settings.rs`
**Depends on**: T1
**Reuses**: serde_json `preserve_order`
**Requirement**: RF-05, RF-09, RNF-08

**Done when**:

- [x] Testes da Check C24 e `remove_hooks_drops_emptied_groups_and_events`, `is_ours_matches_only_sentinel_hook_commands`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(installer): merge and remove Sentinel hook entries`

---

### T20: `sentinel install` / `uninstall`

**What**: Orquestração: backup com timestamp, JSON inválido → erro sem escrever, settings ausente → cria, token, escrita atômica, aviso de versão do Claude Code, aviso de outro handler `PermissionRequest`.
**Where**: `src/installer/mod.rs`
**Depends on**: T19
**Reuses**: `token::ensure` (T5), `System` trait
**Requirement**: RF-05, RF-09, RNF-03, RNF-07, RNF-08, RNF-09

**Done when**:

- [x] `tests/install.rs` com os testes das Checks C22, C23, C25, C26, C27, C28, C29, C30, C31; Check C32 passa
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): install and uninstall reversibly`

---

### T21: Unit systemd do usuário

**What**: Grava/remove `~/.config/systemd/user/sentinel.service` (`ExecStart=<exe> daemon`) e chama `systemctl --user enable --now` / `disable --now` pelo `System`; falha do systemctl vira aviso.
**Where**: `src/installer/systemd.rs`
**Depends on**: T20
**Reuses**: `System` trait
**Requirement**: RF-02

**Done when**:

- [x] Testes das Checks C52, C54 em `tests/install.rs`
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): manage systemd user service`

---

### T22: Subcomando `sentinel status`

**What**: Lista sessões e pedidos de `GET /v1/sessions`; "daemon parado" e código 1 sem daemon.
**Where**: `src/status.rs`
**Depends on**: T17
**Reuses**: `SessionsResponse`, `render::truncate`
**Requirement**: RF-18

**Done when**:

- [x] `tests/status_cli.rs` com os testes das Checks C60, C61
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(status): list sessions and pending requests`

---

### T23: Abrir sessão

**What**: `focus::open_session`: X11 por EWMH subindo a árvore de `claude_pid`; senão `wl-copy`/`xclip` + "Diretório copiado: <dir>"; senão "Sessão em <dir>". Liga a ação `open` do T15 a esta função.
**Where**: `src/focus.rs`
**Depends on**: T15
**Reuses**: `Notifier`
**Requirement**: RF-17

**Done when**:

- [x] Testes da Check C63 e `x11_path_skipped_on_wayland`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(focus): open session window or hand over its directory`

---

## Checks

**C1** - O hook envia `POST /v1/permission` com `session_id`, `cwd`, `hook_event`, `tool` e `input` e espera a resposta (RF-06, P1 Aprovar AC 1)
Proof: run unit | test hook_forwards_permission_request_fields ... ok

**C2** - A notificação de permissão tem título com o nome da sessão, corpo com ferramenta e comando, e os botões "Aprovar", "Negar", "Sempre permitir" (RF-10, P1 Aprovar AC 2)
Proof: run unit | test render::tests::permission_has_session_tool_subject_and_three_buttons ... ok

**C3** - Comando com mais de 200 caracteres aparece como os 120 primeiros + "…" + os 79 últimos (RF-10, P1 Aprovar AC 3; substituída por AD-006)
Proof: run unit | test render::tests::permission_cuts_long_subject_to_120_head_ellipsis_79_tail ... ok

**C4** - Clique em "Aprovar" → daemon `{decision: allow}` e hook imprime `behavior: allow` (RF-14, P1 Aprovar AC 4)
Proof: run unit | test hook_prints_allow_after_approve_click ... ok

**C5** - Clique em "Negar" → `deny` com "Negado pelo usuário na notificação" no daemon e no stdout do hook (RF-14, P1 Aprovar AC 5)
Proof: run unit | test hook_prints_deny_with_reason_after_deny_click ... ok

**C6** - Sem clique até `timeout_secs` → `{decision: null}`, notificação fechada, hook sai 0 sem saída (RF-16, P1 Aprovar AC 6)
Proof: run unit | test timeout_yields_no_decision_and_closes_notification ... ok

**C7** - Daemon parado, conexão recusada, HTTP 500 ou JSON inválido → hook sai 0 sem saída em até 1 s (RF-08, RNF-01, P1 Aprovar AC 7)
Proof: run unit | test hook_exits_zero_silently_when_daemon_down_or_broken ... ok

**C8** - Falha no `Notify` → `{decision: null}` imediatamente (RNF-01, P1 Aprovar AC 8)
Proof: run unit | test notify_failure_returns_null_immediately ... ok

**C9** - Usuário fecha a notificação sem botão → `{decision: null}` imediatamente (P1 Aprovar AC 9)
Proof: run unit | test closing_notification_returns_null ... ok

**C10** - Nenhum caminho sem clique em "Aprovar"/"Sempre permitir" produz `allow` (timeout, fechada, desconexão, erro, shutdown, clique em outro pedido) (RNF-01, P1 Aprovar AC 10)
Proof: run unit | test no_allow_without_click_on_any_failure_path ... ok

**C11** - A notificação é mostrada em até 500 ms após o pedido chegar (RNF-02, P1 Aprovar AC 11)
Proof: run unit | test notification_shown_within_500ms ... ok

**C12** - Hook de `Stop`/`Notification` envia `POST /v1/event` e sai 0 em até 100 ms mesmo com o notifier lento (RF-07, RNF-02, P1 Terminou AC 1)
Proof: run unit | test hook_event_returns_within_100ms ... ok

**C13** - Padrão de config: porta 7777, timeout 120 s, TTL 60 min (RF-01, RF-16, P1 Aprovar AC 6 e P1 Daemon AC 1)
Proof: run unit | test config::tests::defaults_are_port_7777_timeout_120_ttl_60 ... ok

**C14** - `POST /v1/event` responde `202` antes de a notificação terminar (RF-07, P1 Terminou AC 2)
Proof: run unit | test event_responds_202_before_notifying ... ok

**C15** - Stop mostra nome da sessão, últimos 200 caracteres de `last_assistant_message` (ou do JSONL) e os botões "Abrir sessão"/"Dispensar" (RF-11, P1 Terminou AC 3)
Proof: run unit | test render::tests::stop_uses_last_200_chars_and_two_buttons ... ok

**C16** - Sem texto no campo nem no JSONL, o corpo é "Turno encerrado." (RF-11, P1 Terminou AC 4)
Proof: run unit | test render::tests::stop_without_text_uses_turno_encerrado ... ok

**C17** - `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog`, `agent_needs_input` mostram a mensagem e os 2 botões (RF-12, P1 Terminou AC 5)
Proof: run unit | test render::tests::waiting_notification_types_show_message_and_two_buttons ... ok

**C18** - Qualquer outro `notification_type`, incluindo `permission_prompt`, não gera notificação (P1 Terminou AC 6)
Proof: run unit | test render::tests::other_notification_types_produce_nothing ... ok

**C19** - Segundo evento de status da mesma sessão substitui a notificação visível (P1 Terminou AC 7)
Proof: run unit | test second_status_event_replaces_session_notification ... ok

**C20** - "Dispensar" fecha a notificação sem outro efeito (P1 Terminou AC 8)
Proof: run unit | test dismiss_closes_status_notification ... ok

**C21** - Sem daemon, hook de `Stop`/`Notification` sai 0 sem saída em até 100 ms (RF-08, P1 Terminou AC 9)
Proof: run unit | test hook_event_exits_zero_silently_when_daemon_down ... ok

**C22** - `install` grava `settings.json.sentinel-bak-AAAAMMDD-HHMMSS` idêntico ao original antes de alterar (RF-05, P1 Instalação AC 1)
Proof: run unit | test install_writes_timestamped_backup ... ok

**C23** - `install` adiciona `PermissionRequest`, `Notification`, `Stop` chamando `sentinel hook` e mantém todo o resto (fixture com hooks de rtk e Orca) (RF-05, P1 Instalação AC 2)
Proof: run unit | test install_adds_three_hooks_and_preserves_existing ... ok

**C24** - Entrada de `PermissionRequest` tem `timeout` = `timeout_secs` + 10 (RF-16, P1 Instalação AC 3)
Proof: run unit | test installer::settings::tests::permission_hook_timeout_is_timeout_plus_10 ... ok

**C25** - `install` duas vezes deixa uma entrada do Sentinel por evento (P1 Instalação AC 4)
Proof: run unit | test install_twice_keeps_one_entry_per_event ... ok

**C26** - `install` cria token de 32 bytes em arquivo `0600` quando não existe (RNF-03, P1 Instalação AC 5)
Proof: run unit | test install_creates_32_byte_token_with_mode_600 ... ok

**C27** - settings inválido → saída ≠0, mensagem, arquivo intocado (P1 Instalação AC 6)
Proof: run unit | test install_rejects_invalid_json_without_writing ... ok

**C28** - settings ausente → criado só com as entradas do Sentinel (P1 Instalação AC 7)
Proof: run unit | test install_creates_settings_when_missing ... ok

**C29** - `uninstall` remove só handlers cujo comando é `sentinel hook` (RF-09, P1 Instalação AC 8)
Proof: run unit | test uninstall_removes_only_sentinel_hooks ... ok

**C30** - install + uninstall deixa o JSON igual ao original, exceto regras de "Sempre permitir" (RNF-08, P1 Instalação AC 9)
Proof: run unit | test uninstall_restores_pre_install_json_except_allow_rules ... ok

**C31** - Versão do Claude < 2.1.326 ou não reconhecida → aviso e instala mesmo assim (RNF-09, P1 Instalação AC 10)
Proof: run unit | test install_warns_on_old_or_unknown_claude_version ... ok

**C32** - O binário release só liga bibliotecas base do sistema (libc, libm, libgcc_s, ld-linux) (RNF-07, P1 Instalação AC 11)
Proof: `dev/cargo build --release && ! ldd target/release/sentinel | grep -vE 'linux-vdso|libc\.so|libm\.so|libgcc_s|ld-linux|libpthread|libdl|librt'`

**C33** - `bind` escuta só em `127.0.0.1` na porta configurada (RF-01, RNF-03, P1 Daemon AC 1)
Proof: run unit | test bind_uses_loopback_and_configured_port ... ok

**C34** - Sem `Authorization: Bearer <token>` válido → `401`, sem estado e sem notificação, em todas as rotas (RNF-03, P1 Daemon AC 2)
Proof: run unit | test requests_without_valid_token_get_401_and_no_side_effects ... ok

**C35** - Porta ocupada → `sentinel daemon` sai ≠0 com mensagem que contém a porta (RNF-01, P1 Daemon AC 3)
Proof: run unit | test daemon_exits_nonzero_naming_busy_port ... ok

**C36** - Sessões guardam `session_id`, `cwd`, nome do projeto, último evento e pendentes (RF-03, P1 Daemon AC 4)
Proof: run unit | test daemon::state::tests::sessions_track_id_cwd_project_last_event_pending ... ok

**C37** - Pedidos simultâneos de sessões diferentes geram notificações separadas e cada hook recebe a sua decisão (RF-13, P1 Daemon AC 5)
Proof: run unit | test concurrent_requests_get_separate_notifications_and_own_decisions ... ok

**C38** - Clique, timeout, desconexão e erro fecham a notificação do pedido (RF-13, P1 Daemon AC 6)
Proof: run unit | test notification_closed_on_every_resolution_path ... ok

**C39** - Hook desconecta antes da decisão → pedido sai da fila e notificação fecha em até 1 s (P1 Daemon AC 7)
Proof: run unit | test hook_disconnect_removes_pending_and_closes_notification ... ok

**C40** - Segunda ação num pedido resolvido é ignorada (P1 Daemon AC 8)
Proof: run unit | test daemon::state::tests::second_resolution_is_ignored ... ok

**C41** - Todos os sockets do processo daemon são loopback (RNF-04, P1 Daemon AC 9)
Proof: run unit | test daemon_opens_only_loopback_sockets ... ok

**C42** - Daemon ocioso usa no máximo 30 MB de RSS (RNF-06, P1 Daemon AC 10)
Proof: run unit | test idle_daemon_rss_at_most_30_mb ... ok

**C43** - `GET /v1/health` com token válido responde `200` (P1 Daemon AC 11)
Proof: run unit | test health_returns_200_with_token ... ok

**C45** - "Sempre permitir" com sugestões → hook imprime `allow` e as regras sugeridas com `destination: userSettings` (RF-15, P2 Sempre permitir AC 1)
Proof: run unit | test hook_prints_allow_with_user_settings_rules_after_always_click ... ok

**C46** - "Sempre permitir" → daemon `{decision: allow, remember: "<regra>"}` (ex.: `Bash(npm run test:*)`) (RF-15, P2 Sempre permitir AC 2)
Proof: run unit | test always_click_returns_allow_with_remember_rule ... ok

**C47** - Sem `permission_suggestions`, só "Aprovar" e "Negar" (P2 Sempre permitir AC 3)
Proof: run unit | test render::tests::permission_without_suggestions_has_only_two_buttons ... ok

**C48** - Cada evento/resolução grava uma linha com `ts`, `session_id`, `event`, `tool`, `decision`, `source`, `latency_ms` (RF-04, P2 Log AC 1)
Proof: run unit | test log_line_has_required_fields_per_resolution ... ok

**C49** - Para `Write`/`Edit` o log tem o caminho e não tem `content`/`old_string`/`new_string` (RF-04, P2 Log AC 2)
Proof: run unit | test eventlog::tests::write_tool_logs_path_never_content ... ok

**C50** - Log não gravável não altera as decisões (P2 Log AC 3)
Proof: run unit | test log_write_failure_does_not_affect_decisions ... ok

**C52** - `install` grava `sentinel.service` com `ExecStart=<exe> daemon` e chama `systemctl --user enable --now sentinel.service` (RF-02, P2 Serviço AC 1)
Proof: run unit | test install_writes_and_enables_user_unit ... ok

**C53** - SIGTERM com pedido pendente → hook recebe sem decisão e o daemon sai (RF-02, P2 Serviço AC 2)
Proof: run unit | test sigterm_answers_pending_with_null_and_exits ... ok

**C54** - `uninstall` chama `systemctl --user disable --now sentinel.service` e apaga a unit (P2 Serviço AC 3)
Proof: run unit | test uninstall_disables_and_removes_unit ... ok

**C55** - JSON inválido no stdin → hook sai 0 sem saída (Edge Cases 1)
Proof: run unit | test hook_invalid_stdin_exits_zero_silently ... ok

**C56** - Token ausente ou ilegível → hook sai 0 sem saída (Edge Cases 2)
Proof: run unit | test hook_missing_token_exits_zero_silently ... ok

**C57** - Daemon cai com pedido pendente → hook em espera sai 0 sem decisão (Edge Cases 3)
Proof: run unit | test daemon_restart_releases_waiting_hook_without_decision ... ok

**C58** - Comando com `<`, `&`, quebras de linha aparece como texto puro (escapado) (Edge Cases 5)
Proof: run unit | test render::tests::subject_is_escaped_plain_text ... ok

**C59** - Duas sessões ativas com a mesma pasta → nome + 4 primeiros caracteres do `session_id` (Edge Cases 4)
Proof: run unit | test daemon::state::tests::duplicate_folder_names_get_session_id_suffix ... ok

**C60** - `sentinel status` lista sessões (nome, diretório, último evento, nº de pendentes) e pedidos (ferramenta, comando ≤ 200) (RF-18, P3 Status AC 1)
Proof: run unit | test status_lists_sessions_and_pending_requests ... ok

**C61** - Sem daemon, `sentinel status` imprime "daemon parado" e sai 1 (P3 Status AC 2)
Proof: run unit | test status_prints_daemon_parado_and_exits_1 ... ok

**C62** - Em sessão X11 com janela identificável, "Abrir sessão" ativa a janela do terminal da sessão (RF-17, P3 Abrir AC 1)
Proof: walk - numa sessão GNOME Xorg, clicar "Abrir sessão" numa notificação de Stop traz o terminal da sessão para frente

**C63** - Sem janela identificável ou em Wayland: clipboard + "Diretório copiado: <dir>" quando `wl-copy`/`xclip` existe; senão notificação "Sessão em <dir>" (RF-17, AD-003, P3 Abrir AC 2)
Proof: run unit | test focus::tests::fallback_copies_dir_or_shows_session_path ... ok

**C64** - No GNOME 46 Wayland, um pedido real do Claude Code mostra os 3 botões e "Negar" chega ao agente (RNF-05, cenários 1-2)
Proof: walk - `sentinel install`, `claude` numa pasta descartável pede `rm -rf build/`, a notificação mostra Aprovar/Negar/Sempre permitir e Negar faz o agente seguir outro caminho

**C65** - Sugestões sem nenhuma `addRules`/`allow` (ex.: só `setMode`) → só "Aprovar" e "Negar" (RF-19, P2 Sempre permitir AC 4)
Proof: run unit | test render::tests::permission_without_add_rules_suggestion_has_only_two_buttons ... ok

**C66** - `hooks: null` ou evento que não é lista → `install` sai ≠0 com mensagem e `settings.json` intocado (RF-20, Edge pós-verificação AC 1)
Proof: run unit | test install_rejects_non_object_hooks_without_writing ... ok

**C67** - `Notify` lento → `{decision: null}` em até `timeout_secs` + 1 s desde a chegada do pedido (RF-21, Edge pós-verificação AC 2)
Proof: run unit | test slow_notify_still_times_out_from_request_arrival ... ok

**C68** - SIGTERM com `Notify` pendente → pedido recebe `null` e o daemon sai em até 1 s (RF-22, Edge pós-verificação AC 3)
Proof: run unit | test shutdown_does_not_wait_for_slow_notify ... ok

**C69** - Um clique que chega antes de o daemon ligar a notificação ao pedido ainda decide esse pedido (e só ele) (RF-14, P1 Aprovar AC 4)
Proof: run unit | test daemon::state::tests::click_before_notif_id_is_linked_still_resolves ... ok

---

## Handoff

**Settled mid-build:** 2026-11-17 - sub-agentes: "Run each batch through a sub-agent" (4 lotes: Fases 1, 2, 3, 4). Toolchain: usuário perguntou "Can we use the docker to avoid install dependencies in my home directory?" → build e testes via `dev/cargo` em container. 2026-11-17 - `docs/`: "Commit docs/ (Recommended)". Walks GNOME (T2, C64, C62): "Later"
**Dispatched:** 2026-11-17 - batch worker 1 (Phase 1: T1, T3, T4, T5; T2 feito pelo orquestrador com o usuário, pois exige tela GNOME e sessão `claude` real) - HEAD 3db7ea8, branch `feat/notificador-mvp` - returned (T1 cc56a29, T3 49bf347, T4 cb613c9, T5 49cda88; rust:1.95-bookworm); 2026-11-17 - batch worker 2 (Phase 2: T6-T11) - HEAD 49cda88 - returned (T6 21e1be7 … T11 45ea077); 2026-11-17 - batch worker 3 (Phase 3: T12-T17) - HEAD 45ea077 - returned (T12 478f8b5 … T17 cf5cb53; dev image agora `sentinel-dev:1.95-dbus` com dbus-daemon privado nos testes); 2026-11-17 - batch worker 4 (Phase 4: T18-T23) - HEAD cf5cb53 - returned (T18 2e067d9 … T23 8e04539; 95 testes, C32 ok); 2026-11-17 - Verifier round 1 - HEAD bb852c8 (proofs 65/65) - returned FAIL, 6 findings; 2026-11-17 - fix pass (findings 1-6) - HEAD bb852c8 - returned (2f3371a … 7181d3e); round 2 check_proofs at 7181d3e: 69/69
**Open finding (Phase 3):** fechado por 2f3371a (C67, C68).
**Walked:** none

---

## Phase Execution Map

```
Ordem: Phase 1, Phase 2, Phase 3, Phase 4

Phase 1:  T1, T2, T3, T4, T5
Phase 2:  T6, T7, T8, T9, T10, T11
Phase 3:  T12, T13, T14, T15, T16, T17
Phase 4:  T18, T19, T20, T21, T22, T23
```

Execução estritamente sequencial. 23 tasks → 4 lotes de fases inteiras (5, 6, 6, 6).
