# Grok Build como agente Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/grok-build/design.md`
**Status**: Draft
**Approved**: o dono aprovou a spec no PR 113. Em 2027-01-01, à pergunta do Grok na 0.6.0 com a regra do modo compartilhado, respondeu - user: "Sim, pode seguir"
**Build**: `dev/cargo build --workspace --all-targets --locked; dev/cargo clippy --workspace --all-targets --locked -- -D warnings; dev/cargo fmt --all --check; sh dev/frozen-suite.sh`
**Run rust**: `dev/cargo test --workspace --all-targets --locked`

Antes da T1: os PRs 110 e 112 na `main`. `dev/cargo` compila em Docker; conferir o disco antes.

---

## Test Coverage Matrix

> Guidelines found: `README.md` (desenvolvimento com `dev/cargo`), `.github/workflows/ci.yml`, `dev/frozen-suite.sh`, AD-062.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Adaptador e tabela de agente | unit | Todo ramo; um contrato por versão | `src/agents/grok.rs`, `tests/fixtures/agents/grok/<v>/` | run rust |
| Daemon e hook | integration | Todo AC da sessão | `tests/agent_grok.rs` | run rust |
| Instalador, update, foco | integration | Caminho feliz, link, terceiro, falha | `tests/agent_install.rs`, `tests/update_cli.rs`, `src/focus.rs` | run rust |
| Widget | unit | Regras em `model.rs`/`agents.rs` | `widget/src/` | run rust |
| Site | unit | Paridade pt/en | `site/tests/unit/` | `npm --prefix site run test:unit` |
| Spike, README, medição | none | build gate | - | build gate only |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | task de unit | `dev/cargo test --workspace --all-targets --locked` |
| Full | task de integração | o Quick mais `sh dev/frozen-suite.sh` |
| Build | fim de fase, docs | a linha `Build` e o Quick |

---

## Execution Plan

### Phase 1: Spike

```
T1
```

### Phase 2: Sessão

Começa só com `Decisão: seguir`.

```
T2 → T3 → T4 → T5
```

### Phase 3: Instalação

```
T6 → T7 → T8
```

### Phase 4: Abrir e widget

```
T9 → T10 → T11
```

### Phase 5: Fechamento

```
T12 → T13 → T14
```

---

## Task Breakdown

### T1: Spike do Grok

**What**: Medir o Grok Build em contêiner isolado e escrever o marcador e a decisão.
**Where**: `.specs/features/grok-build/spike.md`
**Depends on**: None
**Reuses**: o método do `.specs/features/multiagente/spike.md`
**Requirement**: GRK-13, GRKNF-01

**Done when**:

- [x] `spike.md` responde às quatro perguntas do design e traz as linhas `Marcador:` e `Decisão:`
- [x] Fixtures reais e sanitizadas em `tests/fixtures/agents/grok/<versão>/`
- [x] Nenhum segredo, e-mail ou caminho do dono no diff

**Tests**: none
**Gate**: build

---

### T2: `Agent::Grok`

**What**: A variante e a tabela dela, o `--agent grok` do CLI e a troca do nome desconhecido nos testes (tabela do design).
**Where**: `src/agent.rs`
**Depends on**: None
**Requirement**: GRK-01, GRK-04

**Done when**:

- [x] Os testes da tabela "Frozen-suite" do design usam `outro-agente` ou `intruso`
- [x] Sufixo de nome repetido sai do fim do id para o Grok
- [x] Gate Full passa

**Tests**: unit
**Gate**: full
**Commit**: `feat(grok): add the observe-only Grok agent`

---

### T3: Tradutor do Grok

**What**: `translate` com a tabela do design e os contratos por versão.
**Where**: `src/agents/grok.rs`
**Depends on**: T2
**Reuses**: `src/agents/cursor.rs`
**Requirement**: GRK-02, GRK-08, GRK-10

**Done when**:

- [x] Todas as linhas da tabela têm teste sobre fixture real
- [x] Gate Quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(grok): translate the native hook payload`

---

### T4: `sentinel hook --agent grok`

**What**: O encaminhador e a saída cedo do hook do Cursor sob `GROK_HOOK_EVENT`.
**Where**: `src/hook/grok.rs`
**Depends on**: T3
**Reuses**: `src/hook/cursor.rs`
**Requirement**: GRK-09, GRK-11

**Done when**:

- [x] Saída vazia e código 0 com daemon vivo, fora do ar e payload ruim
- [x] O hook do Claude segue ignorando o payload nativo
- [x] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(grok): forward turn events from the Grok hook`

---

### T5: Regra de fim de turno

**What**: Dedup por `promptId` e encerramento do turno substituído.
**Where**: `src/daemon/state.rs`
**Depends on**: T4
**Reuses**: `turn_ended`, `end_turn`
**Requirement**: GRK-03

**Done when**:

- [x] Stop + StopCancelled do mesmo id notifica uma vez; relato atrasado não tira de `Rodando`; sem id notifica
- [x] Com `2.0.31/sequence-send-now.json`, o `UserPromptSubmit` novo encerra o turno anterior, que não tem relato de fim
- [x] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(grok): end each turn once by promptId`

---

### T6: Instalador do Grok

**What**: `install` e `uninstall` do `sentinel.json`.
**Where**: `src/installer/agents/grok.rs`
**Depends on**: None
**Reuses**: `src/installer/agents/opencode.rs`
**Requirement**: GRK-07

**Done when**:

- [x] Testes com `orca-status.json`, link válido e quebrado, arquivo de terceiro e `GROK_HOME`
- [x] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(grok): install native hooks in their own file`

---

### T7: Detecção e escolha

**What**: Detectar Grok e Cursor antigo separados, integrar no `install` e tirar o aviso de não suportado.
**Where**: `src/installer/agents/mod.rs`
**Depends on**: T6
**Reuses**: `grok_present`, `cursor_paths` (PR 112)
**Requirement**: GRK-06, GRK-12

**Done when**:

- [x] Matriz testada: só Grok; Grok e Cursor antigo; só Cursor; outro programa `grok`; `--agent` e `--skip-agent`
- [x] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(grok): detect Grok apart from the legacy Cursor`

---

### T8: Volta de versão

**What**: `grok::uninstall` para destinos abaixo de `FIRST_WITH_GROK`.
**Where**: `src/update/mod.rs`
**Depends on**: T7
**Reuses**: `remove_old_agent_integrations` (PR 112)
**Requirement**: GRK-07

**Done when**:

- [x] Downgrade remove só o arquivo do Sentinel; falha na remoção não troca o binário
- [x] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(update): remove the Grok hooks when rolling back`

---

### T9: Marcador de processo

**What**: A regra `Marcador` do spike em `Agent` e `procinfo`, com pid, starttime e origem no hook.
**Where**: `src/procinfo.rs`
**Depends on**: None
**Requirement**: GRK-05

**Done when**:

- [ ] `/proc` falso: acha o Grok e não toma outro programa por ele
- [ ] Ancestral com `agent leader` nos argumentos, com qualquer nome de executável: sem `agent_pid` e sem origem
- [ ] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(grok): identify the Grok process`

---

### T10: `Abrir`

**What**: Retomada do Grok e programa do Cursor antigo resolvido pela pasta `versions`.
**Where**: `src/focus.rs`
**Depends on**: T9
**Requirement**: GRK-05

**Done when**:

- [ ] Grok morto retoma com `grok --resume`; Cursor usa o launcher antigo; sem ele e com Grok, só o aviso
- [ ] Grok sem `agent_pid` e sem origem: worktree do Orca pelo `cwd`; sem ele, aviso com a pasta e o comando, sem terminal e sem ler ambiente
- [ ] Gate Full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(grok): resume Grok and keep the legacy Cursor launcher`

---

### T11: Rótulo e símbolo

