# Ajustes de uso do widget Design

**Spec**: `.specs/features/widget-ajustes/spec.md`
**Status**: Approved (Tech Lead, 2026-12-13)

---

## Architecture Overview

Tudo fica no `sentinel-widget`. O daemon, o protocolo e o `widget.json` não mudam.

```mermaid
flowchart LR
    S[stream SSE] --> M[Model]
    T[timeout único, recolher, expandir] --> E[expiry: tempo expandido por sessão]
    E --> M
    M --> V[view: cartão]
    V --> L[TailText: 2 linhas com o final]
    P[Pin e modo] --> W[janela: resizable, mínimo, bordas]
    W --> D[widget-size.json]
    D --> W
```

As regras que mudam o que o usuário vê (corte do texto, expiração, limite de tamanho, escolha do monitor) são funções puras, testadas pelo `cargo test`. O GTK só mede e desenha.

---

## Approaches: as 2 linhas com o final

| Abordagem | Como | Por quê |
| --------- | ---- | ------- |
| **A. Widget próprio `TailText` (escolhida)** | Mede com `PangoLayout` na largura recebida, pede a `tail::fit` o final que cabe e desenha o layout | Acompanha o redimensionamento sem conta de margens |
| B. `GtkLabel` com `ellipsize Start` e `lines = 2` | Só propriedades | Descartada: com várias linhas o Pango só reticencia a última, e o resultado não é o final do texto |
| C. `GtkLabel` e corte calculado a partir da largura da janela | Subtrai ícone, `×` e margens | Descartada: quebra a cada mudança de estilo |

---

## Code Reuse Analysis

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| Cartão de sessão | `widget/src/view.rs` (`session_card`) | Muda só a disposição; os botões continuam vindo de `model::session_actions` |
| Regras da lista | `widget/src/model.rs` (`view_with`) | A sessão expirada sai aqui, então cabeçalho, pílula e `Nenhuma sessão ativa` seguem sozinhos |
| Persistência | `widget/src/persist.rs` | Ganha o tamanho em arquivo próprio |
| Conexão X11 e Pin | `widget/src/x11.rs`, `apply_pin` em `widget/src/ui.rs` | Sem mudança; o Pin ganha também o `set_resizable` |
| Modo de captura (AD-025) | `widget/src/capture.rs` | Fixture `cartao` com os textos do mockup |
| Medição de memória | `dev/perf/measure.sh` | Ganha sessões terminadas com saída longa |

---

## Components

### tail (corte do texto)

- **Purpose**: devolver o final do texto que cabe no espaço.
- **Location**: `widget/src/tail.rs`
- **Interfaces**: `fit(text: &str, fits: impl Fn(&str) -> bool) -> String`: o texto inteiro se cabe; senão `…` + o maior final que cabe, cortando em começo de palavra e, se uma palavra sozinha não cabe, entre caracteres.
- **Reuses**: nada; puro.
- As aspas que o cartão já mostra ficam por fora do corte: `"…final."`.

### TailText

- **Purpose**: desenhar a saída em até 2 linhas na largura que receber.
- **Location**: `widget/src/tail_text.rs`
- **Interfaces**: widget GTK `HeightForWidth`; `measure` devolve **sempre** a altura de 2 linhas, para o cartão não mudar de altura com um texto curto (AD-045); largura mínima 0 (nunca alarga a janela); `snapshot` desenha o `PangoLayout` em texto puro (`set_text`, nunca markup), com a cor do estilo (`dim-label` / `warning`).
- O nome acessível do widget é o texto inteiro, não o cortado.

### Cartão

- **Location**: `widget/src/view.rs`
- Linha 1: ícone, coluna (nome, `TailText` ou `<Estado> · <tempo>`), `×` alinhado ao topo. Linha 2: `Abrir` na largura do cartão. Só muda o cartão com ações; `Rodando` e `Pede permissão` ficam como estão.

### expiry

- **Purpose**: somar o tempo expandido de cada sessão em `Terminou`.
- **Location**: `widget/src/expiry.rs`, usado pelo `Model`
- **Interfaces**:
  - `advance(now: Instant, expanded: bool, finished: &[(id, state_since)]) -> bool`: fecha o intervalo aberto de cada sessão, abre outro se `expanded`, e devolve `true` quando uma sessão acabou de passar de 120 s.
  - `is_expired(id, state_since) -> bool`
  - `next_deadline() -> Option<Duration>`: o menor tempo que falta entre as sessões com intervalo aberto; `None` se recolhido ou sem sessão a expirar.
- Sessão terminada = `state == "terminou"` e `pending` vazio. Mudou o `state_since` ou saiu da lista: a contagem é descartada. Só memória.
- `ui.rs` chama `advance` depois de cada evento do stream, ao recolher e expandir (antes de trocar o modo) e quando o timeout dispara. Não há tick periódico: existe no máximo um timeout, agendado para `next_deadline()` e reagendado a cada `advance`; recolhido, nenhum. Só redesenha quando `advance` devolve `true` (meta de CPU ociosa do modo leve).
- `Instant` é `CLOCK_MONOTONIC` no Linux e não anda com o PC suspenso.

