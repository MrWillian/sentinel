# Performance do widget (spike) Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: none - spike de medição; abordagem descrita em cada tarefa
**Status**: Approved
**Approved**: 2026-12-05 - user (Tech Lead, decisão delegada pelo dono): "Tasks aprovadas com quatro ajustes."
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: none - strong defaults applied. O spike não muda código de produção (WPF-19); o que ele cria são ferramentas de medida e um exemplo.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Scripts de medida (`dev/perf/*.sh`) | integration | Execução curta real no host gera a saída esperada (CSV/markdown com os campos) | `dev/perf/` | o próprio script com duração curta |
| Exemplo mínimo GTK (`widget/examples/minimal.rs`) | none | Build gate | - | build gate only |
| Perfil de release (`Cargo.toml`) | none | Testes do workspace verdes | - | `dev/cargo test --workspace --all-targets` |
| Medidas, conclusão, docs | none | Build gate + conteúdo do `measurements.md` | `.specs/features/widget-performance/measurements.md` | build gate only |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Script novo | o script com `--runs 1` / `--minutes 2` no host |
| Full | Mudança no perfil de release | `dev/cargo test --workspace --all-targets` |
| Build | Fim de fase, docs | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

### Phase 1: Ferramentas

```
T1 → T2 → T3 → T4
```

### Phase 2a: Medidas (mínimo e main)

Roda agora. Mede só mínimo e main, todos com o perfil de release original.

```
T2 → T5
T4 → T5 → T6 → T7 → T9
```

### Phase 2b: Medidas (redesenho) e perfil

Só depois que o redesenho estiver mergeado na main. A coluna do redesenho e o soak dele são medidos no SHA da main pós-merge. T8 vem por último entre as medidas, para que todas as anteriores usem o mesmo perfil de release.

```
T9 → T14 → T15 → T16 → T8 → T10
T7 → T8
```

### Phase 3: Conclusão

Depois da Fase 2b.

```
T10 → T11 → T12 → T13
```

---

## Task Breakdown

### T1: Binário mínimo

**What**: `widget/examples/minimal.rs`: `adw::Application` + janela de 340 px com um rótulo, mesmas features de `gtk4`/`libadwaita` e `GDK_BACKEND=x11` do `sentinel-widget`.
**Where**: `widget/examples/minimal.rs`
**Depends on**: None
**Reuses**: `widget/src/ui.rs` (backend), `widget/Cargo.toml`
**Requirement**: WPF-02

**Done when**:

- [x] `dev/cargo build --release --example minimal -p sentinel-widget` gera o binário e a janela abre no host
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `chore(perf): minimal gtk4 + libadwaita baseline example`

---

### T2: Script de medida ociosa

**What**: `dev/perf/measure.sh <binário> [--runs 5] [--renderer <nome>] [--label <x>]`: abre o binário, espera a janela mapear + 30 s, coleta `ps -o rss=`, `/proc/<pid>/smaps_rollup` (Rss, Pss, Private, Shared, Anonymous), o top 10 de `/proc/<pid>/smaps` por RSS classificado (heap, anônimo, GTK, Mesa/driver, binário), o renderer (`GSK_RENDERER` ou o que `GSK_DEBUG=renderer` imprime) e o fator de escala; repete N vezes e imprime mediana e mín–máx em markdown.
**Where**: `dev/perf/measure.sh`
**Depends on**: T1
**Reuses**: método da fase 6 (`ps -o rss=`)
**Requirement**: WPF-22, WPF-23, WPF-24, WPF-25

**Done when**:

- [x] `dev/perf/measure.sh target/release/examples/minimal --runs 1` imprime as colunas Rss, Pss, Private, Shared, Anonymous, renderer, escala e o top 10
- [x] Gate check passes: quick

**Tests**: integration
**Gate**: quick

**Commit**: `chore(perf): idle memory measurement script`

---

### T3: Script de soak

