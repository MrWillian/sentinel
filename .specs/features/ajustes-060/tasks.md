# Ajustes menores da 0.6.0 Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/ajustes-060/design.md`
**Status**: Approved
**Approved**: 2027-01-01 - user: "Aprovo; você mergeia depois da tag"
**Build**: `dev/cargo build --workspace --all-targets --locked; dev/cargo clippy --workspace --all-targets --locked -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets --locked`
**Run janela**: `sh dev/window-tests.sh`

Implementação prevista: Dev Pleno.

## Divisão em PRs

| PR | Tarefas | Quando |
| -- | ------- | ------ |
| A | T1 | PR pequeno próprio, o primeiro depois da tag e antes do código de `widget-uso-060`; não depende do PR do widget |
| B | T2 a T6 (testes) | Depois de A |
| C | T7 a T11 e T20 (configuração) | Depois de B |
| D | T12 a T19 | Depois que o código de `widget-uso-060` entrar na `main` |

---

## Test Coverage Matrix

> Gerada do código e do CI (`README.md`, seção Development, e `.github/workflows/`). Testes de janela são `#[ignore]` e rodam só sob Xvfb.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Daemon, hooks, render, config, plugin | unit | Um teste por critério e por borda | `src/**`, `tests/**` | run unit |
| Janela do widget e script de janela | integration | Um teste de janela por critério | `widget/src/**`, `dev/window-tests.sh` | run janela |
| Documentação e medições | none | Só o build | `README.md`, `.specs/**` | - |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com teste de unidade num módulo | run unit |
| Full | Tasks de janela | run unit e run janela |
| Build | Fim de tarefa de produto ou de teste congelado | Build, run unit e `sh dev/frozen-suite.sh` |

---

## Execution Plan

### Phase 1: Testes

```
T1
T2 → T3
T3 → T4
T2 → T6
T4 → T6
T5 → T6
```

### Phase 2: Configuração

```
T20
T7 → T8
T20 → T8
T7 → T9
T7 → T10
T7 → T11
T7 → T12
```

### Phase 3: Aviso

```
T13
```

### Phase 4: Pedido de aprovação

```
T14 → T15
T15 → T16
T16 → T17
T17 → T18
```

### Phase 5: Registro

```
T4 → T19
T8 → T19
T9 → T19
T10 → T19
T11 → T19
T12 → T19
T20 → T19
T13 → T19
T14 → T19
T18 → T19
```

---

## Task Breakdown

### T1: Separar os testes de janela por processo

**What**: Script que roda os testes de janela sem `x11::tests` e depois cada teste de `x11::tests` em processo próprio, sob Xvfb
**Where**: `dev/window-tests.sh`
**Depends on**: None
**Requirement**: AJM-16

**Done when**:

- [x] Vai num PR próprio (A), o primeiro depois da tag e antes do código de `widget-uso-060`
- [x] A falha com todos juntos foi reproduzida e a mensagem registrada no PR
- [x] C27 e C28 passam
- [x] 20 rodadas seguidas sem falha

**Tests**: integration
**Gate**: full

### T2: Repetir o bind no teste do servidor

**What**: Tentar outra porta quando a liberada foi tomada, com a exceção na suíte congelada
**Where**: `tests/server_api.rs`
**Depends on**: None
**Requirement**: AJM-17

**Done when**:

- [ ] C29 passa
- [ ] A exceção fica restrita à função e às linhas trocadas, com teste de aceitação e de recusa (decisão do Tech Lead)

**Tests**: unit
**Gate**: build

### T3: Repetir o bind no teste do stream

**What**: Mesma regra no teste de loopback do stream, com a exceção na suíte congelada
**Where**: `tests/widget_stream.rs`
**Depends on**: T2
**Requirement**: AJM-17

**Done when**:

- [ ] C30 passa
- [ ] A exceção fica restrita à função e às linhas trocadas, com teste de aceitação e de recusa (decisão do Tech Lead)

**Tests**: unit
**Gate**: build

### T4: Tirar a corrida da porta solta no teste do hook

**What**: A asserção final deixa de depender de a porta continuar livre, com a exceção na suíte congelada
**Where**: `tests/hook_cli.rs`
**Depends on**: T3
**Requirement**: AJM-17

**Done when**:

- [ ] C31 passa
- [ ] A exceção fica restrita à função e às linhas trocadas, com teste de aceitação e de recusa (decisão do Tech Lead)

**Tests**: unit
**Gate**: build

### T5: Prazos maiores só nos testes de unidade do hook

