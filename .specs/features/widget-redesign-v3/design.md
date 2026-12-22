# Redesign do widget (v3) Design

**Spec**: `.specs/features/widget-redesign-v3/spec.md`
**Status**: Draft - depende da aprovação da spec e do resultado do spike (T1)

---

## Architecture Overview

Tudo fica no `sentinel-widget`. O daemon, o protocolo e o `widget.json` não mudam. As regras que mudam o que o dono vê (contadores, texto e tom da pílula, cartão compacto, quando o pulso acontece, contraste da paleta) são funções puras testadas pelo `cargo test`; o GTK só desenha e agenda.

```mermaid
flowchart LR
    S[stream SSE] --> M[Model]
    M -->|view_with| V[ViewModel: summary, cards, pill, pulse]
    PAL[palette.rs] -->|define-color por tema| CSS[style.css + provider]
    SM[StyleManager dark] --> CSS
    SET[gtk-enable-animations] --> U[ui: pulso permitido?]
    V --> W[view.rs: contadores, faixa, cartão compacto, pílula]
    U --> W
    W --> G[GTK/Cairo]
```

O ponto que pesa no desenho: o `paint` de `widget/src/ui.rs` remove todos os filhos e reconstrói a janela a cada evento. Uma animação de CSS que começa quando o cartão nasce recomeçaria a cada evento de outra sessão (AC 9 da P1: Identidade). Por isso o estado do pulso fica no `Model`, não no widget.

---

## Approaches: o pulso

Todas entregam o mesmo: 3 pulsos de 0,8 s ao chegar, depois parado; sem pulso com `gtk-enable-animations` falso.

| Abordagem | Como | Por quê |
| --------- | ---- | ------- |
| **A. `@keyframes` com atraso negativo (a medir primeiro)** | O `Model` guarda quando cada pedido chegou. O cartão ganha a classe `.arriving` e, no estilo, `animation-delay: -<decorrido>ms`, com `animation-iteration-count: 3` | Reconstruir o cartão no meio do pulso retoma de onde estava, sem timer nosso, e depois do terceiro pulso o GTK para sozinho. Depende de o GTK 4.8+ aceitar `animation-delay` negativo e `box-shadow` em `@keyframes`; o spike confirma |
| B. Pulso em passos, por timeout | O `Model` entrega `pulse_step` (0 a 5); a `ui` agenda um timeout único de 0,4 s por passo e redesenha; o CSS troca `.glow-on` e `.glow-off` | Funciona sem `animation-delay` e custa poucos redesenhos (6 em vez de ~150 a 60 quadros por segundo no Cairo). O brilho fica em degraus, não suave |
| C. Brilho desenhado em código (`snapshot`) | Widget próprio que pinta o anel | Descartada: mais código para o mesmo efeito, e o cartão do pedido deixa de ser CSS |

**Escolha:** A, se o spike mostrar que `animation-delay` negativo funciona no GTK do dono e que o custo de CPU e memória cabe na AD-032; senão B. O spike (T1) decide e escreve a escolha em `spike.md`; T4 e T5 seguem o que ele decidir. A interface do `Model` é a mesma nas duas: `pulse_elapsed_ms: Option<u32>` no pedido e na pílula; B só soma o agendamento na `ui`.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `Model::view_with` | `widget/src/model.rs:168` | Já calcula `pending`, `running`, `waiting` e `finished` sobre as linhas visíveis (a sessão expirada já saiu, AJU-03): o resumo dos contadores sai das mesmas linhas |
| `pill_view`, `PILL_BUDGET_CHARS` | `widget/src/model.rs:392` | Perde o `finished`; a escada de corte e o limite de 36 caracteres ficam |
| `session_actions`, `SessionView` | `widget/src/model.rs` | `Terminou` ganha o layout compacto; os botões e as rotas não mudam |
| `app_icon()` | `widget/src/view.rs:23` | O mesmo texture do ícone vai para o cabeçalho (34 px) e para a pílula |
| `expiry` | `widget/src/expiry.rs` | Modelo do timeout único (um agendamento, sem tick) para o pulso em passos, se B for a escolha |
| `style_tests.rs` | `widget/src/style_tests.rs` | `colors_ok` proíbe hex e `rgb()` no `style.css` e `spacing_ok` exige múltiplos de 4 px. Os dois continuam: o `style.css` só usa nomes de cor, e os hex ficam em `palette.rs` |
| `--capture` | `widget/src/capture.rs` | Ganha os seis estados `v3-*` (AD-025) |
| Medição | `dev/perf/measure.sh`, `cpu.sh`, `container.sh` | O spike e a T-final medem com eles; `--sessions 3` e `--finished` já existem |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| `GET /v1/stream`, `POST open/dismiss/decision` | Nenhuma mudança: o cartão novo chama as mesmas rotas |
| Feature abrir-origem (AD-048) | Sem conflito de código: ela mexe em `src/hook`, `src/daemon`, `src/focus` e no `docs/widget.md`, e o `Abrir` do cartão v3 continua chamando `POST /v1/sessions/{id}/open`. O cartão compacto só tem `Abrir` e `×`, e a spec dela já deixa o `claude --resume` sem botão. Os avisos do `Abrir` (ABR-44, ABR-45) saem pela notificação do daemon, não pelo cartão. Os dois mexem em `docs/widget.md` e em `.specs/STATE.md` (a AD-048 fica no fim de `## Decisions`, as AD-049 a AD-054 vêm depois dela): conflito textual possível, resolvido na hora de juntar |
| GTK `Settings` | Lê `gtk-enable-animations` e reage a `notify::gtk-enable-animations` |
| `libadwaita::StyleManager` | `connect_dark_notify` já redesenha (`ui.rs:283`); passa também a trocar o provider da paleta |