**What**: `dev/perf/soak.sh <widget> --minutes N --interval M [--malloc-arena-max 2]`: sobe `sentinel daemon` com `XDG_*` temporários e porta livre, abre o widget, manda eventos de hook falsos (`sentinel hook` com fixtures) para 3 sessões em ciclo por Pede permissão, Esperando você, Rodando e Terminou; os pedidos terminam por `deny` (POST `/decision` com `deny`) ou timeout, nunca `approve`/`always`; grava RSS e PSS a cada intervalo num CSV e imprime pico, inclinação (KiB/h) e o veredito `estável`/`cresce` pela regra de 5%; apaga os temporários no fim.
**Where**: `dev/perf/soak.sh`
**Depends on**: T2
**Reuses**: `tests/fixtures/permission_request.json`, `tests/common` (formato dos eventos)
**Requirement**: WPF-08, WPF-09, WPF-26

**Done when**:

- [x] `dev/perf/soak.sh target/release/sentinel-widget --minutes 3 --interval 1` gera CSV com ≥ 3 amostras, pico, inclinação e veredito
- [x] `grep -nE 'approve|always' dev/perf/soak.sh` não acha nenhuma decisão de aprovar
- [x] Gate check passes: quick

**Tests**: integration
**Gate**: quick

**Commit**: `chore(perf): soak script with fake sessions`

---

### T4: Container sem GPU

**What**: `dev/perf/Dockerfile` (base da imagem de dev + `xvfb` e as libs de runtime GTK4/libadwaita) e `dev/perf/container.sh <binário> [args]` que roda `measure.sh` dentro de `docker run --cpus 2 --memory 4g` com Xvfb.
**Where**: `dev/perf/container.sh`
**Depends on**: T3
**Reuses**: `dev/Dockerfile`, `dev/cargo`
**Requirement**: WPF-20, WPF-21

**Done when**:

- [x] `dev/perf/container.sh target/release/examples/minimal --runs 1` imprime a mesma tabela de T2, com o renderer de software
- [x] Gate check passes: quick

**Tests**: integration
**Gate**: quick

**Commit**: `chore(perf): no-gpu container measurement`

---

### T5: Tabela do desktop

**What**: No host, compilar a main num git worktree próprio, no SHA congelado no início da fase 2a e com o perfil de release original; medir mínimo e main, cada um 5 vezes com o renderer padrão e também com `GSK_RENDERER=cairo`; registrar RSS, PSS, decomposição, renderer, escala e tamanho da janela em `measurements.md`. Para o widget real (main), medir mais 5 vezes com o renderer padrão forçado (`--renderer ngl`, ou `gl` em GTK < 4.14): se as medianas e o renderer coincidirem com a execução padrão, a inferência pelos mapeamentos fica validada; senão registrar o forçado como o renderer válido e dizer por quê. A coluna do redesenho entra na T14.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T2, T4
**Reuses**: T2, T4
**Requirement**: WPF-01, WPF-13, WPF-14, WPF-22, WPF-23, WPF-24, WPF-25

**Done when**:

- [x] Tabela do desktop com mínimo e main, o SHA de cada binário, os dois renderers, mediana e mín–máx, e a decomposição
- [x] Linha da main com o renderer padrão forçado e o veredito da inferência (validada ou forçado registrado)
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): desktop memory table for minimal and main`

---

### T6: Tabela do container

**What**: Mesmas medidas da T5 (mínimo e main) no container sem GPU, com o renderer padrão de lá (`GskGLRenderer` sobre llvmpipe, que carrega a libLLVM) e também com `GSK_RENDERER=cairo`; registrar a ressalva escrita de que o caminho GL por llvmpipe (libLLVM) é à parte e não representa um desktop nem um notebook com GPU integrada. A coluna do redesenho entra na T15.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T5
**Reuses**: T4
**Requirement**: WPF-01, WPF-13, WPF-20, WPF-21

**Done when**:

- [x] Tabela do container com mínimo e main, cada um no renderer padrão e com `GSK_RENDERER=cairo`
- [x] Ressalva escrita: o caminho GL por llvmpipe (libLLVM) é à parte e não representa desktop nem notebook com GPU integrada; bloqueio ou morte por limite registrados se houver
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): no-gpu container memory table for minimal and main`

---

### T7: Binário de release e variantes

**What**: Registrar tamanho, `file` e seções `.debug_*` do `sentinel-widget` de release; compilar e medir (5 execuções) as variantes `strip = true`, `lto = true`, `panic = "abort"`, isoladas e juntas, sem deixar nada aplicado (o `Cargo.toml` e o perfil usado nas outras medidas ficam intactos).
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T6
**Reuses**: T2
**Requirement**: WPF-03, WPF-04, WPF-06

