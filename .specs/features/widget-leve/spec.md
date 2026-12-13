# Widget leve como padrão Specification

**Approved**: 2026-12-06 - user: "Spec do widget leve aprovada com dois ajustes nos defaults." (Tech Lead, decisão delegada pelo dono)

## Problem Statement

O spike `widget-performance` mostrou que o código do Sentinel custa pouco (o redesenho fica cerca de 4,6 MB de memória própria acima de um app GTK vazio) e que o peso está no caminho de desenho por GL: o widget redesenhado ocupa 35,5 MB de Anonymous e 179 MB de RSS no desktop do dono. Com `GSK_RENDERER=cairo` e o GL do GDK desligado, o mesmo widget cai para 14,0 MB e 62 MB, com transparência, cantos, animações, clique, arrasto, aprovar e negar conferidos pelo dono (o aprovar e o negar com linhas do log do daemon). O dono decidiu (AD-032) tornar essa versão leve o padrão, com opção para voltar ao modo normal, e fixou uma meta provisória a ser revista depois de um soak de 2 h da versão leve.

## Goals

- [ ] O widget abre na versão leve por padrão, sem o dono definir nenhuma variável.
- [ ] Ocioso ou com até 3 sessões, o widget leve fica com Anonymous ≤ 25 MB e RSS ≤ 80 MB no desktop do dono (AD-032).
- [ ] Um soak de 2 h da versão leve mostra que ela não cresce, e a meta é revista com esse resultado.
- [ ] Um GTK que ignore as variáveis aparece no log, e não só na memória.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| EGL só da NVIDIA (`__EGL_VENDOR_LIBRARY_FILENAMES`) | Específico desta máquina; fica como dado (Tech Lead, revisão do PR #30) |
| Extrair `sentinel-core` ou reduzir código do widget | O código do Sentinel custa ~4,6 MB; não é a causa (conclusão do spike) |
| Mudar a aparência para compensar o desenho por software | O dono conferiu a versão leve e não viu diferença |
| Medir em GPU integrada ou GTK 4.16+ | Não há essas máquinas aqui; fica como risco declarado |
| Corrigir o texto da pílula ("Nenhuma sessão") | Item próprio, decisão de produto pendente |
| Corrigir o teste instável `api::tests::posts_decision_body_and_bearer` | Com o Dev II |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Versão leve como padrão | `GSK_RENDERER=cairo` + GL do GDK desligado, aplicados pelo próprio widget | Dono, AD-032 | y |
| Meta | Anonymous ≤ 25 MB e RSS ≤ 80 MB, ociosa ou com até 3 sessões, medidas com `dev/perf/` no desktop; provisória até o soak de 2 h | Dono, AD-032 | y |
| Como desligar o GL | `GDK_DISABLE=gl` quando o GTK em execução for 4.16 ou mais novo; `GDK_DEBUG=gl-disable` abaixo disso (o host tem 4.14.5) | Tech Lead, revisão do PR #30: `GDK_DEBUG` é variável de depuração, sem garantia entre versões | y |
| Onde preparar o ambiente | Primeira coisa do `main` do `sentinel-widget`, antes de qualquer thread ou runtime, valendo também para `--capture` | Tech Lead, revisão do PR #31: `set_var` não é seguro com outras threads (unsafe no Rust 2024) | y |
| Log do renderer | Depois do map, o widget escreve no stderr uma linha com o renderer em uso | Tech Lead, revisão do PR #31 | y |
| Opção para voltar ao modo normal | Chave `widget_renderer` no `config.json` do Sentinel (`leve` por padrão, `padrao` para não definir nada), lida antes do init; config ausente ou inválido = `leve`. `SENTINEL_WIDGET_RENDERER` fica como sobreposição para teste, com prioridade sobre o config; a docs ensina o config | Tech Lead: com variável, o dono teria de editar o autostart a cada reinstalação; o config.json já guarda as preferências dele | y |
| Variáveis já definidas pelo usuário | `GSK_RENDERER` já definido é respeitado como está, e com valor diferente de `cairo` o widget não mexe no GL e o modo efetivo é `padrao`; `GDK_DEBUG` e `GDK_DISABLE` são listas separadas por vírgula: se já vierem, o widget acrescenta `gl-disable` ou `gl` sem apagar nem duplicar | Tech Lead | y |
| Formato do log | `sentinel-widget: renderer=<NomeDoTipo> modo=<leve|padrao>` no stderr, uma vez por janela mapeada | Tech Lead: confirmado | y |
| Medida de CPU | CPU média do widget leve ocioso em 5 min ≤ 1%, e registrada durante 1 min de animação (pílula expandindo e recolhendo) | Tech Lead: confirmado | y |
| Capturas do redesenho | As capturas `--capture` passam a usar a versão leve; são regeradas e comparadas com os mockups de novo | Tech Lead: confirmado | y |
| Número da próxima AD | A chave `widget_renderer`, a sobreposição por variável e o formato do log entram como a próxima AD livre na main | AD-032 é a decisão do dono no spike | n |

**Open questions:** none - as decisões do dono e do Tech Lead estão registradas; os defaults `n` ficam para o Tech Lead corrigir na revisão.

---

## User Stories

### P1: Widget leve por padrão ⭐ MVP

**User Story**: Como dono, quero que o widget abra leve sem eu configurar nada, para ter o consumo baixo no uso diário.

**Why P1**: AD-032.

**Acceptance Criteria**:

1. WHEN o `sentinel-widget` inicia com `widget_renderer` ausente ou `leve` no `config.json` e sem `SENTINEL_WIDGET_RENDERER=padrao` THEN ele SHALL definir `GSK_RENDERER=cairo` e desligar o GL do GDK antes de inicializar o GTK (LEVE-01).
2. WHERE o GTK em execução é 4.16 ou mais novo the widget SHALL desligar o GL com `GDK_DISABLE=gl`; abaixo de 4.16, com `GDK_DEBUG=gl-disable` (LEVE-02).
3. The preparação do ambiente SHALL ser a primeira coisa do `main` do `sentinel-widget`, antes de criar qualquer thread, e SHALL valer também para `--capture` (LEVE-03).
4. IF `GSK_RENDERER` já vem definido no ambiente THEN o widget SHALL mantê-lo; IF o valor for diferente de `cairo` THEN o widget SHALL não definir `GDK_DISABLE` nem `GDK_DEBUG` e o modo efetivo SHALL ser `padrao`; IF `GDK_DEBUG` ou `GDK_DISABLE` já vêm definidos THEN o widget SHALL acrescentar `gl-disable` ou `gl` à lista separada por vírgula, sem apagar nem duplicar itens (por exemplo `GDK_DEBUG=interactive` vira `interactive,gl-disable`) (LEVE-04).
5. The `GDK_BACKEND=x11` de AD-012 SHALL continuar sendo definido junto, na mesma preparação (LEVE-05).

**Independent Test**: Teste unitário da função pura que, dado o ambiente e a versão do GTK, devolve as variáveis a definir; teste que confere que o `main` chama a preparação antes de qualquer outra coisa.

---

### P1: Voltar ao modo normal ⭐ MVP

**User Story**: Como dono, quero poder voltar ao desenho padrão se a versão leve der problema numa máquina.

**Why P1**: AD-032 ("com opção para voltar ao modo normal").

**Acceptance Criteria**:

1. WHEN o `config.json` tem `widget_renderer` igual a `padrao` THEN o widget SHALL não definir `GSK_RENDERER`, `GDK_DISABLE` nem `GDK_DEBUG` (LEVE-06).
2. WHEN `SENTINEL_WIDGET_RENDERER` vem no ambiente com `leve` ou `padrao` THEN ele SHALL ter prioridade sobre o `config.json` (LEVE-22).
3. IF o `config.json` não existe, não é JSON válido ou `widget_renderer` tem outro valor THEN o widget SHALL usar `leve` (LEVE-23).
4. The `docs/widget.md` SHALL explicar como voltar ao modo normal pela chave `widget_renderer` do `config.json` (LEVE-07).

**Independent Test**: Teste da função pura com o config em `padrao`, a variável sobrepondo e config inválido.

---

### P1: Renderer visível no log ⭐ MVP

**User Story**: Como Tech Lead, quero ver no log qual renderer o widget usa, para que um GTK que ignore a variável apareça.

**Why P1**: Revisão do PR #31.

**Acceptance Criteria**:

1. WHEN a janela do widget é mapeada THEN o widget SHALL escrever no stderr `sentinel-widget: renderer=<nome do tipo do renderer> modo=<leve|padrao>` uma vez por janela (LEVE-08).
2. IF o modo é `leve` e o renderer não é `GskCairoRenderer` THEN a linha SHALL terminar com ` aviso=renderer-ignorado` (LEVE-09).

**Independent Test**: Teste unitário da função pura que monta a linha a partir do nome do tipo e do modo.

---

### P1: Meta, soak e CPU da versão leve ⭐ MVP

**User Story**: Como dono, quero a versão leve medida contra a meta, num soak de 2 h e em CPU, antes de considerá-la entregue.

**Why P1**: AD-032 (soak como critério de entrega); Tech Lead (medida de CPU).

**Acceptance Criteria**:

1. WHEN o widget leve de release está ocioso, medido com `dev/perf/measure.sh` no desktop do dono (5 execuções, 340x620) THEN a mediana SHALL ficar em Anonymous ≤ 25 MB e RSS ≤ 80 MB (LEVE-10).
2. WHEN o widget leve tem 3 sessões abertas THEN a medida SHALL ficar em Anonymous ≤ 25 MB e RSS ≤ 80 MB (LEVE-11).
3. WHEN o soak de 2 h roda com o widget leve (`dev/perf/soak.sh`, rotação de sessões, TTL 5 min) THEN o veredito sobre a Anonymous SHALL ser `estável` pela regra de 5%, com pico, inclinação e sessões criadas registrados (LEVE-12). **Substituído em 2026-12-13:** o LEVE-12 foi fechado pelos critérios da atualização do AD-032 (`.specs/STATE.md`).
4. WHEN o widget leve fica 5 min ocioso THEN a CPU média SHALL ser ≤ 1% (LEVE-13).
5. The CPU durante 1 min de animação (pílula expandindo e recolhendo) SHALL ser registrada (LEVE-14).
6. WHEN o soak termina THEN o spike SHALL propor ao dono manter ou rever a meta, registrando a decisão como AD (LEVE-15).

**Independent Test**: `measurements.md` da feature com as tabelas e o CSV do soak.

---

### P1: Segurança do clique na versão leve ⭐ MVP

**User Story**: Como dono, quero ter certeza de que aprovar e negar funcionam no widget leve, com registro.

**Why P1**: Aprovar é o caminho de segurança do produto (Tech Lead, revisão do PR #31).

**Acceptance Criteria**:

1. WHEN o dono aprova um pedido real e nega outro no widget leve instalado THEN o log do daemon SHALL mostrar um `allow` e um `deny` com `source = widget`, e as linhas SHALL ser registradas com horário e PID do widget (LEVE-16).
2. The testes atuais do widget e do daemon SHALL continuar passando sem mudança (LEVE-17).

**Independent Test**: Walk do dono com as linhas do log no `measurements.md`.

---

### P2: Capturas e documentação

**User Story**: Como dono, quero as capturas e a documentação refletindo o widget leve.

**Why P2**: O `--capture` passa pela preparação do ambiente.

**Acceptance Criteria**:

1. WHEN as capturas do redesenho são regeradas com o widget leve THEN elas SHALL continuar batendo com os mockups de `widget-interface` (LEVE-18).
2. The `docs/widget.md` SHALL descrever o modo leve, a meta de AD-032 e a linha do renderer no log (LEVE-19).

**Independent Test**: Sub-agente de telas compara as novas capturas com os mockups.

---

## Edge Cases

- IF a versão do GTK não puder ser lida THEN o widget SHALL definir as duas, `GDK_DISABLE=gl` e `GDK_DEBUG=gl-disable`, e seguir (LEVE-20).
- IF o widget leve for morto pelo sistema ou cair THEN nenhum pedido SHALL ser aprovado (garantia de WID-18 e AD-017 continua) (LEVE-21).

---

## Implicit-requirement sweep

| Dimension | Coverage |
| --------- | -------- |
| Input validation & bounds | LEVE-04, LEVE-06 (valores de ambiente) |
| Failure / partial-failure states | LEVE-09, LEVE-20, LEVE-21 |
| Idempotency / retry / duplicate handling | LEVE-08 (uma linha por janela) |
| Auth boundaries & rate limits | N/A because o widget não muda nenhuma chamada ao daemon |
| Concurrency / ordering | LEVE-03 (antes de qualquer thread) |
| Data lifecycle / expiry | N/A because nada novo é gravado em disco |
| Observability | LEVE-08, LEVE-09 |
| External-dependency failure | LEVE-02, LEVE-09 (versão do GTK) |
| State-transition integrity | LEVE-16 (aprovar/negar no modo leve) |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| LEVE-01 | P1: Leve por padrão | Fase 1 | Implemented |
| LEVE-02 | P1: Leve por padrão | Fase 1 | Implemented |
| LEVE-03 | P1: Leve por padrão | Fase 1 | Implemented |
| LEVE-04 | P1: Leve por padrão | Fase 1 | Implemented |
| LEVE-05 | P1: Leve por padrão | Fase 1 | Implemented |
| LEVE-06 | P1: Voltar ao normal | Fase 1 | Implemented |
| LEVE-07 | P1: Voltar ao normal | Fase 3 | Implemented |
| LEVE-08 | P1: Renderer no log | Fase 1 | Implemented |
| LEVE-09 | P1: Renderer no log | Fase 1 | Implemented |
| LEVE-10 | P1: Meta, soak e CPU | Fase 2 | Implemented |
| LEVE-11 | P1: Meta, soak e CPU | Fase 2 | Implemented |
| LEVE-12 | P1: Meta, soak e CPU | - | Closed (Tech Lead, 2026-12-13; AD-032) |
| LEVE-13 | P1: Meta, soak e CPU | Fase 2 | Implemented |
| LEVE-14 | P1: Meta, soak e CPU | Fase 2 | Implemented |
| LEVE-15 | P1: Meta, soak e CPU | Fase 3 | Pending (falta a confirmação do dono) |
| LEVE-16 | P1: Segurança do clique | Fase 2 | Implemented |
| LEVE-17 | P1: Segurança do clique | - | Pending |
| LEVE-18 | P2: Capturas e docs | - | Pending |
| LEVE-19 | P2: Capturas e docs | Fase 3 | Implemented |
| LEVE-20 | Edge cases | Fase 1 | Implemented |
| LEVE-21 | Edge cases | - | Pending |
| LEVE-22 | P1: Voltar ao normal | Fase 1 | Implemented |
| LEVE-23 | P1: Voltar ao normal | Fase 1 | Implemented |

**Coverage:** 23 total, 0 mapped to tasks.

---

## Sources

- `.specs/features/widget-performance/measurements.md` (PRs #29–#31) - números, conclusão e plano de correção (opção 1)
- AD-032 (PR #31) - decisão do dono: versão leve como padrão e meta provisória
- Revisões do Tech Lead nos PRs #30 e #31 - `GDK_DISABLE` no 4.16+, preparação no início do `main`, renderer no log, aprovar/negar com registro, soak e CPU
- `widget/src/main.rs`, `widget/src/ui.rs:15-16` @ main `a2882ca` - hoje só `GDK_BACKEND=x11` é definido, dentro de `ui::run`
- Revisão do Tech Lead da spec (2026-12-06): config.json, listas do GDK, fallback com as duas variáveis
- `src/config.rs` - `Config::load` lê `$XDG_CONFIG_HOME/sentinel/config.json`
- Host: `libgtk-4-1` 4.14.5

---

## Success Criteria

- [ ] Widget leve instalado por padrão, dentro da meta de AD-032, com soak de 2 h estável e CPU ociosa ≤ 1%.
- [ ] Aprovar e negar no widget leve registrados no log do daemon.
- [ ] Meta revista e registrada como AD depois do soak.
