# Ajustes de uso do widget Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/widget-ajustes/design.md`
**Status**: Draft (design aprovado pelo Tech Lead, 2026-12-13)
**Approved**: 2026-12-13 - user: "Aprovo, pode implementar"
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: none - strong defaults applied; `.github/workflows/ci.yml` roda build, clippy, fmt e testes; estilo de `widget/src/model.rs` e `widget/src/persist.rs` (`#[cfg(test)]`).

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras puras (`tail`, `expiry`, `geometry`, `persist`, `model`) | unit | 1:1 com os critérios e casos de borda | `widget/src/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Ligação GTK (`view`, `tail_text`, `ui`, `capture`) | none | O container não tem tela: captura e walk no desktop | `widget/src/` | build gate only |
| Scripts, medidas, docs | none | Saída registrada em `.specs/features/widget-ajustes/` | `dev/perf/`, `docs/` | build gate only |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Fim de fase | `dev/cargo test --workspace --all-targets` |
| Build | Tasks sem teste, fim de fase | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Um PR por fase, empilhados.

A T8 não depende de nada e decide se as fases 3 e 4 existem: roda em paralelo com a fase 1, assim que o dono der o OK.

### Phase 1: Cartão (P1)

```
T1 → T2 → T3 → T4
```

### Phase 2: Sessões terminadas

```
T5 → T6 → T7
```

### Phase 3: Teste técnico de redimensionamento (para e espera o dono)

```
T8
```

### Phase 4: Redimensionar e fechar

```
T9 → T10 → T11 → T12 → T13 → T14 → T15
```

---

## Task Breakdown

### T1: Cortar o texto pelo começo

**What**: `tail::fit`, puro: devolve o texto inteiro ou `…` + o maior final que cabe.
**Where**: `widget/src/tail.rs`
**Depends on**: None
**Requirement**: AJU-02

**Done when**:

- [x] Testes: cabe inteiro; corta em começo de palavra; 200 caracteres sem espaço corta por caractere; acentos e emoji não quebram o UTF-8
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): fit the end of a session excerpt`

---

### T2: Widget de 2 linhas

**What**: `TailText`, que mede com `PangoLayout` e desenha o que `tail::fit` devolver.
**Where**: `widget/src/tail_text.rs`
**Depends on**: T1
**Requirement**: AJU-02, AJU-08

**Done when**:

- [x] Altura de **2 linhas sempre** (AD-045) e largura mínima 0
- [x] Texto puro (`set_text`), nome acessível com o texto inteiro
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): two-line excerpt widget`

---

### T3: Cartão com o botão embaixo

**What**: nova disposição do cartão de sessão com ações: `×` no topo à direita, `Abrir` numa linha própria, saída em `TailText`.
**Where**: `widget/src/view.rs`
**Depends on**: T2
**Requirement**: AJU-01, AJU-02

**Done when**:

- [x] Cartão como em `.specs/features/widget-ajustes/captures/cartao-botoes-embaixo.png`, sem `×` em `Esperando você` (conferido na captura da T4)
- [x] `Rodando` e `Pede permissão` sem mudança
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): open button below the session text`

---

### T4: Fixture de captura do cartão

**What**: fixture `cartao` (escuro, 340 px, `Esperando você` e `Terminou` com os textos do mockup) e a foto `cartao-botoes-embaixo.running.png`.
**Where**: `widget/src/capture.rs`
**Depends on**: T3
**Requirement**: AJU-01

**Done when**:

- [x] `sentinel-widget --capture cartao <png>` grava a imagem em `.specs/features/widget-ajustes/captures/cartao-botoes-embaixo.running.png`
- [x] Teste existente de fixtures continua passando
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `test(widget): capture fixture for the session card`

---

### T5: Contagem do tempo expandido

**What**: `expiry`, puro: soma o tempo expandido por `(id, state_since)` e diz quem passou de 120 s.
**Where**: `widget/src/expiry.rs`
**Depends on**: None
**Requirement**: AJU-03, AJU-04

**Done when**:

- [x] Testes com `Instant` injetado: expira aos 120 s, pausa recolhido, continua ao expandir, zera com `state_since` novo, mantém no mesmo `state_since`, `next_deadline` é o menor prazo e `None` recolhido
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): count expanded time of finished sessions`

---

### T6: Tirar a sessão expirada da lista

**What**: o `Model` usa `expiry` e `view_with` deixa de fora as expiradas.
**Where**: `widget/src/model.rs`
**Depends on**: T5
**Requirement**: AJU-03, AJU-05

**Done when**:

- [x] Testes: fora da lista, do cabeçalho e da pílula; `Nenhuma sessão ativa`; `Esperando você`, `Pede permissão` e `Rodando` nunca expiram
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): hide expired finished sessions`

---

### T7: Ligar a contagem à janela

**What**: chamar `advance` nos eventos, ao recolher e expandir e no timeout; um único timeout para `next_deadline()`, reagendado a cada `advance`, nenhum recolhido; redesenhar só quando algo expira.
**Where**: `widget/src/ui.rs`
**Depends on**: T6
**Requirement**: AJU-03, AJU-04

**Done when**:

- [x] Walk: some em 2 minutos expandido; recolhido por 3 minutos a pílula ainda conta; expandir e some 2 minutos depois — rodado em 2026-12-13 num X privado com um daemon falso que serve uma sessão em `Terminou`: a sessão sumiu entre 120 e 150 s expandida; recolhido, a pílula ainda dizia `1 termi…` após 3 min; expandir e sumir 2 min depois
- [x] `sentinel status` continua listando a sessão — o daemon falso recebeu só `GET /v1/stream` e `GET /v1/sessions`, nenhum `POST`, e continuou listando a sessão depois de ela sumir do widget
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): expire finished sessions while expanded`

---

### T8: Teste técnico de redimensionamento

**What**: protótipo descartável no desktop do dono, com o resultado escrito. Depois dele as fases 3 e 4 só seguem com a resposta do dono.
**Antes de rodar**: avisar o dono e esperar o OK para abrir janela, clicar ou mexer no widget dele. Usar um binário de teste separado, com outro app id e outro diretório de estado, sem tocar no widget instalado nem no `widget.json` dele.
**Where**: `.specs/features/widget-ajustes/spike.md`
**Depends on**: None
**Requirement**: AJU-06

**Done when**:

- [x] Janela `decorated(false)` no XWayland redimensiona pelas bordas e cantos com `begin_resize` — provado pelo dono: ele redimensionou as duas janelas do protótipo (com e sem decoração) em 2026-12-13. A entrada sintética (XTEST) não iniciava o arraste; era limitação do teste, não do produto.
- [x] Com `set_resizable(false)`, nem as bordas nem Alt+F8 mudam o tamanho — provado pelas hints: mínimo = máximo (400 × 400) quando desligado, faixa de volta quando ligado, com ~600 ms de atraso
- [x] O Pin (`_NET_WM_STATE_ABOVE`, AD-037) continua valendo depois de redimensionar e de alternar `resizable`
- [x] `notify::default-width/height` avisa o tamanho novo
- [x] Memória anônima e RSS no modo leve com a janela maximizada, anotadas: 12,1 MB anônima e 51,3 MB RSS em 2560 × 1048
- [x] O dono viu o resultado e o número de memória e mandou seguir, adiar ou só alargar: **mandou seguir**, e redimensionou as duas janelas (2026-12-13 13:39, registrado no `spike.md`)

**Tests**: none
**Gate**: build
**Commit**: `docs(widget): resize spike result`

---

### T9: Regras de tamanho e monitor

**What**: `geometry`, puro: `clamp_size`, `pick_workarea`, `resizable`.
**Where**: `widget/src/geometry.rs`
**Depends on**: None
**Requirement**: AJU-06, AJU-07, AJU-10

**Done when**:

- [x] Testes: sem valor, abaixo do mínimo, acima da área, área menor que o mínimo, monitor do ponto, ponto fora de todos, escala 2, as quatro combinações de Pin e recolhido
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): window size rules`

---

### T10: Gravar o tamanho

**What**: ler e gravar `widget-size.json`.
**Where**: `widget/src/persist.rs`
**Depends on**: T9
**Requirement**: AJU-07

**Done when**:

- [x] Testes: ida e volta; ausente, corrompido e valores extremos viram `None`; `widget.json` segue só com `x`, `y`, `collapsed`, `pinned` e não muda ao gravar o tamanho
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): persist the window size`

---

### T11: Redimensionar só na troca de modo

**What**: `paint` deixa de impor 340 × 620 a cada redesenho; abre e expande no tamanho salvo e limitado; `resize` devolve `resizable` ao valor certo; mínimo 340 × 360 só expandido.
**Where**: `widget/src/ui.rs`
**Depends on**: T10
**Requirement**: AJU-06, AJU-07, AJU-10

**Done when**:

- [x] Walk: um evento novo não muda o tamanho; recolher e expandir volta ao tamanho escolhido (rodado em 2026-12-13 num Xephyr privado `:36` com um WM mínimo que respeita `WM_NORMAL_HINTS`: com `widget-size.json` = 520×760 o widget abriu em 520×760; 12 s de eventos do daemon falso sem clique mantiveram 520×760; o chevron recolheu para a pílula de 153×45 e o arquivo continuou 520×760; clicar na pílula voltou a 520×760)
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `fix(widget): resize only when the mode changes`

---

### T12: Bordas e Pin

**What**: gesto nas bordas e cantos com `begin_resize` e cursor; o Pin liga e desliga `resizable` na hora.
**Where**: `widget/src/ui.rs`
**Depends on**: T11
**Requirement**: AJU-06

**Done when**:

- [x] Walk: Pin desligado redimensiona nos dois eixos; Pin ligado não muda por borda, canto, cabeçalho nem Alt+F8, e segue no topo (rodado em 2026-12-13 num Xephyr privado `:36` com um WM mínimo que respeita `WM_NORMAL_HINTS` e escreve `WM_STATE`/`_NET_WM_STATE`. Pin desligado: arrastes que começam a 3 px de cada borda mudam largura e altura (340×360 → 405×360 na direita, → 343 na esquerda, → 425 de altura embaixo, → 363 em cima) e o canto inferior direito muda os dois eixos; a mesma matriz com Pin ligado não muda nada (415×435 nos dez gestos), e os hint viram min = max = 415×435. Alt+F8 foi simulado com `_NET_MOVERESIZE_WINDOW` pedindo 700×900: o WM limitou ao hint e a janela ficou 415×435. O Pin escreve `_NET_WM_STATE_ABOVE` ao ligar e tira ao desligar, sem tocar no tamanho)
- [x] Margem de 8 px nos quatro lados; o gesto só reclama cliques que começam nela (mesma sessão: 3 px dentro da margem redimensiona nos quatro lados e no canto; 20 px dentro não redimensiona em nenhum deles, e o meio da janela também não. Com a lista rolada até o fim, um clique a 4 px do rodapé entrou no gesto (340×360 → 340×365 no arraste) e não virou `POST /open`, então o botão embaixo não perde o clique)
- [x] Walk: com o `Abrir` do último cartão encostado na borda de baixo, o clique abre a sessão (daemon falso em `127.0.0.1:7791` com 6 sessões em `Terminou`, janela em 340×360 e rolada até o fim: o clique na última linha do `Abrir` do `projeto-5` fez `POST /v1/sessions/s5/open`)
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): resize from the edges while unpinned`

---

### T13: Gravar ao redimensionar

**What**: gravar o tamanho (e a posição) 500 ms depois da última mudança, nunca recolhido; descarregar o pendente ao recolher e fechar.
**Where**: `widget/src/ui.rs`
**Depends on**: T12
**Requirement**: AJU-07

**Done when**:

- [x] Walk: fechar e reabrir volta o tamanho; recolher, fechar e reabrir não grava o tamanho da pílula (rodado pelo Dev III no head `19528a7`, num Xvfb com openbox: 520x760 grava e reabre igual, dois ciclos de recolher/expandir mantêm, e 600x800 e 620x820 sobrevivem a fechar e recolher 150 ms depois; repetido em 2026-12-13 com o build de `release` do worktree, num Xephyr `:36` com o WM mínimo da T12: arrastar até 505 de altura gravou `{"width":340,"height":505}`, recolher deixou o 505 gravado, expandir voltou a 340×505, fechar e reabrir também, e recolher antes de fechar gravou só `collapsed: true` sem trocar o tamanho)
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): remember the chosen size`

---

### T14: Medir a memória com saídas longas

**What**: `measure.sh` ganha sessões terminadas com saída de várias linhas; medir em 340 × 620 no modo leve e registrar em `measurements.md`.
**Where**: `dev/perf/measure.sh`
**Depends on**: T13
**Requirement**: AJU-09

**Done when**:

- [x] Anônima ≤ 25 MB e RSS ≤ 80 MB com até 3 sessões, ou o número acima levado ao dono (medido: 11,9 MB anônima e 57,3 MB RSS com 3 sessões em `Terminou` e saída longa; em `measurements.md`)
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `test(perf): measure the widget with long session output`

---

### T15: Documentar a feature

**What**: atualizar `docs/widget.md` com o cartão, a expiração e o redimensionamento, ligando o PRD e o tutorial de arquitetura.
**Where**: `docs/widget.md`
**Depends on**: T14
**Requirement**: AJU-01, AJU-03, AJU-06

**Done when**:

- [x] O texto descreve o comportamento entregue, com os valores (2 minutos, 340 × 360, `widget-size.json`)
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(widget): card, expiry and resize`

