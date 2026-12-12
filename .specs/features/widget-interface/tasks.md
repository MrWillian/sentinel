# Interface do widget Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/widget-interface/design.md`
**Status**: Approved
**Approved**: 2026-12-02 - user: "Tasks aprovadas, pode repassar a spec e as instruções ao Dev II"
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`
**Run host**: `dev/cargo test --workspace --all-targets -- --ignored 2>&1` (precisa de display; roda no host, não no container)

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: none (sem `AGENTS.md`, `CONTRIBUTING.md` ou CI) - strong defaults applied; estilo de `widget/src/model.rs`, `widget/src/persist.rs` (`#[cfg(test)]`) e `tests/install.rs`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Camada pura do widget (`model.rs`, `persist.rs`, `capture.rs` fixtures, `style.css` como texto) | unit | Todos os ramos; 1:1 com os ACs; sem display | `widget/src/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Instalador | integration | Ícone instalado, `Icon=`, remoção no uninstall, idempotência | `tests/install.rs` | `dev/cargo test --workspace --all-targets` |
| Montagem GTK (`view.rs`, `ui.rs`, `capture::run`) | none | Captura comparada com o mockup pelo sub-agente de telas + walk no GNOME 46 | `captures/*.running.png` | `sentinel-widget --capture` |
| Spike, assets, docs, medidas | none | Build gate | - | build gate only |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tarefas só com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Tarefas com testes de integração | `dev/cargo test --workspace --all-targets` |
| Build | Fim de fase, GTK, assets, docs | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Phases are ordered and run sequentially - each phase completes before the next begins, and tasks within a phase execute in order.

### Phase 1: Spike da captura

```
T1
```

### Phase 2: ViewModel

```
T2 → T3 → T4 → T5 → T6
```

### Phase 3: Telas GTK

```
T7 → T8 → T9 → T10
```

### Phase 4: Captura e ícone

```
T11 → T12 → T13
```

### Phase 5: Fechamento

```
T14 → T15 → T16
```

---

## Task Breakdown

### T1: Spike do PNG em escala 2

**What**: Provar no host (GNOME 46, XWayland) que uma janela GTK4 de teste de 340×620 lógicos, renderizada com `WidgetPaintable` → `render_texture` → `save_to_png` e `GDK_SCALE=2`, gera um PNG de 680×1240 com o conteúdo da janela; registrar comandos, tamanho obtido e limitações em `spike.md`.
**Where**: `.specs/features/widget-interface/spike.md`
**Depends on**: None
**Reuses**: AD-012 (XWayland)
**Requirement**: UIW-30

**Done when**:

- [x] `spike.md` diz o tamanho do PNG obtido, se o tema forçado (claro/escuro) aparece e o que precisou para a janela estar mapeada
- [x] Se o PNG não sair em escala 2, o `spike.md` diz a alternativa e a T11 é ajustada antes de começar a Fase 2
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(spike): render the widget window to a 2x png`

---

### T2: Cabeçalho, grupos e tons

**What**: `HeaderView` (ponto conectado/caído, `N sessões`/`1 sessão`, `Daemon parado`, alfinete), `GroupView` com títulos em maiúsculas na ordem fixa e grupos vazios omitidos, `Tone` e `icon_name` por estado; `Model::view(now, connected, pinned)`.
**Where**: `widget/src/model.rs`
**Depends on**: None
**Reuses**: `state_rank`, `state_label`
**Requirement**: UIW-03, UIW-05, UIW-19, UIW-20

**Done when**:

- [x] Testes: ordem dos grupos com os quatro estados; grupo vazio omitido; quatro tons e quatro ícones distintos; `1 sessão`/`3 sessões`; conectado e caído
- [x] Testes atuais de ordem (WID-06) sem mudança
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): header and grouped view model`

---

### T3: Linha da sessão e ações

**What**: `SessionView.subtitle` (`<Estado> · <tempo>` ou `"<snippet>"`), `actions` por estado (`Abrir` em Esperando você e Terminou; `×` só em Terminou) com tooltip `Abrir sessão`/`Dispensar`.
**Where**: `widget/src/model.rs`
**Depends on**: T2
**Reuses**: `format_elapsed`, `session_actions`
**Requirement**: UIW-04, UIW-24, UIW-25, UIW-26

