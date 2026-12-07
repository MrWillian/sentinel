# Performance do widget (spike) Specification

**Approved**: 2026-12-05 - user (Tech Lead, decisão delegada pelo dono: "Manda o Tech Lead revisar a spec, ele decidirá"): "Decisão 1: aprovada com as mudanças abaixo."

## Problem Statement

A spec `widget-flutuante` fixou "widget aberto ≤ 80 MB de RSS". A fase 6 mediu 158 MB (161704 KiB) com a janela mapeada e o daemon ocioso, e o redesenho da interface (PRs #19–#24, ainda não mergeados) mediu 174 MB. GTK4 + libadwaita costuma ficar entre 30 e 60 MB ocioso, então o número pode ter várias causas: o custo do framework, o driver GL/Vulkan que o renderer do GTK carrega, texturas multiplicadas pelo fator de escala, código próprio do Sentinel ou crescimento com o uso. Este spike decompõe a memória para achar qual delas pesa. Este spike isola a causa com medidas reprodutíveis e termina numa meta revisada ou num plano de correção; a correção em si é outra spec (P2 do PRD).

## Goals

- [ ] A causa do RSS alto fica identificada com evidência: framework (baseline GTK4 + libadwaita mínimo), binário (debuginfo, LTO, strip) ou crescimento com o uso.
- [ ] Anonymous (memória que o processo aloca), com Rss e Pss como contexto e Private como dado bruto, fica medida e decomposta em três binários (mínimo, main, redesenho) e dois ambientes (desktop do dono com GPU; container sem GPU), com renderer e escala registrados.
- [ ] Um soak de 2 h diz se a memória (Anonymous, com Rss como contexto) é estável ou cresce.
- [ ] O spike termina com uma proposta ao dono: meta revisada ou plano de correção.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Correção do consumo (extrair `sentinel-core`, mudar código do widget) | PRD: P2, spec própria depois do spike; PM concordou |
| `panic = "abort"` aplicado | Muda o comportamento em pânico (sem unwind) e pode tocar a garantia de "nunca aprovar sozinho" do MVP; só medido e proposto (PM) |
| Trocar a stack de UI | PRD: fora de escopo; só entra em discussão se o spike mostrar incompatibilidade estrutural |
| Consumo do daemon | PRD: o daemon está em 7 MB, dentro da meta de 30 MB |
| CPU além da medida ociosa já feita | PRD trata de RSS |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Builds medidos | O widget de `main` (fase 6) e a cabeça do redesenho (`feat/widget-interface-fase-6`, PR #24) | PM: "Concordo: medir os dois" | y |
| Uso longo (PERF-03) | Soak automático no host: script manda eventos de hook falsos ao daemon, 3 sessões em ciclo por todos os estados, 2 h, RSS a cada 5 min; mais uma checagem curta (10–15 min) no desktop real do dono | PM: "Concordo com o soak automático … Peça também uma checagem pontual curta (10-15 min) no desktop real do dono" | y |
| Onde registrar | `.specs/features/widget-performance/measurements.md` | PM: "Concordo" | y |
| Escopo | Só o spike (PERF-01 a PERF-05); correção vira spec própria | PM: "Concordo" | y |
| Ajustes de release | `strip` e LTO podem ficar no `Cargo.toml` neste spike se reduzirem a Anonymous; `panic = "abort"` só medido e proposto | PM: "strip e LTO … podem ficar aplicados … panic=abort … meça o efeito e proponha, mas não aplique agora" | y |
| Meta provisória | Proposta do PM (≤ 160 MB para o merge da interface, ≤ 100 MB de longo prazo) registrada só como proposta, sem valor de gate; a meta nova sai do spike com o mínimo medido como piso | Tech Lead: "não adotar a meta provisória agora; decidir depois do spike" | y |
| Máquina de referência | Além do desktop do dono, medir num ambiente de 2 vCPU / 4 GB | PM: modelo open-core com tiers pagos → notebook corporativo comum | y |
| Container 2 vCPU / 4 GB | `docker run --cpus 2 --memory 4g` com Xvfb; mede o caminho sem GPU (render por software), não "máquina modesta"; o renderer é registrado e desktop e container não são comparados sem essa ressalva | Tech Lead: "ele mede o caminho sem GPU, não 'máquina modesta'" | y |
| Ferramenta de medida | `ps -o rss=` (mesmo método da fase 6) e `/proc/<pid>/smaps_rollup` (Rss, Pss, Private, Shared, Anonymous) obrigatório, mais o top 10 de mapeamentos de `/proc/<pid>/smaps` | Tech Lead: decompor a memória; PSS obrigatório sem depender de `smem` | y |
| Renderer do GTK | Registrado em toda medida; no desktop, mínimo e main medidos com o renderer padrão e com `GSK_RENDERER=cairo`; fator de escala do monitor registrado | Tech Lead: renderer como variável controlada | y |
| Repetibilidade | Cada ponto da tabela é a mediana de 5 execuções, medida 30 s depois da janela mapeada, com mín–máx registrado | Tech Lead | y |
| "Estável" no soak | Diferença entre a média das 3 primeiras e das 3 últimas amostras ≤ 5%; pico e inclinação (KiB/h) registrados | Tech Lead acrescentou pico e inclinação | y |
| Métrica da meta e das comparações | **Anonymous** (`Anonymous` de `smaps_rollup`: a memória que o processo aloca, heap e mapeamentos anônimos): não depende de quem mais está aberto na máquina e ficou em 31,8 MB em todos os blocos de medida do desktop. O **Rss** fica em toda tabela como contexto (é o que o dono vê no monitor) e a conclusão diz quanto dele é biblioteca compartilhada; Pss e **Private** ficam como dado bruto, sem entrar em meta nem em comparação, porque se deslocam entre blocos quando outros processos mudam o que compartilham (a Private foi de 46 a 70 MB para o mesmo código na T5 e na T7) | Tech Lead, na revisão do PR #29 | y |
| Expectativa sobre debuginfo | Seções `.debug_*` ficam fora dos segmentos carregados; strip deve mudar o tamanho do arquivo e pouco o RSS; debuginfo não é causa provável a priori | Tech Lead | y |
| Baseline mínimo | Binário `widget/examples/minimal.rs`: `adw::Application` + janela de 340 px com um rótulo, mesmo perfil de release, mesmo `GDK_BACKEND=x11` | Isola o framework do código do Sentinel | n |

**Open questions:** none - as respostas do PM estão registradas; a meta provisória fica como proposta para o dono na aprovação.

---

## User Stories

### P1: Baseline do framework ⭐ MVP

**User Story**: Como dono, quero saber quanto custa um app GTK4 + libadwaita mínimo na mesma máquina e no mesmo build, para separar o peso do framework do peso do Sentinel.

**Why P1**: PERF-01.

**Acceptance Criteria**:

1. WHEN o spike roda o binário mínimo de release com a janela mapeada THEN `measurements.md` SHALL registrar a Anonymous, o Rss, o Pss e a Private dele em KiB, no desktop do dono e no container sem GPU (WPF-01).
2. The binário mínimo SHALL usar o mesmo perfil de release, as mesmas features de `gtk4`/`libadwaita` e o mesmo `GDK_BACKEND=x11` do `sentinel-widget` (WPF-02).

**Independent Test**: `dev/cargo build --release --example minimal -p sentinel-widget` e a medida registrada.

---

### P1: Binário de release ⭐ MVP

**User Story**: Como dono, quero saber se o binário de release carrega informação de depuração ou código a mais, e o efeito de strip, LTO e panic=abort na Anonymous.

**Why P1**: PERF-02.

**Acceptance Criteria**:

1. The `measurements.md` SHALL registrar, para o `sentinel-widget` de release atual: tamanho do arquivo, saída de `file` e se há seções `.debug_*` (WPF-03).
2. WHEN o spike mede as variantes `strip = true`, `lto = true` e `panic = "abort"` (cada uma isolada e as três juntas) THEN `measurements.md` SHALL registrar tamanho e Anonymous (com Rss como contexto) de cada uma, na mesma tabela (WPF-04).
3. WHERE `strip` ou LTO reduzem a mediana da Anonymous em pelo menos 5% e a variação mín–máx das 5 execuções é ≤ 5% the spike SHALL aplicá-los ao perfil de release do workspace (WPF-05).
4. The spike SHALL não aplicar `panic = "abort"` (WPF-06).
5. WHEN o perfil de release muda por WPF-05 THEN todos os testes do workspace SHALL continuar passando (WPF-07).

**Independent Test**: Tabela com as variantes; `dev/cargo test` verde depois da mudança de perfil.

---

### P1: Crescimento ao longo do uso ⭐ MVP

**User Story**: Como dono, quero saber se o widget cresce ao longo de uma sessão longa, porque crescimento é problema de confiabilidade, não só de número.

**Why P1**: PERF-03; o PRD trata crescimento como P0 independente.

**Acceptance Criteria**:

1. The repositório SHALL ter um script de soak que sobe o daemon com config temporária, abre o widget, manda eventos de hook falsos para 3 sessões passando por todos os estados (Pede permissão, Esperando você, Rodando, Terminou) em ciclo, e grava o RSS, o PSS, a Private e a Anonymous do widget a cada 5 min num CSV (WPF-08).
2. The script de soak SHALL nunca aprovar pedidos: os pedidos falsos terminam por `deny` ou timeout (WPF-09).
3. WHEN o soak roda 2 h para cada build (main e redesenho) THEN `measurements.md` SHALL registrar as amostras e o veredito `estável` ou `cresce`, pela regra de 5% sobre a Anonymous, com o veredito do Rss ao lado (WPF-10).
4. IF algum build `cresce` THEN o spike SHALL rodar o soak mais uma vez com `MALLOC_ARENA_MAX=2` e `measurements.md` SHALL marcar o achado como P0 com as duas corridas, separando fragmentação do glibc de vazamento, e propor uma investigação separada (WPF-11).
5. WHEN o dono usa o widget por 10–15 min no desktop real THEN `measurements.md` SHALL registrar a Anonymous (e o Rss) no início e no fim e compará-la com o soak (WPF-12).

**Independent Test**: `--minutes 10 --interval 1` do script gera um CSV com 10 amostras.

---

### P1: Dois builds, dois ambientes ⭐ MVP

**User Story**: Como dono, quero os números de main e do redesenho, na minha máquina e numa máquina modesta, para decidir o merge e a meta.

**Why P1**: PM: separar custo do redesenho; máquina de referência open-core.

**Acceptance Criteria**:

1. The `measurements.md` SHALL ter uma tabela de Anonymous e Rss (contexto), com Pss e Private como dado bruto, ocioso com a janela mapeada para {mínimo, main, redesenho} × {desktop do dono, container sem GPU}, todos de release, com o renderer de cada medida e a ressalva de que o container mede o caminho sem GPU (WPF-13).
2. The spike SHALL medir só binários `--release` (WPF-14).
3. The `measurements.md` SHALL dizer quanto da Anonymous do redesenho é o baseline do framework, quanto vem de main e quanto vem do redesenho, e quanto do Rss é biblioteca compartilhada (WPF-15).

**Independent Test**: Tabela 3 × 2 preenchida.

---

### P2: Conclusão e proposta

**User Story**: Como dono, quero uma conclusão com causa provável e uma proposta, para decidir a meta e a correção.

**Why P2**: PERF-04, PERF-05.

**Acceptance Criteria**:

1. The `measurements.md` SHALL terminar com a causa provável, tirada da tabela de decomposição (WPF-22), e a evidência de cada medida que a sustenta (WPF-16).
2. The spike SHALL propor ao dono uma meta revisada, com a Anonymous medida do binário mínimo como piso (se o framework explica o número), ou um plano de correção com tarefas (se a causa é do Sentinel), comparando com a meta original de 80 MB e com a proposta do PM (160 MB / 100 MB), que eram em RSS: a proposta traz a Anonymous como métrica e o Rss como contexto, para a comparação ser lida nas duas (WPF-17).
3. The spike SHALL registrar a decisão do dono como AD em `.specs/STATE.md` (WPF-18).
4. The spike SHALL não mudar o comportamento do widget nem do daemon; só o perfil de release (WPF-05) e arquivos novos de medida (WPF-19).

**Independent Test**: Seção "Conclusão" no `measurements.md` e a AD.

---

### P1: Decomposição e variáveis controladas ⭐ MVP

**User Story**: Como Tech Lead, quero ver de onde vem a memória e controlar renderer, escala e ruído, para que o spike ache a causa e não só confirme o número.

**Why P1**: Revisão do Tech Lead (2026-12-05).

**Acceptance Criteria**:

1. WHEN o spike mede mínimo, main e redesenho THEN `measurements.md` SHALL registrar para cada um os campos Rss, Pss, Private, Shared e Anonymous de `/proc/<pid>/smaps_rollup` e o top 10 de mapeamentos por RSS de `/proc/<pid>/smaps`, classificados em heap, anônimo, libs do GTK, libs do Mesa/driver e o próprio binário (WPF-22).
2. The spike SHALL registrar o renderer do GTK em uso em toda medida e, no desktop, medir mínimo e main com o renderer padrão e com `GSK_RENDERER=cairo` (WPF-23).
3. The `measurements.md` SHALL registrar o fator de escala do monitor do desktop e do container (WPF-24).
4. The spike SHALL tomar cada ponto das tabelas como a mediana de 5 execuções, medida 30 s depois da janela mapeada, registrando mín–máx (WPF-25).
5. WHEN o soak termina THEN `measurements.md` SHALL registrar o pico e a inclinação (KiB por hora) de cada build (WPF-26).

**Independent Test**: Tabela de decomposição dos três binários e linha de renderer/escala em cada medida.

---

## Edge Cases

- IF o container de 2 vCPU / 4 GB não consegue abrir a janela (sem Xvfb ou tema) THEN `measurements.md` SHALL registrar o bloqueio e a medida SHALL ser feita numa VM equivalente (WPF-20).
- IF o widget é morto pelo limite de memória do container THEN `measurements.md` SHALL registrar isso como achado (WPF-21).

---

## Implicit-requirement sweep

| Dimension | Coverage |
| --------- | -------- |
| Input validation & bounds | N/A because o spike não recebe entrada de usuário |
| Failure / partial-failure states | WPF-20, WPF-21 |
| Idempotency / retry / duplicate handling | N/A because só medição |
| Auth boundaries & rate limits | WPF-09 (o soak usa token de config temporária e nunca aprova) |
| Concurrency / ordering | N/A because sem código novo de produção |
| Data lifecycle / expiry | WPF-08 (soak com config temporária, apagada no fim) |
| Observability | WPF-08, WPF-13 (CSV e tabelas) |
| External-dependency failure | WPF-20 |
| State-transition integrity | WPF-08 (todos os estados no ciclo), WPF-19 |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| WPF-01 | P1: Baseline (PERF-01) | - | Pending |
| WPF-02 | P1: Baseline (PERF-01) | - | Pending |
| WPF-03 | P1: Binário (PERF-02) | - | Pending |
| WPF-04 | P1: Binário (PERF-02) | - | Pending |
| WPF-05 | P1: Binário (PERF-02) | - | Pending |
| WPF-06 | P1: Binário (PERF-02) | - | Pending |
| WPF-07 | P1: Binário (RNF-01) | - | Pending |
| WPF-08 | P1: Crescimento (PERF-03) | - | Pending |
| WPF-09 | P1: Crescimento (RNF-01 do MVP) | - | Pending |
| WPF-10 | P1: Crescimento (PERF-03) | - | Pending |
| WPF-11 | P1: Crescimento (risco do PRD) | - | Pending |
| WPF-12 | P1: Crescimento (PM) | - | Pending |
| WPF-13 | P1: Builds e ambientes (PM) | - | Pending |
| WPF-14 | P1: Builds e ambientes (RNF-02) | - | Pending |
| WPF-15 | P1: Builds e ambientes | - | Pending |
| WPF-16 | P2: Conclusão (PERF-04) | - | Pending |
| WPF-17 | P2: Conclusão (PERF-05) | - | Pending |
| WPF-18 | P2: Conclusão (RNF-03) | - | Pending |
| WPF-19 | P2: Conclusão (RNF-01) | - | Pending |
| WPF-20 | Edge cases | - | Pending |
| WPF-21 | Edge cases | - | Pending |
| WPF-22 | P1: Decomposição (Tech Lead) | - | Pending |
| WPF-23 | P1: Decomposição (Tech Lead) | - | Pending |
| WPF-24 | P1: Decomposição (Tech Lead) | - | Pending |
| WPF-25 | P1: Decomposição (Tech Lead) | - | Pending |
| WPF-26 | P1: Decomposição (Tech Lead) | - | Pending |

**Coverage:** 26 total, 0 mapped to tasks (Tasks ainda não feito).

---

## Sources

- `docs/PRD Performance do widget.md` (2026-11-29, PM; no checkout principal, ainda não commitado) - PERF-01 a PERF-05, RNF-01 a RNF-03
- Respostas do PM (2026-12-05) às seis perguntas da spec
- Revisão do Tech Lead (2026-12-05): aprovação com seis mudanças de método e decisão de não adotar a meta provisória
- `.specs/features/widget-flutuante/measurements.md` - medida da fase 6 (161704 KiB)
- Review do PR #23 (redesenho, fase 5) - medida de 174 MB

---

## Success Criteria

- [ ] Tabela 3 × 2 de Anonymous (com Rss como contexto) preenchida e soak de 2 h dos dois builds registrado.
- [ ] Causa provável escrita com evidência.
- [ ] Dono decide a meta ou o plano de correção, registrado como AD.