---

## Checks

**C1** - O cartão de `Terminou` é o da coluna "Proposta" de `captures/cartao-botoes-embaixo.png`: `×` ao lado do nome, `Abrir` abaixo (AJU-01, AC 1)
Proof: browser captures/cartao-botoes-embaixo.running.png

**C2** - O cartão de `Esperando você` tem `Abrir` abaixo e não tem `×` (AJU-01, AC 2)
Proof: browser captures/cartao-botoes-embaixo.running.png

**C3** - Clicar em `Abrir` chama `open` da sessão (AJU-01, AC 3)
Proof: walk - clicar em `Abrir` leva à sessão como antes

**C4** - Clicar em `×` chama `dismiss` e a sessão sai (AJU-01, AC 4)
Proof: walk - clicar em `×` tira a sessão da lista

**C5** - `Rodando` e `Pede permissão` não ganham `Abrir` nem `×` (AJU-01, AC 5)
Proof: walk - uma sessão rodando e um pedido pendente ficam como antes

**C6** - Saída que não cabe em uma linha ocupa 2 (AJU-02, AC 6)
Proof: walk - resposta de várias frases aparece em 2 linhas

**C7** - Saída maior que 2 linhas mostra o final, com `…` no começo (AJU-02, AC 7)
Proof: run unit | test tail::tests::long_text_keeps_the_end_with_a_leading_ellipsis ... ok

**C8** - Saída que cabe aparece inteira, sem `…`, dentro das duas linhas reservadas (AJU-02, AC 8, AD-045)
Proof: run unit | test tail::tests::text_that_fits_is_unchanged ... ok; run host | test tail_text::tests::a_short_text_still_reserves_two_lines --ignored ... ok (o texto cabe numa linha e o cartão reserva duas, então um cartão com saída curta tem a mesma altura de um com saída longa)

**C9** - Sem saída o cartão mostra `<Estado> · <tempo>` (AJU-02, AC 9)
Proof: run unit | test model::tests::view_lists_name_state_and_elapsed ... ok

**C10** - 200 caracteres sem espaço cortam por caractere e a janela fica com a mesma largura (AJU-02, AC 10)
Proof: run unit | test tail::tests::a_single_long_word_is_cut_by_characters ... ok

**C11** - `<b>x</b>` na saída aparece literal (AJU-08, AC 11)
Proof: walk - uma resposta com `<b>x</b>` aparece com os sinais no cartão

**C12** - Aos 120 s expandidos a sessão sai, com folga de 1 s (AJU-03, AC 1)
Proof: run unit | test expiry::tests::expires_at_120_seconds_expanded ... ok

**C13** - A expirada não entra no cabeçalho nem na pílula (AJU-03, AC 2)
Proof: run unit | test model::tests::an_expired_session_leaves_the_counts ... ok

**C14** - Expirada a última, aparece `Nenhuma sessão ativa` (AJU-03, AC 3)
Proof: run unit | test model::tests::expiring_the_last_session_shows_the_empty_message ... ok

**C15** - Recolhido, a contagem não anda (AJU-04, AC 4)
Proof: run unit | test expiry::tests::collapsed_time_does_not_count ... ok

**C16** - Ao expandir, continua de onde parou (AJU-04, AC 5)
Proof: run unit | test expiry::tests::expanding_resumes_the_count ... ok