**Done when**:

- [x] Tabela com tamanho e RSS mediano de cada variante; `Cargo.toml` igual ao de antes ao fim da tarefa
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): release profile variants`

---

### T9: Soak de 2 h da main

**What**: Avisar o dono do horário antes de começar e pedir que não feche a janela nem mude escala ou monitor durante a corrida. Rodar o soak de 2 h (intervalo 5 min) só da main, com o binário da T5 (SHA congelado, perfil de release original); se der `cresce`, rodar de novo com `--malloc-arena-max 2`; registrar CSV, pico, inclinação e veredito.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T7
**Reuses**: T3, binário da main da T5
**Requirement**: WPF-10, WPF-11, WPF-26

**Done when**:

- [x] Corrida de 2 h da main registrada (mais a de `MALLOC_ARENA_MAX=2` se houver `cresce`), com veredito e SHA do binário
- [x] Registrado se a janela foi fechada ou a escala/monitor mudou durante a corrida
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): two-hour soak of main`

---

### T14: Coluna do redesenho no desktop

**What**: Só depois que o redesenho estiver mergeado na main. Compilar a main pós-merge num git worktree próprio, com o perfil de release original (o mesmo da T5); medir 5 vezes com o renderer padrão; medir também o mínimo em 340x620, o tamanho do redesenho (`--size 340x620`); acrescentar a coluna do redesenho e a do mínimo em 340x620 à tabela do desktop em `measurements.md` (Anonymous como métrica, Rss como contexto, Private e Pss como dado bruto, decomposição, renderer, escala), com o SHA da main pós-merge. Duas medidas extras do mínimo (310x420, 5 execuções cada, com `measure.sh --env`): (a) com `__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/10_nvidia.json`, para ver se a Mesa (libLLVM, libgallium) sai do mapa num desktop NVIDIA; (b) com `GSK_RENDERER=cairo` e o GL do GDK desligado (`GDK_DEBUG=gl-disable`), como piso real da stack, registrando Anonymous e Rss; se o GTK 4.14 não aceitar a variável, registrar a recusa. Depois de (b), abrir também o widget do redesenho (o binário da main pós-merge) com as duas variáveis, no sandbox do `soak.sh` (daemon e sessões falsas, nunca o daemon do Dev II) e **conferir que ele funciona normalmente assim**: transparência, cantos arredondados e animações, com uma captura de tela de cada configuração (padrão e cairo + `gl-disable`) lado a lado; registrar o que difere. Medir o widget do redesenho nessa configuração (Anonymous e Rss, 5 execuções). Todas as tabelas da 2b usam o classificador corrigido (`libnvidia*` e `/dev/nvidia*` como Mesa/driver, commit `fix(perf): classify nvidia driver mappings as driver`); a tabela da T5 já leva a nota.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T9
**Reuses**: T2, T5
**Requirement**: WPF-01, WPF-13, WPF-14, WPF-22, WPF-23, WPF-24, WPF-25

**Done when**:

- [x] Tabela do desktop com a coluna do redesenho, o SHA da main pós-merge, mediana e mín–máx, e a decomposição, com Anonymous como métrica
- [x] Mínimo com `__EGL_VENDOR_LIBRARY_FILENAMES` apontando o `10_nvidia.json`, com a resposta sobre a Mesa (libLLVM, libgallium) sair ou não do mapa
- [x] Mínimo com `GSK_RENDERER=cairo` e `GDK_DEBUG=gl-disable` como piso da stack, com Anonymous e Rss (ou a recusa registrada)
- [x] Widget do redesenho com cairo + `gl-disable`: Anonymous e Rss, e o registro de transparência, cantos arredondados e animações (funciona normalmente: sim ou não, com as capturas) — transparência e cantos conferidos na T14; animações conferidas pelo dono na T10
- [x] Decomposição com `libnvidia*` e `/dev/nvidia*` na classe Mesa/driver
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): desktop memory column for the redesign`

---

### T15: Coluna do redesenho no container

**What**: Mesma medida da T14 (redesenho e mínimo em 340x620) no container sem GPU, acrescentada à tabela do container, no mesmo SHA da main pós-merge, com Anonymous como métrica e o classificador corrigido.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T14
**Reuses**: T4, T6
**Requirement**: WPF-01, WPF-13, WPF-20, WPF-21

**Done when**:

- [x] Tabela do container com a coluna do redesenho (Anonymous e Rss; Private e Pss como dado bruto); bloqueio ou morte por limite registrados se houver
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): no-gpu container memory column for the redesign`