**What**: `grok` com o hexágono, o nome `Grok` e a dica `Grok Build`.
**Where**: `widget/src/agents.rs`
**Depends on**: T10
**Reuses**: `Symbol::Outro`
**Requirement**: GRK-01, GRK-04

**Done when**:

- [ ] Testes de símbolo, nome acessível, dica e contadores
- [ ] Gate Quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): show Grok with the neutral symbol`

---

### T12: Memória com quatro agentes

**What**: Medir como em `dev/perf/`, com dez sessões de quatro agentes.
**Where**: `.specs/features/grok-build/measurements.md`
**Depends on**: None
**Requirement**: GRKNF-03

**Done when**:

- [ ] Mediana de 5 rodadas registrada e comparada com 25 MB e 80 MB; se estourar, volta ao dono

**Tests**: none
**Gate**: build

---

### T13: README

**What**: O Grok como agente só de observação.
**Where**: `README.md`
**Depends on**: T12
**Requirement**: GRKNF-04

**Done when**:

- [ ] Arquivo de hooks, pasta confiável, `--skip-agent grok` e volta de versão escritos

**Tests**: none
**Gate**: build

---

### T14: FAQ da página

**What**: Listar o Grok Build no FAQ pt e en, no release que o publica.
**Where**: `site/src/content/`
**Depends on**: T13
**Requirement**: GRK-12

**Done when**:

- [ ] `faq.md` nos dois idiomas, sem logotipo e sem data futura; `npm --prefix site run test:unit` passa
- [ ] O PR desta task só entra junto da release, com o OK do dono
- [ ] Release: baixar `FIRST_WITH_GROK` (`src/update/mod.rs`) de `0.7.0` para `0.6.0` se o Grok sai na `0.6.0`

**Tests**: unit
**Gate**: build

---

## Checks

Cada linha `run rust` é o nome do teste que a task escreve.

**C1** - `spike.md` traz processo e cadeia de pais nas três rotas (GRK-13, Spike AC 1)
Proof: walk - tabela de processos do `spike.md`

**C2** - `spike.md` traz os payloads reais e há fixtures por versão (GRK-13, Spike AC 2)
Proof: `ls tests/fixtures/agents/grok/*/StopCancelled.json`

**C3** - `spike.md` registra os hooks importados e a pasta sem confiança (GRK-13, Spike AC 3)
Proof: walk - seção de hooks importados do `spike.md`

**C4** - O registro do spike mostra rede só em `127.0.0.1` e `HOME` e `GROK_HOME` temporários (GRKNF-01, Spike AC 4)
Proof: walk - seção "Como foi medido"

**C5** - Nenhum segredo, e-mail ou home do dono no spike (GRKNF-01, Spike AC 5)
Proof: `sh -c '! grep -rE "/home/[a-z]|@[a-z]+\.com|sk-[A-Za-z0-9]{8}" .specs/features/grok-build/spike.md tests/fixtures/agents/grok'`

**C6** - Uma linha `Marcador:` e uma `Decisão:` (GRK-13, Spike AC 6)
Proof: `sh -c 'test "$(grep -cE "^(Marcador: |Decisão: (seguir|voltar ao dono)$)" .specs/features/grok-build/spike.md)" = 2'`

**C7** - As tasks seguintes só começam com `Decisão: seguir` (GRK-13, Spike AC 7)
Proof: `grep -qx "Decisão: seguir" .specs/features/grok-build/spike.md`

**C8** - `grok` é agente próprio com rótulo `Grok` (GRK-01, Sessão AC 1)
Proof: run rust | grok_has_its_own_wire_and_label ... ok

**C9** - O prompt leva a `Rodando` com `cwd` ou `workspaceRoot` (GRK-02, Sessão AC 2)
Proof: run rust | grok_prompt_starts_the_turn ... ok

**C10** - `Stop` de `end_turn`, `StopFailure` e `StopCancelled` terminam (GRK-02, Sessão AC 3)
Proof: run rust | grok_three_ends_are_stop ... ok

**C11** - `Stop` com outro `reason` é ignorado (GRK-02, Sessão AC 4)
Proof: run rust | grok_session_end_stop_is_ignored ... ok

**C12** - Evento de subagente é ignorado (GRK-02, Sessão AC 5)
Proof: run rust | grok_subagent_events_are_ignored ... ok

**C13** - Fim repetido do mesmo `promptId` é ignorado (GRK-03, Sessão AC 6)
Proof: run rust | grok_repeated_end_is_ignored ... ok

**C14** - Sem `promptId` notifica (GRK-03, Sessão AC 7)
Proof: run rust | grok_end_without_prompt_id_notifies ... ok

**C15** - No máximo 8 ids por sessão (GRK-03, Sessão AC 8)
Proof: run rust | grok_ended_turns_are_bounded ... ok

**C16** - Fim atrasado do turno anterior não tira de `Rodando` (GRK-03, Sessão AC 9)
Proof: run rust | grok_late_end_of_a_replaced_turn_keeps_running ... ok

**C17** - Resumo limpo, sem `NO_REPLY` (GRK-10, Sessão AC 10)
Proof: run rust | grok_summary_is_clean ... ok

**C18** - Sem texto: `Turno encerrado.` e cartão sem resumo (GRK-10, Sessão AC 11)
Proof: run rust | grok_end_without_text_notifies_turn_ended ... ok

**C19** - Nem `prompt` nem `transcript_path` saem do hook (GRKNF-01, Sessão AC 12)
Proof: run rust | grok_body_carries_no_prompt_or_transcript ... ok

**C20** - Nunca pede permissão, espera ou conta no âmbar (GRK-04, Sessão AC 13)
Proof: run rust | grok_never_waits_or_counts_amber ... ok

**C21** - Linha de observação, sem botões, com o motivo do Grok (GRK-04, Sessão AC 14)
Proof: run rust | grok_card_is_observe_only ... ok

**C22** - Hexágono, nome acessível `Grok`, dica `Grok Build` (GRK-01, Sessão AC 15)
Proof: run rust | grok_shows_the_neutral_symbol ... ok

**C23** - O hook do Grok sai 0 e mudo em todo caso (GRK-09, Sessão AC 16)
Proof: run rust | grok_hook_is_silent_and_succeeds ... ok

**C24** - Formato desconhecido vira aviso sem cartão (GRK-08, Sessão AC 17)
Proof: run rust | grok_unknown_shape_is_an_integration_notice ... ok

**C25** - O hook do Claude ignora o payload do Grok (GRK-11, Sessão AC 18)
Proof: run rust | claude_hook_ignores_grok_native_payloads_silently ... ok

**C26** - O hook do Cursor não envia sob `GROK_HOOK_EVENT` (GRK-11, Sessão AC 19)
Proof: run rust | cursor_hook_is_silent_inside_grok ... ok

**C27** - Sufixo do fim do id (GRK-01, Sessão AC 20)
Proof: run rust | grok_duplicate_names_use_the_id_tail ... ok

**C28** - Só `sentinel.json`, quatro eventos, `|| true`, timeout 5 (GRK-07, Instalar AC 1)
Proof: run rust | grok_install_writes_only_its_file ... ok

**C29** - `GROK_HOME` respeitado e registrado (GRK-07, Instalar AC 2)
Proof: run rust | grok_install_honours_grok_home ... ok

**C30** - Terceiros e `hooks.json` intactos (GRK-07, Instalar AC 3)
Proof: run rust | grok_install_keeps_third_party_files ... ok

**C31** - Link nunca é seguido, trocado nem removido (GRK-07, Instalar AC 4)
Proof: run rust | grok_symlink_is_never_touched ... ok

**C32** - Arquivo de terceiro com o mesmo nome é preservado (GRK-07, Instalar AC 5)
Proof: run rust | grok_foreign_file_is_backed_up_and_kept ... ok

**C33** - Segundo `install` não muda nada (GRK-06, Instalar AC 6)
Proof: run rust | grok_install_is_idempotent ... ok

**C34** - Integra sem perguntar e avisa da pasta confiável (GRK-06, Instalar AC 7)
Proof: run rust | grok_detected_is_integrated_and_reported ... ok

**C35** - Outro programa `grok` não é detectado (GRK-06, Instalar AC 8)
Proof: run rust | grok_detection_ignores_other_programs ... ok

**C36** - Cursor antigo detectado ao lado do Grok (GRK-06, Instalar AC 9)
Proof: run rust | legacy_cursor_is_detected_beside_grok ... ok

**C37** - `--agent grok` integra sem detecção (GRK-06, Instalar AC 10)
Proof: run rust | agent_grok_flag_integrates_undetected ... ok

**C38** - `--skip-agent grok` remove só o do Grok (GRK-06, Instalar AC 11)
Proof: run rust | skip_agent_grok_removes_only_grok ... ok

**C39** - Sem o aviso de não suportado (GRK-12, Instalar AC 12)
Proof: run rust | grok_is_not_reported_as_unsupported ... ok

**C40** - `uninstall` remove só o do Sentinel (GRK-07, Instalar AC 13)
Proof: run rust | grok_uninstall_removes_only_ours ... ok

**C41** - Downgrade remove antes do `install` antigo (GRK-07, Instalar AC 14)
Proof: run rust | downgrade_removes_grok_hooks ... ok

**C42** - Falha na remoção cancela o downgrade (GRK-07, Instalar AC 15)
Proof: run rust | downgrade_aborts_when_grok_cleanup_fails ... ok

**C43** - Com marcador: pid, starttime e origem (GRK-05, Abrir AC 1)
Proof: run rust | grok_hook_sends_process_and_origin ... ok

**C44** - Sem processo: evento sem pid e sem origem (GRK-05, Abrir AC 2)
Proof: run rust | grok_hook_without_process_sends_no_pid ... ok

**C45** - Grok morto retoma com `grok --resume` (GRK-05, Abrir AC 3)
Proof: run rust | resume_uses_grok_resume ... ok

**C46** - Origem Orca segue a AD-048 (GRK-05, Abrir AC 4)
Proof: run rust | grok_orca_origin_opens_in_orca ... ok

**C47** - Cursor retoma pelo launcher antigo (GRK-05, Abrir AC 5)
Proof: run rust | cursor_resume_uses_the_legacy_launcher ... ok

**C48** - Sem launcher antigo e com Grok: só o aviso (GRK-05, Abrir AC 6)
Proof: run rust | cursor_resume_never_runs_grok ... ok

**C49** - Memória dentro da AD-032 com quatro agentes (GRKNF-03, Memória AC 1)
Proof: walk - tabela e mediana do `measurements.md`

**C50** - README descreve o Grok (GRKNF-04, Memória AC 2)
Proof: `grep -q -- "--skip-agent grok" README.md`

**C51** - FAQ pt e en listam o Grok (GRK-12, Memória AC 3)
Proof: `sh -c 'grep -q "Grok Build" site/src/content/pt/faq.md && grep -q "Grok Build" site/src/content/en/faq.md'`

**C52** - Líder compartilhado: sem `agent_pid` e sem origem, com qualquer nome de executável (GRK-05, Abrir AC 7)
Proof: run rust | grok_shared_leader_sends_no_pid_or_origin ... ok

**C53** - Sem pid e sem origem: worktree pelo `cwd`; sem ele, pasta e comando (GRK-05, Abrir AC 8)
Proof: run rust | grok_without_pid_opens_by_cwd_or_shows_the_command ... ok

**C54** - No "send now", o prompt novo encerra o turno anterior (GRK-03, Sessão AC 9)
Proof: run rust | grok_send_now_replaces_the_open_turn ... ok

---

## Handoff

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5

Phase 1:  T1
Phase 2:  T2 → T3 → T4 → T5
Phase 3:  T6 → T7 → T8
Phase 4:  T9 → T10 → T11
Phase 5:  T12 → T13 → T14
```