**Done when**:

- [x] Testes por estado: subtítulo e botões; Esperando você sem `×`; tooltips
- [x] Asserções antigas de `Abrir sessão`/`Dispensar` como rótulo atualizadas para tooltip (AD-019), e nenhuma outra
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): session row subtitle and short actions`

---

### T4: Card do pedido

**What**: `RequestView.lines` (uma `CodeLine` por linha do `body`, ferramenta marcada na primeira, `⚠ fora do sandbox` com `warning`), `subtitle` `Pede permissão · <tempo desde created_at>`, botões `Aprovar` (suggested), `Negar` (destructive), `Sempre` (sem destaque, só com `can_always`, tooltip `Sempre permitir: <regra>`), um card por pedido em ordem de chegada, `Já resolvido` no lugar dos botões.
**Where**: `widget/src/model.rs`
**Depends on**: T3
**Reuses**: `RequestView::from_pending`
**Requirement**: UIW-07, UIW-08, UIW-09, UIW-10, UIW-11, UIW-35, UIW-36

**Done when**:

- [x] Testes: corpo de 1 e de 3 linhas; aviso de sandbox marcado; estilos e rótulos dos botões; `Sempre` ausente sem `can_always`; tooltip com a regra; dois pedidos em ordem; `Já resolvido`
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): request card view model`

---

### T5: Pílula

**What**: `PillView`: partes não zero com singular/plural e pendentes em negrito; tom `Warning` com pendente, `Success` só com rodando, `Neutral` com `Nenhuma sessão`.
**Where**: `widget/src/model.rs`
**Depends on**: T4
**Reuses**: contagens atuais da pílula
**Requirement**: UIW-12, UIW-13, UIW-14, UIW-15

**Done when**:

- [x] Testes para (1,1), (2,0), (0,1), (0,2), (0,0)
- [x] Asserção antiga `N pendentes · M rodando` atualizada (AD-023), e nenhuma outra
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): pill text and urgency tone`

---

### T6: Alfinete persistido

**What**: `Placement.pinned` com padrão `true` para arquivo sem o campo.
**Where**: `widget/src/persist.rs`
**Depends on**: T5
**Reuses**: `load`, `save`
**Requirement**: UIW-21, UIW-22

**Done when**:

- [x] Testes: ida e volta com `pinned: false`; arquivo antigo sem o campo → `true`; testes de arquivo corrompido (WSEC-21) sem mudança
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): persist the pin state`

---

### T7: CSS com cores do tema

**What**: `widget/src/style.css` (espaçamentos 4/8/12/16, raio, bloco mono, ponto, borda do card de pedido) só com cores nomeadas; teste que lê o arquivo e falha com hexa, `rgb(`, `rgba(` ou espaçamento fora da escala de 4 px.
**Where**: `widget/src/style.css`
**Depends on**: None
**Reuses**: -
**Requirement**: UIW-06, UIW-18

**Done when**:

- [x] Teste do CSS passa e falharia com `color: #fff` ou `margin: 6px`
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): theme-only stylesheet`

---

### T8: Janela expandida

**What**: `view::build` monta cabeçalho, grupos, linhas, cards de pedido, bloco mono, botões com tooltip e nome acessível, e `adw::StatusPage` vazio com o ícone do app.
**Where**: `widget/src/view.rs`
**Depends on**: T7
**Reuses**: `ViewModel` das T2–T5
**Requirement**: UIW-01, UIW-02, UIW-23

**Done when**:

- [ ] Compila e é chamada pela T10; telas comparadas na T14
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): adwaita expanded view`

---

### T9: Pílula GTK

**What**: `view::build_pill` com ponto do tom, partes em negrito/normal, borda de aviso com pendente; clique expande.
**Where**: `widget/src/view.rs`
**Depends on**: T8
**Reuses**: `PillView`
**Requirement**: UIW-12, UIW-13, UIW-16

**Done when**:

- [ ] Compila e é chamada pela T10; telas comparadas na T14
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): adwaita pill`

---

### T10: Ligar a UI

**What**: `ui.rs` troca `paint` por `view::build`/`build_pill`, carrega o CSS, usa `adw::StyleManager` seguindo o sistema, largura 340, alfinete alterna `_NET_WM_STATE_ABOVE` e grava `pinned`; mantém envio do `seen`, ações e `Daemon parado` do endurecimento.
**Where**: `widget/src/ui.rs`
**Depends on**: T9
**Reuses**: `raise_above`, `x11_xid`, `send_decision`, `api::seen`
**Requirement**: UIW-17, UIW-21

**Done when**:

- [ ] Walk: alternar tema claro/escuro do GNOME com o widget aberto troca na hora; alfinete desligado deixa o navegador ficar por cima, ligado volta ao topo
- [x] Testes do endurecimento (`tests/widget_audit.rs`, `widget_fallback.rs`) sem mudança
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): wire the redesigned view`

---

### T11: Modo `--capture`

**What**: `capture::fixture(name)` com os dados das capturas (`expandido-claro`, `expandido-escuro`, `recolhido-pendente`, `recolhido-rodando` e `recolhido-pilula`, que desenha as duas pílulas como a captura) e `capture::run` + argumento em `main.rs`, conforme o `spike.md`. A janela usa `set_size_request` (o `default_size` não segura a altura). Depois do `map`, tenta a cada 50 ms, no máximo 2 s, até largura e altura serem maiores que zero; se não alocar, sai com código diferente de zero e uma mensagem. `snapshot(largura * scale_factor, altura * scale_factor)` grava a janela (340×620 vira 680×1240). Esse bitmap é composto no centro de um canvas branco do tamanho da fixture: 760×1240 no expandido (40 px de branco de cada lado) e 520×280 na pílula. O PNG gravado é o canvas.
**Where**: `widget/src/capture.rs`
**Depends on**: None
**Reuses**: `view::build`, `view::build_pill`
**Requirement**: UIW-30

**Done when**:

- [x] Testes: cada fixture existe, tem o tema e o tamanho da captura correspondente e os textos do mockup (`api-server`, `npm run test -- --coverage`, `12 min`…); nome desconhecido → `None`
- [x] No host, `--capture` grava o PNG e sai 0 sem daemon rodando
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): --capture mode with fixed fixtures`

---

### T12: Ícone na janela

**What**: Copiar `docs/assets/icone-sentinel.svg` e `icone-sentinel-128.png` sem alteração para `widget/assets/`, embutir com `include_bytes!` e usar como ícone da janela e do `StatusPage`.
**Where**: `widget/assets/sentinel.svg`
**Depends on**: T11
**Reuses**: -
**Requirement**: UIW-27, UIW-29

**Done when**:

- [x] `cmp` dos dois arquivos com os de `docs/assets/` sem diferença
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): app icon`

---

### T13: Instalador com ícone

**What**: `sentinel install` copia o SVG para `$XDG_DATA_HOME/icons/hicolor/scalable/apps/sentinel.svg` e o PNG para `.../128x128/apps/sentinel.png`, e escreve `Icon=sentinel` no `.desktop`; `uninstall` remove os dois.
**Where**: `src/installer/autostart.rs`
**Depends on**: T12
**Reuses**: `desktop_text`, padrão de `installer/systemd.rs`
**Requirement**: UIW-28

**Done when**:

- [x] Testes: install cria os dois arquivos e a linha `Icon=sentinel`; segundo install não duplica; uninstall remove
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(install): install the app icon and reference it in autostart`

---

### T14: Capturas de verificação

**What**: Rodar `sentinel-widget --capture` no host e salvar `captures/expandido-claro.running.png`, `captures/expandido-escuro.running.png` e `captures/recolhido-pilula.running.png` no tamanho das capturas (760×1240 e 520×280).
**Where**: `.specs/features/widget-interface/captures/expandido-claro.running.png`
**Depends on**: None
**Reuses**: T11
**Requirement**: UIW-01, UIW-02, UIW-12, UIW-13

**Done when**:

- [x] Três PNGs gerados pelo `--capture`, com o tamanho exato da captura correspondente
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): running captures of the redesigned widget`

---

### T15: Medidas e dependências

**What**: Medir RSS e CPU ociosa do widget aberto como em `widget-flutuante/verification.md` da fase 6, comparar, conferir `ldd`/`cargo tree` sem biblioteca de UI nova; registrar em `verification.md`.
**Where**: `.specs/features/widget-interface/verification.md`
**Depends on**: T14
**Reuses**: método da fase 6
**Requirement**: UIW-32, UIW-33