---

### T16: Soak de 2 h do redesenho

**What**: Avisar o dono do horário antes de começar e pedir que não feche a janela nem mude escala ou monitor. Rodar o soak de 2 h (intervalo 5 min) do redesenho, com o binário da T14 (SHA da main pós-merge, perfil de release original, antes da T8); se der `cresce`, rodar de novo com `--malloc-arena-max 2`; registrar CSV, pico, inclinação e veredito.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T15
**Reuses**: T3, binário da T14
**Requirement**: WPF-10, WPF-11, WPF-26

**Done when**:

- [x] Corrida de 2 h do redesenho registrada (mais a de `MALLOC_ARENA_MAX=2` se houver `cresce`), com veredito e SHA do binário
- [x] Registrado se a janela foi fechada ou a escala/monitor mudou durante a corrida
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): two-hour soak of the redesign`

---

### T8: Aplicar strip e LTO pela regra

**What**: Aplicar ao `[profile.release]` do workspace só `strip` e/ou `lto` que reduziram a mediana da Anonymous em ≥ 5% com variação ≤ 5% na T7; nunca `panic = "abort"`. Se nenhum passar na regra, registrar isso e não mudar nada.
**Where**: `Cargo.toml`
**Depends on**: T7, T16
**Reuses**: -
**Requirement**: WPF-05, WPF-06, WPF-07

**Done when**:

- [x] `Cargo.toml` muda só no que passou na regra (ou não muda, com o motivo registrado)
- [x] `grep -q 'panic *= *"abort"' Cargo.toml` não acha nada
- [x] Se algo foi aplicado, uma medida ociosa extra de main com o perfil novo (5 execuções) registrada ao lado da T5 (mesmo SHA, perfil novo)
- [x] Gate check passes: full

**Tests**: none
**Gate**: full

**Commit**: `build(perf): apply release settings that cut idle memory`

---

### T10: Checagem no desktop do dono

**What**: O dono usa o widget por 10–15 min no dia a dia; registrar o RSS e PSS no início e no fim e comparar com o soak.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T8
**Reuses**: T2
**Requirement**: WPF-12

**Done when**:

- [x] Duas medidas do uso real e a comparação registradas
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): owner desktop check`

---

### T11: Conclusão e proposta

**What**: Seção "Conclusão" em `measurements.md`: quanto da Anonymous do redesenho é framework, main e redesenho, e quanto do Rss é biblioteca compartilhada; causa provável tirada da decomposição; proposta de meta revisada (piso = Anonymous do mínimo medido) ou plano de correção com tarefas, comparada com 80 MB e com a proposta do PM (que eram em RSS: a comparação é mostrada em Anonymous e em Rss). A conclusão e a meta usam a **Anonymous** como métrica; o Rss entra como contexto em toda tabela; Pss e Private ficam como dado bruto. Se o mínimo com `GSK_RENDERER=cairo` e `GDK_DEBUG=gl-disable` (T14) mostrar o widget funcionando normalmente, o plano de correção traz essa configuração como a **primeira opção**, porque não mexe no código do Sentinel.
**Where**: `.specs/features/widget-performance/measurements.md`
**Depends on**: T10
**Reuses**: T5–T10
**Requirement**: WPF-15, WPF-16, WPF-17, WPF-19

**Done when**:

- [x] Conclusão com causa, evidência e proposta; diff do spike sem mudança em `src/` nem `widget/src/`
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(perf): conclusion and proposal`

---

### T12: Decisão do dono

**What**: Levar a proposta ao dono e registrar a decisão como a próxima AD livre no `.specs/STATE.md` da main quando a T12 rodar (não um número fixo); o campo `Decision` começa com "Meta de memória do widget:".
**Where**: `.specs/STATE.md`
**Depends on**: T11
**Reuses**: -
**Requirement**: WPF-18

**Done when**:

- [ ] AD (a próxima livre) com a pergunta e a opção escolhida pelo dono, cujo `Decision` começa com "Meta de memória do widget:"
- [ ] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(state): record the widget memory decision`