---

## Components

### palette (cores e contraste)

- **Purpose**: guardar a paleta clara e a escura num lugar só, gerar o `@define-color` de cada tema e provar o contraste.
- **Location**: `widget/src/palette.rs`
- **Interfaces** (puras):
  - `Theme::{Light, Dark}`; `colors(theme) -> Palette` com os valores da AD-049 e as demais variáveis do `.stage` do mockup (`--fg`, `--dim`, `--card`, `--line`, `--bad`, `--code`, `--ambfg`).
  - `define_colors(theme) -> String`: as linhas `@define-color sentinel_<nome> #hex;`.
  - `contrast(a: Rgb, b: Rgb) -> f64`: razão WCAG 2.1 (luminância relativa).
  - `PAIRS: &[Pair { name, fg, bg, kind: Text | Graphic }]`: todo par que o widget desenha. Os testes exigem 4,5 para `Text` e 3,0 para `Graphic` nos dois temas.
- **Reuses**: nada; puro.
- **Valores aprovados pelo dono em 2026-12-19 (AD-055)**: âmbar `#ffb648` como preenchimento (faixa, contador, pílula) nos dois temas; `#9a5700` onde o âmbar é texto ou borda no claro (5,16:1 sobre `#f6f4ff`, 4,66:1 sobre `#ebe7ff`, 5,62:1 sobre branco); `--line` `#7b75b5` no escuro (4,16:1) e `#7b75a8` no claro (3,90:1 e 3,52:1).
- Regra de fundo translúcido: um par cujo fundo é `--card` (branco com 7% de opacidade no escuro) é medido sobre o fundo do gradiente, no ponto mais claro e no mais escuro.

### style.css

- **Purpose**: o layout e as cores por nome (`@sentinel_amber` etc.), sem nenhum hex, para o `colors_ok` continuar passando.
- **Location**: `widget/src/style.css`
- **Interfaces**: classes novas `.summary`, `.summary-chip`, `.summary-chip.attention`, `.request-band`, `.request-card.arriving`, `.session.done`, `.pill.hot`, `.pill-icon`.
- Espaçamentos em múltiplos de 4 px (regra de `style_tests.rs`): o mockup usa 7, 9, 10, 11 e 14 px, e o produto arredonda para o múltiplo de 4 mais próximo; o sub-agente de telas julga o resultado contra as capturas.
- O cartão de pedido usa `border: 2px solid @sentinel_amber` e `box-shadow: 0 0 22px alpha(@sentinel_amber, 0.44)` (o `#ffb64870` do mockup).

### Provider do tema

- **Purpose**: carregar a paleta do tema atual e trocá-la quando o sistema muda.
- **Location**: `widget/src/ui.rs` (junto do `CssProvider` de `ui.rs:66`)
- **Interfaces**: `apply_theme(dark: bool)`: um segundo `CssProvider` só com `define_colors(theme)`, em prioridade acima do tema; chamado na abertura e em `connect_dark_notify`. O `StyleManager` continua em `ColorScheme::Default` (segue o sistema).
- A janela é `decorated(false)` com cantos de 22 px: o fundo do gradiente precisa de visual com alfa (risco abaixo).