**Done when**:

- [ ] RSS e CPU antes/depois registrados; diferença dentro da medida da fase 6
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): widget redesign resource measurements`

---

### T16: Documentação do redesenho

**What**: Atualizar `docs/widget.md` com o novo visual (estados, cores, pílula, alfinete, ponto, `--capture`, ícone, AD-019 a AD-026) e incluir em `docs/` o `PRD Interface do widget.md` e a pasta `Sentinel Widget — Redesenho-png/`, copiados sem mudança do checkout principal (`/home/will-cavern/orca/projects/sentinel/docs/`), com o `docs/assets/` do ícone, e links a partir de `docs/widget.md`.
**Where**: `docs/widget.md`
**Depends on**: T15
**Reuses**: `design.md`, AD-019 a AD-026
**Requirement**: UIW-27

**Done when**:

- [x] `docs/widget.md` descreve o novo visual e cita AD-019 a AD-026, com uma das capturas `.running.png`
- [x] PRD, mockups e ícone em `docs/` idênticos aos de origem
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs: widget interface redesign`

---

### T17: Centralizar os ícones nos alvos

**What**: Alinhar o alfinete e a seta ao centro vertical do cabeçalho, junto do título, e centralizar o ícone de estado (relógio, check, triângulo) dentro do quadrado de 40 px dos cards. Sem mudar o tamanho do alvo nem a grade de 4/8/12 px.
**Where**: `widget/src/view.rs`
**Depends on**: T16
**Reuses**: `tone_icon`, `header`
**Requirement**: UIW-37

**Done when**:

- [x] Ponto, título, contagem, alfinete e seta compartilham o mesmo centro vertical
- [x] Ícone de estado a 16 px no centro exato do quadrado de 40 px, nos quatro tons
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `fix(widget): centre the header and state icons`

---

### T18: Pílula com largura própria e janela que redimensiona

**What**: Dar à pílula a largura do próprio conteúdo (`halign` início, sem `hexpand`) e fazer a janela assumir a medida natural dela ao recolher, voltando a 340×620 ao expandir. Preservar x/y e o alfinete nos dois sentidos.
**Where**: `widget/src/view.rs`, `widget/src/ui.rs`
**Depends on**: T17
**Reuses**: `build_pill`, `paint`
**Requirement**: UIW-38

**Done when**:

- [x] Recolhido: janela com a largura e altura naturais da pílula, sem listras nem texto picado
- [x] Expandido: janela de volta a 340×620 na mesma origem
- [x] x/y e `pinned` iguais antes e depois de recolher/expandir
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `fix(widget): size the window to the collapsed pill`

---

### T19: Corpo grande no bloco mono, na largura útil

**What**: Trocar a linha do bloco mono de uma `Box` horizontal (ferramenta + texto) por um único `Label` que quebra na largura útil do card, mantendo `WordChar`, sem elipse. Ferramenta em destaque por atributo Pango aplicado no `map`, quando as cores do tema já resolvem.
**Where**: `widget/src/view.rs`
**Depends on**: T18
**Reuses**: `code_line`, `mono_label`
**Requirement**: UIW-39

**Done when**:

- [x] JSON grande de `AskUserQuestion` ocupa 340 px menos o padding, quebrando por palavra e por caractere
- [x] Card cresce na vertical; área com rolagem vertical
- [x] Nada de reticências (AD-020)
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `fix(widget): give the mono block the full card width`

---

### T20: Alfinete clicável e sempre no topo confiável

**What**: Tirar o `GtkWindowHandle` que embrulhava o corpo inteiro (engolia o clique do alfinete) e deixar um handle só sobre o ponto, o título e a contagem. Repetir o pedido `_NET_WM_STATE_ABOVE` depois do foco que o clique provoca, porque o Mutter regrava o estado e a primeira mensagem se perde.
**Where**: `widget/src/view.rs`, `widget/src/ui.rs`
**Depends on**: T19
**Reuses**: `header`, `set_above`, `connect_map`
**Requirement**: UIW-40

**Done when**:

- [x] Clique no alfinete alterna o estado, grava `pinned` em `widget.json` e adiciona/remove `_NET_WM_STATE_ABOVE`
- [x] Continua funcionando depois do redraw e depois de recolher/expandir
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `fix(widget): keep the pin clickable and always-on-top`

