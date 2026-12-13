# Widget leve como padrão Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: none - a mudança cabe em três pontos (config, preparação do ambiente, linha de log); a abordagem está em cada tarefa
**Status**: Approved
**Approved**: 2026-12-06 - user: "Tasks do widget leve aprovadas como estão." (Tech Lead, decisão delegada pelo dono)
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: none - strong defaults applied; estilo de `src/config.rs`, `widget/src/persist.rs` e `widget/src/model.rs` (`#[cfg(test)]`).

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Config (`src/config.rs`) | unit | Chave presente, ausente, inválida | `src/config.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Plano do ambiente (`widget/src/env.rs`, puro) | unit | 1:1 com LEVE-01, 02, 04, 05, 06, 20, 22, 23 | `widget/src/env.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Linha do renderer (`widget/src/env.rs`, puro) | unit | LEVE-08, 09 | `widget/src/env.rs` | `dev/cargo test --workspace --all-targets` |
| `main.rs` / `ui.rs` (ordem e ligação) | unit | Ordem da preparação (LEVE-03) | `widget/src/main.rs`, `widget/src/env.rs` | `dev/cargo test --workspace --all-targets` |
| Medidas, capturas, docs | none | Walk no desktop do dono + `measurements.md` | `.specs/features/widget-leve/` | build gate only |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tarefas só com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Fim da fase de código | `dev/cargo test --workspace --all-targets` |
| Build | Fim de fase, docs, medidas | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

### Phase 1: Código

```
T1 → T2 → T3 → T4
```

### Phase 2: Verificação no desktop

```
T4 → T5 → T6 → T7 → T8 → T9
```

### Phase 3: Fechamento

```
T9 → T10 → T11
```

---

## Task Breakdown

### T1: Chave `widget_renderer` no config

**What**: `Config` ganha `widget_renderer: WidgetRenderer` (`Leve` por padrão, `Padrao`), lido de `config.json`; valor ausente, inválido ou arquivo inválido → `Leve`. O daemon ignora a chave.
**Where**: `src/config.rs`
**Depends on**: None
**Reuses**: `Config::load`
**Requirement**: LEVE-06, LEVE-23

**Done when**:

- [x] Testes: chave `padrao`, chave `leve`, ausente, valor desconhecido e JSON inválido
- [x] Testes atuais de config sem mudança
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(config): widget_renderer preference`

---

### T2: Plano do ambiente (puro)

**What**: `env::plan(mode, override_var, current_env, gtk_version) -> Vec<(String, String)>`: `GDK_BACKEND=x11` sempre; no modo leve, `GSK_RENDERER=cairo` se não vier definido, e `gl` em `GDK_DISABLE` (GTK ≥ 4.16) ou `gl-disable` em `GDK_DEBUG` (abaixo), acrescentando à lista existente sem duplicar; versão ilegível → os dois; `SENTINEL_WIDGET_RENDERER` (`leve`/`padrao`) sobrepõe o config; modo padrão não define nada além de `GDK_BACKEND`.
**Where**: `widget/src/env.rs`
**Depends on**: T1
**Reuses**: `sentinel::config::Config`
**Requirement**: LEVE-01, LEVE-02, LEVE-04, LEVE-05, LEVE-06, LEVE-20, LEVE-22

**Done when**:

- [x] Um teste por regra, incluindo `GDK_DEBUG=interactive` → `interactive,gl-disable`, item já presente não duplica, `GSK_RENDERER=ngl` mantido
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): plan the renderer environment`

---

### T3: Preparação como primeira coisa do `main`

**What**: `env::prepare()` (lê config e variáveis, consulta a versão do GTK em execução sem inicializá-lo, aplica o plano) é a primeira chamada do `main`, antes do `--capture` e de `ui::run`; `ui::run` deixa de definir `GDK_BACKEND`.
**Where**: `widget/src/main.rs`
**Depends on**: T2
**Reuses**: `env::plan`
**Requirement**: LEVE-03, LEVE-05

**Done when**:

- [x] Teste que lê `widget/src/main.rs` e falha se a primeira instrução de `main` não for `env::prepare()`; teste que falha se `widget/src/ui.rs` chamar `set_var`
- [x] Gate check passes: full

**Tests**: unit
**Gate**: full

**Commit**: `feat(widget): prepare the renderer before anything else`

---

### T4: Linha do renderer no log

**What**: `env::renderer_line(tipo, modo) -> String` (puro) e, em `ui.rs`, depois do map de cada janela, escrever essa linha no stderr com o nome do tipo de `window.renderer()`.
**Where**: `widget/src/env.rs`
**Depends on**: T3
**Reuses**: -
**Requirement**: LEVE-08, LEVE-09

**Done when**:

- [x] Testes: `GskCairoRenderer` + leve sem aviso; `GskNglRenderer` + leve com ` aviso=renderer-ignorado`; padrão sem aviso
- [x] Gate check passes: full

**Tests**: unit
**Gate**: full

**Commit**: `feat(widget): log the renderer in use`

---

### T5: Capturas regeradas

**What**: Regerar `captures/*.running.png` de `widget-interface` com o `--capture` (agora leve) e comparar com os mockups; registrar em `.specs/features/widget-leve/measurements.md`.
**Where**: `.specs/features/widget-leve/measurements.md`
**Depends on**: T4
**Reuses**: `sentinel-widget --capture`
**Requirement**: LEVE-18

**Done when**:

- [x] Capturas regeradas e julgadas contra os mockups
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): light-mode captures`

---

### T6: Medidas ociosas e com 3 sessões

**What**: Com o widget leve de release instalado, `dev/perf/measure.sh` (5 execuções, 340x620) ocioso e com 3 sessões; registrar Anonymous, Rss, renderer (da linha do log) e o resultado contra a meta de AD-032.
**Where**: `.specs/features/widget-leve/measurements.md`
**Depends on**: T5
**Reuses**: `dev/perf/measure.sh`
**Requirement**: LEVE-10, LEVE-11

**Done when**:

- [x] Medianas com mín–máx e veredito contra Anonymous ≤ 25 MB e Rss ≤ 80 MB
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): light-mode idle and three-session memory`

---

### T7: CPU

**What**: CPU média do widget leve em 5 min ocioso e em 1 min de animação (pílula expandindo e recolhendo).
**Where**: `.specs/features/widget-leve/measurements.md`
**Depends on**: T6
**Reuses**: -
**Requirement**: LEVE-13, LEVE-14

**Done when**:

- [x] CPU ociosa ≤ 1% registrada; CPU da animação registrada
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): light-mode cpu`

---

### T8: Soak de 2 h

**What**: `dev/perf/soak.sh` de 2 h com o widget leve (rotação de sessões, TTL 5 min), no contêiner com as bibliotecas do desktop (GTK 4.14.5, libadwaita 1.5; `PERF_IMAGE=noble dev/perf/container.sh --soak`), veredito na Anonymous, pico, inclinação e sessões criadas. Vale como LEVE-12 condicionado à validação contra o desktop: diferença de Anonymous ≤ 10% (decisão do Tech Lead, com o dono pedindo menos tempo de tela). Resultado da validação: ocioso 13,1%, 3 sessões 6,6%; o Tech Lead decidiu que a diferença está dentro do ruído do desktop e que o soak do contêiner vale, com uma leitura do uso real depois da T9.
**Where**: `.specs/features/widget-leve/measurements.md`
**Depends on**: T7
**Reuses**: `dev/perf/soak.sh`, `dev/perf/container.sh`
**Requirement**: LEVE-12

**Done when**:

- [x] Soak registrado com veredito `estável` ou o achado
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): light-mode two-hour soak`

---

### T9: Aprovar e negar no widget leve

**What**: O dono aprova um pedido real e nega outro no widget leve instalado; registrar as linhas do log do daemon (`allow`/`deny`, `source = widget`), horário e PID.
**Where**: `.specs/features/widget-leve/measurements.md`
**Depends on**: T8
**Reuses**: -
**Requirement**: LEVE-16

**Done when**:

- [x] Duas linhas do log registradas com o widget leve aberto
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): approve and deny on the light widget`

---

### T10: Revisão da meta

**What**: Com o soak, propor ao dono manter ou rever a meta de AD-032 e registrar a decisão como a próxima AD livre na main, junto da AD da chave `widget_renderer` e do formato do log.
**Where**: `.specs/STATE.md`
**Depends on**: T9
**Reuses**: -
**Requirement**: LEVE-15

**Done when**:

- [ ] AD com a decisão do dono sobre a meta e AD da chave/log (feitas a AD-038 e a atualização de 2026-12-13 da AD-032, decidida pelo Tech Lead; falta a confirmação do dono sobre manter a meta depois do soak)
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(state): light-mode decisions`

---

### T11: Documentação

**What**: `docs/widget.md`: modo leve por padrão, chave `widget_renderer` no `config.json` para voltar ao normal (e a variável só para teste), meta, linha do renderer no log.
**Where**: `docs/widget.md`
**Depends on**: T10
**Reuses**: -
**Requirement**: LEVE-07, LEVE-19

**Done when**:

- [x] Seção do modo leve com o exemplo do `config.json`
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs: light widget by default`

---

## Checks

**C1** - Sem config e sem variável, leve com cairo e GL desligado (LEVE-01)
Proof: run unit | test env::tests::default_is_light ... ok

**C2** - GTK ≥ 4.16 usa `GDK_DISABLE=gl`; abaixo, `GDK_DEBUG=gl-disable` (LEVE-02)
Proof: run unit | test env::tests::gl_off_by_gtk_version ... ok

**C3** - Preparação é a primeira coisa do `main` (LEVE-03)
Proof: run unit | test env::tests::main_prepares_first ... ok

**C4** - `GSK_RENDERER` mantido; listas do GDK acrescidas sem duplicar (LEVE-04)
Proof: run unit | test env::tests::existing_vars_are_kept_or_extended ... ok

**C5** - `GDK_BACKEND=x11` definido junto e não mais em `ui.rs` (LEVE-05)
Proof: run unit | test env::tests::backend_moves_to_prepare ... ok

**C6** - `widget_renderer=padrao` não define as variáveis do renderer (LEVE-06)
Proof: run unit | test env::tests::padrao_sets_nothing ... ok

**C7** - Docs ensinam a voltar ao normal pelo config (LEVE-07)
Proof: `grep -q 'widget_renderer' docs/widget.md`

**C8** - Linha do renderer no formato combinado (LEVE-08)
Proof: run unit | test env::tests::renderer_line_format ... ok

**C9** - Aviso quando o leve é ignorado (LEVE-09)
Proof: run unit | test env::tests::renderer_line_warns_when_ignored ... ok

**C10** - Ocioso dentro da meta (LEVE-10)
Proof: walk - measurements.md tem a mediana ociosa do widget leve com Anonymous ≤ 25 MB e Rss ≤ 80 MB

**C11** - Com 3 sessões dentro da meta (LEVE-11)
Proof: walk - measurements.md tem a medida com 3 sessões dentro da meta

**C12** - Soak de 2 h estável na Anonymous (LEVE-12)
Proof: `grep -qE 'veredito.*(estável|cresce)' .specs/features/widget-leve/measurements.md`

**C13** - CPU ociosa ≤ 1% (LEVE-13)
Proof: walk - measurements.md tem a CPU média de 5 min ocioso ≤ 1%

**C14** - CPU da animação registrada (LEVE-14)
Proof: `grep -qi 'animação' .specs/features/widget-leve/measurements.md`

**C15** - Decisão da meta registrada como AD (LEVE-15)
Proof: `grep -qi 'widget leve' .specs/STATE.md`

**C16** - Aprovar e negar no leve com linhas do log (LEVE-16)
Proof: `grep -q 'source.*widget' .specs/features/widget-leve/measurements.md`

**C17** - Testes atuais sem mudança (LEVE-17)
Proof: `git diff --exit-code origin/main -- tests/ && dev/cargo test --workspace --all-targets`

**C18** - Capturas leves batem com os mockups (LEVE-18)
Proof: walk - capturas regeradas com o --capture leve julgadas iguais aos mockups de widget-interface

**C19** - Docs descrevem modo leve, meta e log (LEVE-19)
Proof: `grep -q 'renderer=' docs/widget.md`

**C20** - Versão ilegível define as duas variáveis (LEVE-20)
Proof: run unit | test env::tests::unknown_gtk_sets_both ... ok

**C21** - Widget leve morto não aprova (LEVE-21)
Proof: run unit | test killed_widget_never_approves ... ok

**C22** - Variável sobrepõe o config (LEVE-22)
Proof: run unit | test env::tests::override_beats_config ... ok

**C23** - Config ausente ou inválido vale leve (LEVE-23)
Proof: run unit | test config::tests::widget_renderer_defaults_to_leve ... ok

---

## Handoff

**Settled mid-build:** T1 lê `widget_renderer` em `WidgetRenderer::load`, não como campo de `Config`, para `tests/` ficar sem mudança (LEVE-17); desvio relatado ao Tech Lead no PR. Revisão do Tech Lead no PR #32: `GSK_RENDERER` diferente de `cairo` deixa o GL como está e o modo é `padrao` (LEVE-04)
**Dispatched:** none
**Walked:** none
**Fase 2 (2026-12-08):** T5, T6, T7 e T9 feitas. T8 fechada por decisão do Tech Lead: soak de 112 min interrompido (máquina desligada às 00:13) mais corrida de 48 min em 2026-12-08; Anonymous + Swap plano em 15,4–15,6 MB, a queda da Anonymous é swap do host, sem crescimento depois dela (`measurements.md`). O LEVE-12 fecha com a 2ª leitura do uso real (widget PID 20626, 1ª leitura às 22:07:47, `measurements.md`)

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3

Phase 1:  T1 → T2 → T3 → T4
Phase 2:  T5 → T6 → T7 → T8 → T9
Phase 3:  T10 → T11
```

11 tarefas em 3 fases. A fase 2 usa a tela do dono.