### Tamanho da janela

- **Location**: `widget/src/persist.rs` e `widget/src/ui.rs`; regras em `widget/src/geometry.rs`
- **Interfaces** (puras):
  - `clamp_size(saved: Option<Size>, workarea: Rect) -> Size`: sem valor, 340 × 620; limita a 340 × 360 e à área útil (se a área é menor que o mínimo, vale o mínimo).
  - `pick_workarea(origin, monitors, primary) -> Rect`: o monitor que contém `(x, y)`; sem nenhum, o primário (`X11Display::primary_monitor`, `X11Monitor::workarea`). `x, y` do `widget.json` são pixels do X11 e a geometria do GDK é lógica: divide pela escala antes de comparar.
  - `resizable(pinned, collapsed) -> bool`: `!pinned && !collapsed`.
- **Janela**: `set_resizable(resizable(..))`. Desligado, o GTK publica mínimo igual ao máximo, e o gerenciador não redimensiona. Expandido, `set_size_request(340, 360)`; recolhido, sem mínimo.
- **Bordas**: a janela é `decorated(false)`, então não há borda do sistema. Expandida, o conteúdo fica com margem de pelo menos 8 px nos quatro lados (o `padding` de `.sentinel` é reduzido para o desenho não andar). Um gesto na fase de captura chama `gdk::Toplevel::begin_resize` e só reclama o clique quando ele começa nessa margem, então nenhum botão perde clique; o cursor muda na margem. Sem efeito com `resizable` falso. Recolhida, a pílula não tem margem.
- **Redesenho**: hoje `paint` chama `resize(window, 340, 620)` a cada evento, o que desfaria o tamanho do usuário. Passa a redimensionar só quando o modo muda (recolhido ↔ expandido), com o tamanho salvo; `resize` devolve `resizable` ao valor de `resizable(..)`, não a `false`.
- **Gravação**: `notify::default-width/height` com espera de 500 ms; ignora quando recolhido. Ao recolher e ao fechar, grava o que estiver pendente antes de mudar o modo. Redimensionar pela borda esquerda ou de cima muda `x, y`: grava a posição junto.

---

## Data Models

`widget-size.json`, no mesmo diretório do `widget.json`:

```json
{"width": 340, "height": 620}
```

Lido com tipos fixos; inválido ou ausente → 340 × 620. Sem `deny_unknown_fields`.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `widget-size.json` ausente ou corrompido | 340 × 620 | Janela no tamanho inicial |
| Falha ao gravar o tamanho | Linha no `widget.log` | O tamanho não volta ao reabrir |
| `begin_resize` sem efeito no compositor | Coberto pelo teste técnico (T8) | A fase para antes de chegar ao usuário |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| Janela sem decoração não tem borda de redimensionar | `widget/src/ui.rs:75-82` | AJU-06 pode não funcionar no XWayland do dono | T8 é teste técnico e trava a fase |
| `set_resizable` e Pin juntos | `widget/src/ui.rs` (`apply_pin`), `widget/src/x11.rs` | O `ABOVE` pode se perder ao alternar | T8 verifica; o watch de AD-037 reaplica |
| `paint` redimensiona a cada evento | `widget/src/ui.rs:451` | Desfaz o tamanho do usuário | T11 |
| `resize` religa `resizable=false` por timer de 50 ms | `widget/src/ui.rs:670` | Trava a janela com Pin desligado | T11 |
| A pílula pode virar o tamanho salvo | `widget/src/ui.rs:445-449` | Reabre minúsculo | T13 ignora gravação recolhido |
| Memória: 2 linhas desenham mais glifos e o cache cresce com a variedade do texto (LEVE-12) | `widget/src/tail_text.rs` | Meta de AD-032 | T14 mede com saídas reais de várias linhas |
| `tail::fit` mede várias vezes por desenho | `widget/src/tail.rs` | CPU ao redimensionar | Busca binária sobre os cortes; texto ≤ 200 caracteres antes dos escapes |
| Trecho que cabe inteiro numa janela larga aparece sem `…`, mesmo já cortado pelo daemon | `src/render.rs:313` | Pode começar no meio de uma palavra | Aceito: corte do daemon não muda (AJU-NF-01) |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Onde guardar o tamanho | Arquivo próprio `widget-size.json` | O `widget.json` tem `deny_unknown_fields`; campo novo faria o 0.1.1 perder posição, modo e Pin num downgrade (AD-042, AD-016) |
| Expiração | Só no widget, em memória | AD-043 |
| Relógio da expiração | Um timeout único para o menor prazo | Sem acordar o processo a cada segundo |