---

### T21: Ponto do daemon cai quando o daemon para

**What**: Fazer o `GET /v1/stream` terminar no shutdown do daemon (`watch` de parada no `select!`), porque o shutdown gracioso esperava a stream aberta e o processo não morria. Repintar quando `down` muda, para o ponto e `Daemon parado` acompanharem o stream.
**Where**: `src/daemon/stream.rs`, `widget/src/ui.rs`, `tests/widget_stream.rs`, `tests/common/mod.rs`
**Depends on**: T20
**Reuses**: `App::shutdown`, `ClientGuard`
**Requirement**: UIW-41

**Done when**:

- [x] Daemon com stream aberta sai no `SIGTERM`; teste de integração falha sem a correção
- [x] Stream aberta: ponto na cor de conectado; daemon morto: tom de desconectado e `Daemon parado` em segundos
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `fix(daemon): close the stream on shutdown`

---

## Checks

**C1** - Tema claro com Pede permissão e Rodando bate com o mockup (UIW-01, P1 Lista AC 1)
Proof: browser captures/expandido-claro.running.png

**C2** - Tema escuro com os quatro estados bate com o mockup (UIW-02, P1 Lista AC 2)
Proof: browser captures/expandido-escuro.running.png

**C3** - Grupos na ordem fixa, vazios omitidos (UIW-03, P1 Lista AC 3)
Proof: run unit | test model::tests::groups_follow_fixed_order_and_skip_empty ... ok

**C4** - Subtítulo `<Estado> · <tempo>` ou trecho entre aspas (UIW-04, P1 Lista AC 4)
Proof: run unit | test model::tests::session_subtitle_per_state ... ok

**C5** - Quatro estados com ícone e tom distintos (UIW-05, P1 Lista AC 5)
Proof: run unit | test model::tests::each_state_has_distinct_icon_and_tone ... ok

**C6** - CSS só com espaçamentos múltiplos de 4 px (UIW-06, P1 Lista AC 6)
Proof: run unit | test style_tests::spacing_is_a_multiple_of_four ... ok

**C7** - Uma linha mono por linha do corpo, ferramenta marcada (UIW-07, P1 Pedido AC 1)
Proof: run unit | test model::tests::request_body_becomes_code_lines ... ok

**C8** - `⚠ fora do sandbox` marcado como aviso (UIW-08, P1 Pedido AC 2)
Proof: run unit | test model::tests::sandbox_line_is_a_warning ... ok

**C9** - `Aprovar` suggested, `Negar` destructive, `Sempre` neutro (UIW-09, P1 Pedido AC 3)
Proof: run unit | test model::tests::request_buttons_styles_and_labels ... ok

**C10** - `Sempre` só com `can_always`, tooltip `Sempre permitir: <regra>` (UIW-10, P1 Pedido AC 4)
Proof: run unit | test model::tests::always_button_has_full_tooltip ... ok

**C11** - Card mostra `Pede permissão · <tempo desde a chegada>` (UIW-11, P1 Pedido AC 5)
Proof: run unit | test model::tests::request_subtitle_counts_from_arrival ... ok

**C12** - Pílula com pendente bate com a de cima do mockup (UIW-12, P1 Pílula AC 1)
Proof: browser captures/recolhido-pilula.running.png

**C13** - Pílula só rodando bate com a de baixo do mockup (UIW-13, P1 Pílula AC 2)
Proof: run unit | test model::tests::pill_tone_success_when_only_running ... ok

**C14** - Só contagens não zero, singular/plural (UIW-14, P1 Pílula AC 3)
Proof: run unit | test model::tests::pill_text_omits_zero_and_pluralizes ... ok

**C15** - `Nenhuma sessão` só sem sessão visível, tom neutro (UIW-15, P1 Pílula AC 4, AD-036)
Proof: run unit | test model::tests::pill_says_no_session_only_when_none_is_visible ... ok; run unit | test model::tests::pill_ignores_a_dismissed_session ... ok

**C16** - Clique na pílula expande (UIW-16, P1 Pílula AC 5)
Proof: walk - widget recolhido, clique na pílula abre a janela expandida