**What**: `HEALTH_TIMEOUT` e `EVENT_TIMEOUT` ganham valor próprio em `cfg(test)`; o binário não muda
**Where**: `src/hook.rs`
**Depends on**: None
**Requirement**: AJM-18

**Done when**:

- [ ] C32 passa
- [ ] Com `--cpus 0.2`, 20 rodadas de `hook::tests` sem falha; antes, a falha reproduzida

**Tests**: unit
**Gate**: build

### T6: Medir as falhas sem causa conhecida

**What**: Rodar cada teste listado no design como sem causa, além de `update_installed_newer_than_latest_does_nothing` e `plugin_connection_lost_closes_the_pending`, isolado, na suíte e sob carga, e registrar
**Where**: `.specs/features/ajustes-060/flakes.md`
**Depends on**: T2, T4, T5
**Requirement**: AJM-19

**Done when**:

- [ ] Cada teste tem rodadas, falhas e causa ou a falta dela
- [ ] Um teste com causa confirmada vira tarefa nova, mostrada ao Tech Lead

**Tests**: none
**Gate**: build

### T7: Ler o config.json com motivo do erro

**What**: `Config::try_load` lê para `serde_json::Value`, valida campo a campo e classifica ausente, válido e inválido, com a tabela de casos compartilhada
**Where**: `src/config.rs`
**Depends on**: None
**Requirement**: AJM-15

**Done when**:

- [ ] Cada caso de inválido da spec tem teste
- [ ] C25 passa
- [ ] `Config::load` mantém a assinatura e dá os mesmos valores que `try_load` num arquivo válido

**Tests**: unit
**Gate**: quick

### T8: Daemon recusa config inválido

**What**: O daemon escreve a mensagem e sai com o código 78 antes de abrir a porta
**Where**: `src/daemon/mod.rs`
**Depends on**: T7, T20
**Requirement**: AJM-09

**Done when**:

- [ ] C19 passa
- [ ] C37 e C39 passam
- [ ] Medido e escrito no PR: com o arquivo inválido o serviço não reinicia; depois de corrigido, `systemctl --user restart` sobe normalmente

**Tests**: unit
**Gate**: build

### T9: Hooks e status com config inválido

**What**: Hooks calam e `status` escreve a mensagem
**Where**: `src/main.rs`
**Depends on**: T7
**Requirement**: AJM-10, AJM-11

**Done when**:

- [ ] C20 e C21 passam

**Tests**: unit
**Gate**: build

### T10: Plugin do opencode com config inválido

**What**: `endpoint()` aplica a mesma regra e não conecta
**Where**: `src/installer/agents/opencode_plugin.js`
**Depends on**: T7
**Requirement**: AJM-12, AJM-15

**Done when**:

- [ ] C22 e C26 passam

**Tests**: unit
**Gate**: build

### T11: Aviso no install

**What**: `install` avisa e conclui
**Where**: `src/installer/mod.rs`
**Depends on**: T7
**Requirement**: AJM-13

**Done when**:

- [ ] C23 passa
- [ ] `sentinel update` com config inválido conclui

**Tests**: unit
**Gate**: build

### T12: Widget com config inválido

**What**: O widget mostra o estado e não conecta. Depende do widget-uso-060 na `main`
**Where**: `widget/src/ui.rs`
**Depends on**: T7
**Requirement**: AJM-14

**Done when**:

- [ ] C24 tem teste de janela

**Tests**: integration
**Gate**: full

### T13: Nome do agente no aviso do Abrir

**What**: Os dois textos usam o rótulo do agente da sessão
**Where**: `src/focus/orca.rs`
**Depends on**: None
**Requirement**: AJM-02

**Done when**:

- [ ] C6 a C8 passam
- [ ] Os testes antigos de `focus` não mudam

**Tests**: unit
**Gate**: build

### T14: Limites no assunto do Write e do Edit

**What**: O assunto mostrado segue 200 e 4.000. Depende do widget-uso-060 na `main`
**Where**: `src/render.rs`
**Depends on**: None
**Requirement**: AJM-01

**Done when**:

- [ ] C1 a C5 e C36 passam

**Tests**: unit
**Gate**: build

### T15: Linha da pasta de busca

**What**: Linha de Grep e Glob, na função única das linhas novas, contada nos limites
**Where**: `src/render.rs`
**Depends on**: T14
**Requirement**: AJM-03, AJM-07, AJM-08

**Done when**:

- [ ] C9 e C16 a C18 passam
- [ ] C15 e C35 passam

**Tests**: unit
**Gate**: build

### T16: Linha do replace_all