---

### T13: Documentação

**What**: Seção de performance em `docs/widget.md` (números, causa, meta, como rodar `dev/perf/`) e inclusão em `docs/` do `PRD Performance do widget.md`, copiado sem mudança do checkout principal.
**Nota**: feita antes da T12 por decisão do coordenador (2026-12-06); a meta aparece como proposta e a T12 atualiza o texto.
**Where**: `docs/widget.md`
**Depends on**: T12
**Reuses**: `measurements.md`
**Requirement**: WPF-16

**Done when**:

- [x] `docs/widget.md` com a seção; PRD em `docs/` idêntico ao de origem
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs: widget performance spike`

---

## Checks

**Run soak**: `dev/perf/soak.sh target/release/sentinel-widget --minutes 3 --interval 1 2>&1`

**C1** - Mínimo medido (RSS e PSS) no desktop e no container (WPF-01, P1 Baseline AC 1)
Proof: `grep -q 'minimal' .specs/features/widget-performance/measurements.md && grep -qi 'pss' .specs/features/widget-performance/measurements.md`

**C2** - Mínimo com o mesmo perfil, features e backend do widget (WPF-02, P1 Baseline AC 2)
Proof: `dev/cargo build --release --example minimal -p sentinel-widget && grep -q 'GDK_BACKEND' widget/examples/minimal.rs`

**C3** - Tamanho, `file` e `.debug_*` registrados (WPF-03, P1 Binário AC 1)
Proof: `grep -q '.debug_' .specs/features/widget-performance/measurements.md`

**C4** - Variantes strip, LTO, panic=abort isoladas e juntas medidas (WPF-04, P1 Binário AC 2)
Proof: `grep -qi 'panic' .specs/features/widget-performance/measurements.md && grep -qi 'lto' .specs/features/widget-performance/measurements.md`

**C5** - Só o que passou na regra de 5% foi aplicado (WPF-05, P1 Binário AC 3)
Proof: walk - a linha de decisão da T8 em measurements.md cita a mediana e a variação de cada variante aplicada

**C6** - `panic = "abort"` não aplicado (WPF-06, P1 Binário AC 4)
Proof: `! grep -q 'panic *= *"abort"' Cargo.toml widget/Cargo.toml`

**C7** - Testes do workspace verdes com o perfil novo (WPF-07, P1 Binário AC 5)
Proof: `dev/cargo test --workspace --all-targets`

**C8** - Soak gera CSV com amostras, pico, inclinação e veredito (WPF-08, P1 Crescimento AC 1)
Proof: run soak | veredito:

**C9** - Soak nunca aprova (WPF-09, P1 Crescimento AC 2)
Proof: `! grep -nE '"(approve|always)"' dev/perf/soak.sh`

**C10** - Soak de 2 h dos dois builds com veredito (WPF-10, P1 Crescimento AC 3)
Proof: `grep -qE 'estável|cresce' .specs/features/widget-performance/measurements.md`

**C11** - `cresce` vira P0 com corrida `MALLOC_ARENA_MAX=2` (WPF-11, P1 Crescimento AC 4)
Proof: walk - se algum soak deu `cresce`, measurements.md tem a segunda corrida com MALLOC_ARENA_MAX=2 e o achado marcado P0; se não, diz que nenhum cresceu

**C12** - Checagem de 10–15 min no desktop do dono (WPF-12, P1 Crescimento AC 5)
Proof: walk - measurements.md tem RSS/PSS de início e fim do uso real do dono e a comparação com o soak

**C13** - Tabela 3 × 2 com renderer e ressalva do container (WPF-13, P1 Builds AC 1)
Proof: `grep -qi 'sem GPU' .specs/features/widget-performance/measurements.md && grep -qi 'llvmpipe' .specs/features/widget-performance/measurements.md && grep -qi 'notebook' .specs/features/widget-performance/measurements.md`

**C14** - Só binários de release (WPF-14, P1 Builds AC 2)
Proof: `! grep -q 'target/debug' dev/perf/*.sh`

**C15** - Divisão framework / main / redesenho (WPF-15, P1 Builds AC 3)
Proof: walk - a Conclusão separa em KiB o que é mínimo, o que main acrescenta e o que o redesenho acrescenta

**C16** - Causa provável tirada da decomposição (WPF-16, P2 AC 1)
Proof: walk - a Conclusão cita linhas da tabela de decomposição como evidência da causa

**C17** - Proposta com piso no mínimo e comparação com 80 MB e PM (WPF-17, P2 AC 2)
Proof: `grep -q '80 MB' .specs/features/widget-performance/measurements.md && grep -q '160 MB' .specs/features/widget-performance/measurements.md`

**C18** - Decisão do dono como AD (WPF-18, P2 AC 3)
Proof: `grep -qE '^- \*\*Decision\*\*: Meta de memória do widget:' .specs/STATE.md`

**C19** - Nenhuma mudança de comportamento (WPF-19, P2 AC 4)
Proof: `git diff --exit-code origin/main -- src/ widget/src/ tests/`

**C20** - Bloqueio do container registrado se houver (WPF-20, Edge 1)
Proof: walk - measurements.md diz se o container abriu a janela; se não, o bloqueio e a medida equivalente

**C21** - Morte por limite registrada se houver (WPF-21, Edge 2)
Proof: walk - measurements.md diz se algum binário foi morto pelo limite de 4 GB

**C22** - Decomposição smaps_rollup + top 10 dos três binários (WPF-22, P1 Decomposição AC 1)
Proof: `grep -q 'Anonymous' .specs/features/widget-performance/measurements.md && grep -qi 'mesa\|driver' .specs/features/widget-performance/measurements.md`

**C23** - Renderer em toda medida e `GSK_RENDERER=cairo` no desktop (WPF-23, P1 Decomposição AC 2)
Proof: `grep -q 'GSK_RENDERER=cairo' .specs/features/widget-performance/measurements.md`

**C24** - Fator de escala registrado (WPF-24, P1 Decomposição AC 3)
Proof: `grep -qi 'escala' .specs/features/widget-performance/measurements.md`

**C25** - Mediana de 5 com mín–máx (WPF-25, P1 Decomposição AC 4)
Proof: `grep -qi 'mín–máx\|min–max\|mín-máx' .specs/features/widget-performance/measurements.md`

**C26** - Pico e inclinação do soak (WPF-26, P1 Decomposição AC 5)
Proof: run soak | inclinação

**C27** - Mínimo com o vendor EGL da NVIDIA e a resposta sobre a Mesa (WPF-22, T14)
Proof: `grep -q '__EGL_VENDOR_LIBRARY_FILENAMES' .specs/features/widget-performance/measurements.md && grep -q '10_nvidia.json' .specs/features/widget-performance/measurements.md`

**C28** - Mínimo com cairo e o GL do GDK desligado, ou a recusa do GTK (WPF-23, T14)
Proof: `grep -q 'GDK_DEBUG=gl-disable' .specs/features/widget-performance/measurements.md`

**C29** - Tabelas da 2b com o classificador corrigido: nenhum `libnvidia*` nem `/dev/nvidia*` na classe `outro` depois do início da T14 (WPF-22, T14, T15)
Proof: `! awk '/^## T14/{f=1} f' .specs/features/widget-performance/measurements.md | grep -qE '^\| outro \| [^|]*(libnvidia|/dev/nvidia)'`

**C30** - Widget do redesenho com cairo e GL desligado conferido (transparência, cantos arredondados, animações) (WPF-16, T14)
Proof: `grep -qi 'transparência' .specs/features/widget-performance/measurements.md && grep -qi 'cantos arredondados' .specs/features/widget-performance/measurements.md && grep -qi 'animações' .specs/features/widget-performance/measurements.md`

---

## Handoff

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1 → Phase 2a → (redesenho mergeado na main) → Phase 2b → Phase 3

Phase 1:   T1 → T2 → T3 → T4
Phase 2a:  T5 → T6 → T7 → T9
Phase 2b:  T14 → T15 → T16 → T8 → T10
Phase 3:   T11 → T12 → T13
```

16 tarefas em 4 fases (1, 2a, 2b, 3); no fluxo do dono, um PR por fase. T9, T16, T10 e T12 dependem do dono.