**C17** - Troca de tema na hora (UIW-17, P1 Tema AC 1)
Proof: walk - alternar claro/escuro nas Configurações do GNOME com o widget aberto troca o visual sem reiniciar

**C18** - CSS sem cor fixa (UIW-18, P1 Tema AC 2)
Proof: run unit | test style_tests::stylesheet_uses_only_theme_colors ... ok

**C19** - Selo `1 sessão`/`N sessões` (UIW-19, P1 Cabeçalho AC 3)
Proof: run unit | test model::tests::header_counts_sessions ... ok

**C20** - Ponto azul conectado; cinza e `Daemon parado` caído (UIW-20, P1 Cabeçalho AC 4)
Proof: run unit | test model::tests::header_reflects_connection ... ok

**C21** - Alfinete alterna o topo e grava o estado (UIW-21, P1 Cabeçalho AC 5)
Proof: walk - alfinete desligado: o navegador fica por cima e o ícone fica cinza; ligado: o widget volta ao topo e o ícone fica azul; `widget.json` muda `pinned`

**C22** - Sem estado gravado, alfinete ligado (UIW-22, P1 Cabeçalho AC 7)
Proof: run unit | test persist::tests::pinned_defaults_to_true ... ok

**C23** - Vazio mostra `Nenhuma sessão ativa` com o ícone (UIW-23, P2 AC 1)
Proof: run unit | test model::tests::empty_view_message ... ok

**C24** - `Abrir` em Esperando você e Terminou (UIW-24, P2 AC 2)
Proof: run unit | test model::tests::open_on_waiting_and_finished ... ok

**C25** - `×` só em Terminou (UIW-25, P2 AC 4)
Proof: run unit | test model::tests::dismiss_only_on_finished ... ok

**C26** - Tooltips `Dispensar` e `Abrir sessão` (UIW-26, P2 AC 5)
Proof: run unit | test model::tests::session_action_tooltips ... ok

**C27** - Ícone do app sem alteração no repositório (UIW-27, P2 Ícone AC 1)
Proof: `cmp widget/assets/sentinel.svg docs/assets/icone-sentinel.svg && cmp widget/assets/sentinel-128.png docs/assets/icone-sentinel-128.png`

**C28** - `.desktop` com `Icon=sentinel` e ícone instalado (UIW-28, P2 Ícone AC 2)
Proof: run unit | test install_writes_icon_and_desktop_icon_line ... ok

**C29** - Janela usa o ícone do app (UIW-29, P2 Ícone AC 3)
Proof: walk - o ícone do Sentinel aparece no alternador de janelas (Alt+Tab) para o widget

**C30** - Fixtures do `--capture` com tema, tamanho e textos do mockup (UIW-30, P1 Captura AC 1)
Proof: run unit | test capture::tests::fixtures_match_the_mockups ... ok

**C31** - Testes atuais passam, mudando só rótulos e pílula (UIW-31, P1 Não regressão AC 2)
Proof: `git diff --exit-code origin/main -- tests/widget_audit.rs tests/widget_fallback.rs tests/widget_stream.rs tests/widget_sessions.rs tests/decision_route.rs && dev/cargo test --workspace --all-targets`

**C32** - RSS e CPU dentro da fase 6 (UIW-32, P1 Não regressão AC 3)
Proof: walk - RSS e CPU ociosa do widget aberto registrados em verification.md dentro da medida da fase 6

**C33** - Sem dependência de UI nova (UIW-33, P1 Não regressão AC 4)
Proof: `! git diff origin/main -- widget/Cargo.toml | grep -E '^\+[a-z]' | grep -vE '^\+(gtk4|libadwaita|gdk4-x11) '`

**C34** - Nome longo cortado com `…` (UIW-34, Edge 1)
Proof: walk - sessão com nome de 60 caracteres aparece numa linha terminada em `…`

**C35** - Um card por pedido, em ordem de chegada (UIW-35, Edge 2)
Proof: run unit | test model::tests::one_card_per_request_in_arrival_order ... ok

**C36** - `Já resolvido` no lugar dos botões (UIW-36, Edge 3)
Proof: run unit | test model::tests::resolved_notice_replaces_buttons ... ok

**C37** - Alfinete, seta e ícone de estado centrados (UIW-37, Fase 6 AC 1)
Proof: browser captures/expandido-escuro.running.png - o alfinete, a seta, o ponto e o título dividem o centro vertical; o ícone de estado fica no centro do quadrado