**What**: Linha do Edit, com a exceção de `edit_replace_all_not_shown` na suíte congelada
**Where**: `src/render.rs`
**Depends on**: T15
**Requirement**: AJM-04

**Done when**:

- [ ] C10 e C11 passam
- [ ] A exceção fica restrita à função e às linhas trocadas, com teste de aceitação e de recusa

**Tests**: unit
**Gate**: build

### T17: Linha do prompt do WebFetch

**What**: Linha `Instrução:`
**Where**: `src/render.rs`
**Depends on**: T16
**Requirement**: AJM-05

**Done when**:

- [ ] C12 passa

**Tests**: unit
**Gate**: build

### T18: Linha do trecho do Read

**What**: Linha `Trecho:` nos três formatos
**Where**: `src/render.rs`
**Depends on**: T17
**Requirement**: AJM-06

**Done when**:

- [ ] C13, C14 e C34 passam

**Tests**: unit
**Gate**: build

### T19: Registrar a decisão

**What**: AD nova com o que a spec aprovada fixa e a decisão do Tech Lead sobre a exceção na suíte congelada, dizendo o que muda na AD-009 e na AD-072; atualizar a ABR-45
**Where**: `.specs/STATE.md`
**Depends on**: T4, T8, T9, T10, T11, T12, T13, T14, T18, T20
**Requirement**: AJM-01, AJM-04

**Done when**:

- [ ] A AD cita o `config.json` inválido, as linhas novas nos limites, os textos e o `replace_all`
- [ ] `README.md` cita o comportamento do config inválido

**Tests**: none
**Gate**: build

### T20: Não reiniciar o daemon com config inválido

**What**: A unidade ganha `RestartPreventExitStatus=78`
**Where**: `src/installer/systemd.rs`
**Depends on**: None
**Requirement**: AJM-09

**Done when**:

- [ ] C38 passa
- [ ] `Restart=on-failure` continua

**Tests**: unit
**Gate**: build

---

## Checks

**C1** - Assunto de 201 a 4.000 aparece inteiro no widget (AJM-01, AC 1)
Proof: run unit | test render::tests::long_write_path_is_whole_in_the_widget ... ok

**C2** - Assunto acima de 200: notificação só nega (AJM-01, AC 2)
Proof: run unit | test render::tests::long_write_path_notification_only_denies ... ok

**C3** - Assunto acima de 4.000: POST só aceita Negar (AJM-01, AC 3)
Proof: run unit | test huge_write_path_is_terminal_only ... ok

**C4** - Assunto acima de 4.000 mostra corte, novo conteúdo e linha do terminal (AJM-01, AC 4)
Proof: run unit | test render::tests::huge_write_path_keeps_the_content_line ... ok

**C5** - Assunto curto com conteúdo longo mantém os botões (AJM-01, AC 5)
Proof: run unit | test render::tests::short_path_with_long_content_keeps_buttons ... ok

**C6** - Aviso de processo vivo usa o rótulo do agente (Cursor) (AJM-02, AC 1)
Proof: run unit | test focus::tests::a_live_cursor_notice_names_the_cursor ... ok

**C7** - Aviso de processo desconhecido usa o rótulo do agente (Cursor) (AJM-02, AC 2)
Proof: run unit | test focus::tests::an_unknown_cursor_notice_names_the_cursor ... ok

**C8** - Avisos do Claude não mudam (AJM-02, AC 3)
Proof: run unit | test focus::tests::a_session_without_a_known_claude_only_shows_the_notice ... ok

**C9** - Grep e Glob mostram a pasta da busca (AJM-03, AC 1)
Proof: run unit | test render::tests::search_path_is_shown ... ok

**C10** - Edit com replace_all mostra a linha (AJM-04, AC 2)
Proof: run unit | test render::tests::replace_all_is_shown ... ok

**C11** - Edit sem replace_all fica como hoje (AJM-04, AC 3)
Proof: run unit | test render::tests::absent_replace_all_adds_nothing ... ok

**C12** - WebFetch mostra a instrução (AJM-05, AC 4)
Proof: run unit | test render::tests::webfetch_prompt_is_shown ... ok

**C13** - Read com offset e limit mostra o trecho (AJM-06, AC 5)
Proof: run unit | test render::tests::read_range_with_offset_and_limit ... ok

**C14** - Read só com offset mostra o formato próprio (AJM-06, AC 6)
Proof: run unit | test render::tests::read_range_with_offset_only ... ok

**C15** - Tipo inesperado aparece em JSON e as linhas são escapadas (AJM-07, AC 8)
Proof: run unit | test render::tests::new_lines_show_unexpected_values_escaped ... ok