### pulse (quando o pedido pulsa)

- **Purpose**: decidir, por pedido, se e em que ponto do pulso o cartão e a pílula estão.
- **Location**: `widget/src/pulse.rs`, usado pelo `Model`
- **Interfaces** (puras):
  - `PULSES = 3`, `PULSE_MS = 800`, `TOTAL_MS = 2400`.
  - `elapsed(arrived: SystemTime, now: SystemTime, animations: bool) -> Option<u32>`: `Some(ms)` enquanto `ms < TOTAL_MS` e `animations`; `None` depois, ou com `animations` falso. Relógio que anda para trás conta como 0.
  - O `Model` guarda `arrivals: HashMap<request_id, SystemTime>` só para pedidos que chegam por evento `request` com status `pending` depois do `snapshot`; o `snapshot` e a reconexão não registram chegada (default marcado `n` da spec). A entrada sai quando o pedido resolve.
- **Reuses**: o `SystemTime` de `view_with`.
- O valor entra no `RequestView` (`pulse_ms`) e no `PillView` (`pulse_ms`, do pedido mais novo).

### Resumo e cartões (model)

- **Purpose**: os três contadores, o cartão compacto de `Terminou` e o texto da pílula.
- **Location**: `widget/src/model.rs`
- **Interfaces**:
  - `SummaryView { attention: usize, running: usize, ready: usize, attention_label: &'static str, ready_label: &'static str }`. `attention` = linhas com `rank` de `pede_permissao` ou `esperando`, uma por sessão. `ready` = linhas de `terminou`. `attention_label` é `precisam de você` (`precisa de você` com 1) e `ready_label` é `terminaram` (`terminou` com 1); `rodando` não varia. O selo `count_text` do `HeaderView` sai.
  - `SessionView.layout: CardLayout::{Compact, Output}`: `Compact` para `terminou`; nele `excerpt` e `subtitle` ficam vazios.
  - `pill_view(pending, running, waiting, has_finished: bool) -> PillView`: o texto sem `terminou`; `icon_only` verdadeiro quando só há terminadas; `tone` âmbar com `pending > 0` e neutro nos demais casos; a escada tira só `rodando`.
- **Reuses**: `state_rank`, `group_views`, `pill_text`.

### View

- **Purpose**: desenhar o que o `ViewModel` descreve.
- **Location**: `widget/src/view.rs`
- **Interfaces**: `summary_row(&SummaryView)`, `request_card` com a faixa (rótulo e tempo) e `.arriving` conforme `pulse_ms`, `done_card` numa linha (estado, nome, `Abrir`, `×`), `build_pill` com o ícone e o texto.
- Com `pulse_ms = Some(ms)` o cartão recebe `.arriving` e, na abordagem A, um estilo próprio com `animation-delay: -<ms>ms` por `CssProvider` do widget; na B, `.glow-on` ou `.glow-off`.
- O cabeçalho mostra o ícone de 34 px, o título, o ponto de conexão (decisão do dono, 2026-12-18) e os botões de sempre.

### Pulso e animações (ui)

- **Purpose**: ligar o pulso ao sistema.
- **Location**: `widget/src/ui.rs`
- **Interfaces**: `animations_enabled() -> bool` lê `gtk::Settings::default()` (`gtk-enable-animations`); o valor entra em `view_with` e o `paint` redesenha quando o ajuste muda. Na abordagem B, um timeout único agenda o próximo passo e não agenda nada depois do último (`expiry` já faz assim).

### Capturas

- **Location**: `widget/src/capture.rs`
- **Interfaces**: fixtures `v3-expandido-{claro,escuro}`, `v3-pilula-pendente-{claro,escuro}`, `v3-pilula-tranquila-{claro,escuro}` com os dados do mockup. Canvas igual ao PNG de `captures/` (776 × 1230 no expandido, 477 × 132 e 308 × 132 nas pílulas), com margem branca de 20 px em volta, em escala 2. Pulso sempre parado (`pulse_ms = None`): a captura é o estado de repouso.

---

## Data Models

Nenhum arquivo novo. Em memória:

```rust
struct Model { /* ... */ arrivals: HashMap<String, SystemTime> } // pedidos que chegaram por evento

struct SummaryView { attention: usize, running: usize, ready: usize, attention_label: &'static str, ready_label: &'static str }
enum CardLayout { Compact, Output }
struct PulseView { pulse_ms: Option<u32> } // em RequestView e PillView
struct PillView { /* ... */ icon_only: bool }
```

**Relationships**: `attention + running + ready` = linhas visíveis, mais a sessão em `Rodando` com pedido, que já conta como `Pede permissão`. `PillView.pending` continua contando como a AD-036 (decisão do dono, 2026-12-18).

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `gtk-enable-animations` falso | `elapsed` devolve `None`; o cartão e a pílula não ganham `.arriving` | Brilho parado, sem pulso |
| Relógio do sistema volta durante o pulso | `elapsed` trata como 0 | O pulso recomeça uma vez; limitado a 2,4 s |
| Evento `request` repetido (reconexão) para o mesmo id | `arrivals` mantém o primeiro registro | Sem pulso novo |
| Provider da paleta falha ao carregar | Linha no `widget.log`; fica o tema do sistema | Widget legível, sem a paleta |
| Sem composição (sem canal alfa) | Cantos quadrados com o fundo do gradiente | Cantos sem arredondar |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| O `paint` reconstrói todos os filhos a cada evento | `widget/src/ui.rs:734` | Uma animação de CSS recomeçaria a cada evento (AC 9) | O estado do pulso fica no `Model`; abordagem A com atraso negativo ou B por passos; o spike confirma (T1) |
| Âmbar `#ffb648` contra o fundo claro: 1,45:1 contra `#ebe7ff` e 1,74:1 contra branco, medidos com os valores do mockup | `docs/assets/redesign-widget-v3.html` (`.need`, `.pill.hot`) | A borda do pedido e da pílula âmbar não chega a 3:1 como elemento gráfico no tema claro; a faixa tem o texto `Pede permissão` e o `⚠` como segunda pista, mas a regra é AA | O spike mede nos pixels reais e decide `seguir` ou `voltar ao dono` com as opções (borda mais escura no tema claro, por exemplo `#b36b00`: o dono decide, porque muda a cor aprovada) |
| Texto sobre `--card` translúcido | `widget/src/style.css` | A razão depende do fundo do gradiente atrás | `PAIRS` mede sobre o ponto mais claro e o mais escuro do gradiente |
| Brilho (`box-shadow` com blur de 22 px) e gradientes no Cairo | `widget/src/style.css` | Memória e CPU a cada quadro do pulso | O spike mede com `dev/perf/measure.sh` e `cpu.sh` contra a AD-032 |
| Janela sem decoração com cantos de 22 px | `widget/src/ui.rs:75` | Sem canal alfa, os cantos saem quadrados ou com listras (já houve listras no recolher, `docs/widget.md`) | Walk no host; o default é cantos quadrados com o gradiente, sem falhar |
| `style_tests.rs` exige múltiplos de 4 px e o mockup não usa | `widget/src/style_tests.rs` | Capturas com diferença de 1 a 2 px | Arredondar para a grade de 4 px; o sub-agente de telas julga |
| `cpu.sh` move o ponteiro do display | `dev/perf/cpu.sh` | Atrapalha quem usa a tela | Rodar no display virtual (`container.sh`); no display real só com o OK do dono (T1) |
| Conflito de texto com a feature abrir-origem em `docs/widget.md` e `.specs/STATE.md` | `docs/widget.md`, `.specs/STATE.md` | Merge manual | Seções diferentes do arquivo; a AD-048 já existe na outra branch e as AD novas começam em 049 |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Onde as cores moram | `palette.rs` gera `@define-color`; o `style.css` só usa nomes | O `colors_ok` de `style_tests.rs` continua valendo; o contraste é testado sobre as mesmas constantes que o CSS usa (AD-049) |
| Onde o pulso mora | No `Model`, não no widget | O `paint` reconstrói tudo a cada evento (AD-053) |
| Pulso: CSS ou passos | A se o spike aprovar, senão B | Custo medido (V3NF-01) |
| Contador conta sessões | Uma por sessão, mesmo com dois pedidos | V3-03: "sessões em `Pede permissão`" (AD-052) |
| `Terminou` compacto vem do `Model` | `CardLayout::Compact` | A regra de o que aparece é testada em unit (AC 2 da P1: Terminou) |