**C38** - Pílula recolhida limpa e com largura própria (UIW-38, Fase 6 AC 2)
Proof: walk - recolher pela seta deixa a janela com a largura da pílula, texto inteiro e sem listras; expandir volta a 340×620 na mesma origem, com o alfinete igual

**C39** - Corpo grande ocupa a largura útil (UIW-39, Fase 6 AC 3)
Proof: walk - pedido `AskUserQuestion` com JSON grande aparece em toda a largura do card, quebrando por palavra e por caractere, sem espremer a coluna

**C40** - Alfinete funciona depois do redraw e do recolher (UIW-40, Fase 6 AC 4)
Proof: walk - clique no alfinete grava `pinned`, muda `_NET_WM_STATE_ABOVE` (conferido com `xprop`) e continua valendo depois de um redraw e de recolher/expandir

**C41** - Ponto cai quando o daemon para (UIW-41, Fase 6 AC 5)
Proof: run unit | test daemon_stops_with_an_open_stream ... ok; walk - ponto muda de tom e `Daemon parado` aparece em segundos após parar o daemon, e volta ao tom de conectado quando ele sobe

**C42** - Alfinete ligado trava a posição (UIW-21, P1 Cabeçalho AC 6, AD-029)
Proof: run host | test view::tests::a_pinned_header_has_no_window_handle --ignored ... ok (precisa de display; percorre a árvore do cabeçalho e reprova se achar `GtkWindowHandle` com o alfinete ligado); run unit | test view::tests::the_pin_locks_the_drag_area ... ok

**C43** - `×` do cabeçalho grava a posição e encerra o widget (UIW-43, P1 Cabeçalho AC 8 e 9, AD-030)
Proof: run unit | test ui::tests::closing_persists_the_three_fields_and_ends_the_widget ... ok — cobre o helper `close_widget` e não o caminho real do `close_request` (o handler passa um `end` vazio, então a ligação com a janela não é exercitada); tooltip e nome acessível `Fechar o widget` em `widget/src/view.rs:213-217`, distintos de `Dispensar` do card

**C44** - Instância única: relançar apresenta a janela existente (UIW-44, P1 Cabeçalho AC 10, AD-031)
Proof: walk - em 2026-12-06, Dev II, binário de debug de `e17328b`: com o widget aberto, um segundo `sentinel-widget` deixou `xwininfo -root -children | grep -c Sentinel` = 1 e `pgrep -f target/debug/sentinel-widget` = 1 PID; o guard `active_window()` é idêntico ao da `main` (`git diff e17328b origin/main -- widget/src/ui.rs` vazio nesse trecho). Detalhe e ressalvas em `verification.md`, seção "Instância única". O item do `xprop` contra o `widget.json` não foi medido nessa rodada

**C45** - Abrir pelo worktree do Orca e resume só com o `claude` conhecido e ausente (UIW-42, P2 AC 3, AD-028)
Proof: run unit | test focus::tests::a_live_claude_process_is_never_resumed_a_second_time ... ok; run unit | test focus::tests::a_reused_pid_is_not_a_live_claude ... ok; run unit | test focus::tests::a_gone_claude_process_may_be_resumed ... ok; run unit | test focus::tests::a_session_without_a_known_claude_only_shows_the_notice ... ok; run unit | test daemon::state::tests::a_pid_that_does_not_match_the_recheck_leaves_the_session_without_one ... ok; run unit | test hook::tests::the_body_carries_the_claude_pid_and_starttime_from_the_chain ... ok; run unit | test focus::tests::only_gnome_terminal_counts_as_a_terminal ... ok — prova o passo 3 e o limite do `gnome-terminal`; a rodada da suíte completa no PR #36 deu 32 de 33 execuções limpas