**C17** - Evento novo zera a contagem e a sessão volta (AJU-03, AC 6)
Proof: run unit | test expiry::tests::a_new_state_since_starts_over ... ok

**C18** - Reconexão com o mesmo `state_since` mantém a contagem (AJU-03, AC 7)
Proof: run unit | test model::tests::a_snapshot_keeps_the_finished_count ... ok

**C19** - `Esperando você`, `Pede permissão` e `Rodando` não expiram (AJU-05, AC 8)
Proof: run unit | test model::tests::only_finished_sessions_expire ... ok

**C20** - A expiração não manda nada ao daemon; `sentinel status` ainda lista a sessão (AJU-03, AC 9)
Proof: walk - depois de sumir do widget, `sentinel status` mostra a sessão

**C21** - A contagem usa `Instant`, que não anda com o PC suspenso (AJU-04, AC 10)
Proof: walk - suspender o PC por 3 minutos com uma sessão recém-terminada: ao voltar ela ainda está na lista

**C22** - Pin desligado: bordas e cantos redimensionam largura e altura (AJU-06, AC 1)
Proof: walk - arrastar uma borda lateral, uma de baixo e um canto

**C23** - Pin ligado: borda, canto, cabeçalho e Alt+F8 não mudam tamanho nem posição (AJU-06, AC 2)
Proof: walk - tentar os quatro gestos com o Pin ligado

**C24** - `resizable` é verdadeiro só com Pin desligado e expandido (AJU-06, AC 3)
Proof: run unit | test geometry::tests::resizable_only_when_unpinned_and_expanded ... ok

**C25** - Sem tamanho salvo abre em 340 × 620 (AJU-06, AC 4)
Proof: run unit | test geometry::tests::no_saved_size_is_the_initial_size ... ok

**C26** - A janela não passa de 340 × 360 para baixo (AJU-10, AC 5)
Proof: walk - arrastar o canto para dentro até parar

**C27** - No mínimo, `Aprovar`, `Negar`, `Sempre`, `Abrir` e `×` aparecem sem corte horizontal (AJU-10, AC 6)
Proof: walk - no tamanho mínimo, rolar por um pedido com `Sempre` e uma sessão terminada

**C28** - Expandir volta ao tamanho escolhido (AJU-07, AC 7)
Proof: walk - redimensionar, recolher e expandir

**C29** - O tamanho é gravado até 1 s depois da última mudança (AJU-07, AC 8)
Proof: walk - redimensionar e ler `widget-size.json` 1 s depois

**C30** - Reaberto, abre no tamanho salvo (AJU-07, AC 9)
Proof: run unit | test persist::tests::size_round_trip ... ok

**C31** - Tamanho ausente ou ilegível dá 340 × 620 sem tocar `x`, `y`, `collapsed`, `pinned` (AJU-07, AC 10)
Proof: run unit | test persist::tests::a_bad_size_file_keeps_the_placement ... ok

**C32** - Tamanho fora dos limites é cortado pela área útil do monitor do ponto, ou do primário (AJU-07, AC 11)
Proof: run unit | test geometry::tests::saved_size_is_clamped_to_the_work_area ... ok

**C33** - Modo leve em 340 × 620, até 3 sessões com saída longa: anônima ≤ 25 MB, RSS ≤ 80 MB (AJU-09, AC 12)
Proof: walk - `measurements.md` com a saída do `measure.sh`

**C34** - Recolhido não grava tamanho (AJU-07, AC 13)
Proof: walk - recolher, esperar 2 s: `widget-size.json` guarda o tamanho expandido

**C35** - Gravar o tamanho não muda o `widget.json`, que um widget anterior continua lendo (AJU-07, AC 14)
Proof: run unit | test persist::tests::saving_the_size_leaves_widget_json_alone ... ok

**C36** - O gesto de redimensionar não rouba o clique do `Abrir` encostado na borda de baixo (AJU-01, AC 3)
Proof: walk - rolar até o último cartão encostar na borda de baixo e clicar em `Abrir` com o Pin desligado

---

## Handoff

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1:  T1 → T2 → T3 → T4
Phase 2:  T5 → T6 → T7
Phase 3:  T8 (em paralelo com a fase 1; fases 3 e 4 esperam o dono)
Phase 4:  T9 → T10 → T11 → T12 → T13 → T14 → T15
```