**C16** - Acima de 200 somados a notificação só nega e corta cada parte (AJM-08, AC 10)
Proof: run unit | test render::tests::new_lines_count_for_the_notification ... ok

**C17** - Entre 201 e 4.000 o widget mostra tudo (AJM-08, AC 11)
Proof: run unit | test render::tests::new_lines_are_whole_in_the_widget ... ok

**C18** - Acima de 4.000 só Negar (AJM-08, AC 12)
Proof: run unit | test render::tests::new_lines_over_the_terminal_limit ... ok

**C19** - Daemon sai com a mensagem sem abrir porta (AJM-09, AC 1)
Proof: run unit | test daemon_refuses_an_invalid_config ... ok

**C20** - Hooks calam sem conectar (AJM-10, AC 2)
Proof: run unit | test hooks_are_silent_with_an_invalid_config ... ok

**C21** - Status escreve a mensagem e sai com 1 (AJM-11, AC 3)
Proof: run unit | test status_reports_an_invalid_config ... ok

**C22** - Plugin não conecta (AJM-12, AC 4)
Proof: run unit | test plugin_does_not_connect_with_an_invalid_config ... ok

**C23** - Install avisa e conclui (AJM-13, AC 5)
Proof: run unit | test install_warns_about_an_invalid_config ... ok

**C24** - Widget mostra config inválido (AJM-14, AC 6)
Proof: run janela | test ui::tests::an_invalid_config_is_shown ... ok

**C25** - Rust classifica a tabela de casos e lê os mesmos valores (AJM-15, AC 7)
Proof: run unit | test config::tests::the_case_table_is_classified ... ok

**C26** - Plugin classifica a mesma tabela e lê os mesmos valores (AJM-15, AC 7)
Proof: run unit | test plugin_classifies_the_config_case_table ... ok

**C27** - O script roda cada teste de x11 em processo próprio (AJM-16, AC 1)
Proof: `sh dev/window-tests.sh`

**C28** - O script falha quando um processo falha (AJM-16, AC 2)
Proof: walk - com uma asserção quebrada de propósito, o script sai com código diferente de 0

**C29** - O bind do teste do servidor repete quando a porta é tomada (AJM-17, AC 3)
Proof: run unit | test bind_retries_when_the_port_is_taken ... ok

**C30** - O bind do teste do stream repete quando a porta é tomada (AJM-17, AC 3)
Proof: run unit | test stream_bind_retries_when_the_port_is_taken ... ok

**C31** - O teste da porta reservada não depende de a porta continuar livre (AJM-17, AC 3)
Proof: run unit | test the_port_stays_reserved_until_the_hook_is_spawned ... ok

**C32** - Testes do hook passam com prazo de teste (AJM-18, AC 4)
Proof: run unit | test hook::tests::the_body_carries_the_claude_pid_and_starttime_from_the_chain ... ok

**C33** - As medições estão registradas (AJM-19, AC 5)
Proof: walk - flakes.md tem rodadas, falhas e causa por teste, incluídos `update_installed_newer_than_latest_does_nothing` e `plugin_connection_lost_closes_the_pending`

**C34** - Read só com limit mostra `primeiras <limit> linhas` (AJM-06, AC 7)
Proof: run unit | test render::tests::read_range_with_limit_only ... ok

**C35** - As linhas novas têm os escapes do assunto no widget e na notificação (AJM-07, AC 9)
Proof: run unit | test render::tests::new_lines_are_escaped_like_the_subject ... ok

**C36** - Um Write cujo assunto não é o caminho segue os mesmos limites (AJM-01, AC 1)
Proof: run unit | test render::tests::write_subject_that_is_not_a_path_follows_the_limits ... ok

**C37** - O daemon sai com o código 78 no config inválido (AJM-09, AC 8)
Proof: run unit | test daemon_exits_78_on_an_invalid_config ... ok

**C38** - A unidade declara `RestartPreventExitStatus=78` e mantém `Restart=on-failure` (AJM-09, AC 9)
Proof: run unit | test installer::systemd::tests::the_unit_does_not_restart_on_exit_78 ... ok

**C39** - Depois de corrigir o arquivo, o restart sobe o daemon (AJM-09, AC 10)
Proof: walk - com o arquivo corrigido, `systemctl --user restart` deixa o serviço ativo

---

## Handoff

**Settled mid-build:** none
**Dispatched:** none
**Walked:** C28 (T1): asserção quebrada num teste de `x11::tests` e noutro de `view::tests`; o script saiu com 1 nos dois casos