**C46** - Pílula conta esperando e terminou, com o tom certo e no máximo 340 px (UIW-14, P1 Pílula AC 6, AD-036)
Proof: run unit | test model::tests::pill_counts_waiting_and_finished_with_the_right_tone ... ok; run unit | test model::tests::pill_drops_finished_whole_when_four_parts_do_not_fit ... ok; run unit | test model::tests::pill_drops_running_too_when_the_rest_still_does_not_fit ... ok; run unit | test model::tests::pill_never_drops_pending_or_waiting ... ok; run host | test view::tests::the_pill_stays_within_the_expanded_width --ignored ... ok (precisa de display; carrega o `style.css` como o app, mede a pílula que o modelo produz para as quatro contagens, reprova acima de 340 px e confere que o texto completo chega ao tooltip — a asserção do tooltip falha se o `set_tooltip_text` for removido; o teto de caracteres sozinho já seguraria a largura, então a escada em si é provada pelos testes de unidade). A captura `captures/recolhido-pilula.running.png` NÃO prova este check: ela mostra só os dois casos do mockup e serve para confirmar que esse caso não mudou.

**C47** - O pin mantém o `_NET_WM_STATE_ABOVE` pela conexão compartilhada, sem timers (UIW-14, P1 Cabeçalho AC 6 e 7, AD-037)
Proof: run unit | test x11::tests::the_pin_decides_and_the_current_state_only_says_what_is_missing ... ok; run unit | test x11::tests::the_pin_waits_until_the_window_is_managed ... ok; run unit | test x11::tests::only_a_lost_connection_is_worth_dropping_the_connection ... ok; run unit | test x11::tests::the_saved_position_is_restored_only_when_it_did_not_take ... ok; run host | test x11::tests::becoming_managed_is_reported_so_the_pin_waits_for_it --ignored ... ok; run host | test x11::tests::a_state_write_by_someone_else_reaches_the_watch --ignored ... ok; run host | test x11::tests::a_write_queued_during_a_reply_still_reaches_the_watch --ignored ... ok; run host | test x11::tests::the_watch_and_the_pin_come_back_after_a_reconnect --ignored ... ok; run unit | test log::tests::a_line_is_appended_to_the_state_file ... ok; run unit | test log::tests::a_big_file_rotates_once_and_a_new_one_starts ... ok. Os testes de host precisam de display e, cada um, da sua própria invocação (o GTK inicializa uma vez por processo). O walk do dono no próximo login fecha a prova do bug original: widget do autostart sem foco, pin ligado, `_NET_WM_STATE_ABOVE` presente, janela no `x`/`y` do `widget.json` e o pedido no `widget.log` — o diagnóstico de 2026-12-11 mostrou que a mensagem não saía do processo, e o caso dele não se reproduz reiniciando o widget.

---

## Handoff

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Dívidas

Abertas no code review do Tech Lead do PR #24 (2026-12-06). Nenhuma bloqueia o merge; ficam registradas para uma rodada futura.

1. **`worktree_by_path` aborta a lista por uma entrada sem `path`** — em `src/focus.rs`, o `?` em `worktree.get("path")?` sai da função inteira quando um item do `worktree ps --json` não tem `path`. Trocar por `continue`, como já é feito com o `worktreeId`, para uma entrada estranha não esconder as demais.
2. **`x-terminal-emulator` recebe opções do `gnome-terminal`** — o fallback passa `--working-directory` e `--`, que só o `gnome-terminal` entende. Num `xterm` o spawn funciona, nada abre e o resultado ainda diz `Terminal`. Limitar o resume ao `gnome-terminal` ou tratar `x-terminal-emulator` como "sem terminal".
3. **`set_above` e `place` abrem uma conexão X11 por chamada** — cada ativação agenda três, então são três conexões por evento. Guardar uma conexão reaproveitada. Conversa com o spike de memória da fase 6.
4. **O timer do `resize` não é cancelado** — o `timeout_add_local_once` de 50 ms que desliga o `resizable` não tem o `SourceId` guardado; dois resizes seguidos deixam o timer do primeiro desligar o `resizable` no meio do segundo. Guardar o `SourceId` e cancelar o anterior antes de agendar o novo.

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6

Phase 1:  T1
Phase 2:  T2 → T3 → T4 → T5 → T6
Phase 3:  T7 → T8 → T9 → T10
Phase 4:  T11 → T12 → T13
Phase 5:  T14 → T15 → T16
Phase 6:  T17 → T18 → T19 → T20 → T21

Phase 5 → Phase 6:
T16 → T17
```

Execution is strictly sequential. 21 tarefas em 6 fases; no fluxo do dono, um PR por fase (empilhados). A fase 6 reúne as correções do teste do dono na build de debug.
