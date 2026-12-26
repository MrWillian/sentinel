# Origem da sessão no widget Design

**Spec**: `.specs/features/origem-sessao/spec.md`
**Status**: Draft

Os `arquivo:linha` foram conferidos em `8cd3180`. A fase 4 e a fase 5 da multiagente mudam alguns deles antes da implementação.

---

## Architecture Overview

O daemon ganha uma coisa: o nome do workspace, resolvido uma vez por sessão. Todo o resto é do widget, a partir de campos que já existem (`agent`, `state_since`, `cwd`).

```mermaid
sequenceDiagram
    participant H as sentinel hook
    participant D as daemon
    participant O as CLI do Orca
    participant W as widget
    H->>D: evento com origin {orca, ORCA_WORKTREE_ID}
    D-->>H: resposta (sem esperar o Orca)
    D->>W: session (sem workspace)
    D->>O: worktree show --worktree id:<id> --json (uma vez)
    O-->>D: result.worktree.displayName
    D->>W: session (com workspace)
```

---

## Desenho dos cartões

```
┌──────────────────────────────────────────┐
│ [▣•]  nome da sessão          opencode  ×│  símbolo 32 px, ponto do estado no canto
│       workspace danio · 5 min            │  segunda linha, cor dim
│       trecho da saída em até 2 linhas    │  como hoje, quando há
│ [ Abrir ]                                │
└──────────────────────────────────────────┘
Terminou:  [▣•]  nome            opencode   Abrir  ×
                 projeto api-server · 1 min
Pedido:    faixa âmbar [▣ 28 px] Pede permissão        40 s
           nome da sessão
           workspace app-mobile
```

- O símbolo toma o lugar do quadrado de 40 px do ícone de estado (`tone_icon`, `widget/src/view.rs`). No `Terminou`, toma o lugar do ícone de 16 px.
- O ponto (12 px) usa as classes de cor que já existem (`.dot`, `.dot.warning`, `.dot.accent`, `.dot.success`). O nome acessível e a dica do ponto são o estado (`Rodando`, `Terminou`...), como o ícone do `Terminou` faz hoje.
- O nome em texto do agente continua no `agent_label_widget` de hoje.
- A linha `Só observação neste agente` continua onde está.
- A linha `<Estado> · <tempo>` (`SessionView.subtitle`) deixa de ser desenhada. O campo continua no modelo, para não mexer nos testes existentes.
- A segunda linha são dois rótulos numa caixa horizontal: o lugar (`ellipsize: End`, uma linha, com `max_width_chars`) e ` · <tempo>` (nunca cortado).

---

## Code Reuse Analysis

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| Origem da sessão | `src/daemon/state.rs:99-100`, `set_origin` `:506`; chamadas em `src/daemon/events.rs:53` e `src/daemon/permission.rs:53` | A consulta do workspace parte daqui; a regra de guardar e apagar a origem não muda |
| CLI do Orca | `resolve_orca_cli` (`src/focus.rs:85`, evita o leitor de tela `/usr/bin/orca`), `run_with_timeout_any` (`:328`, 5 s), `valid_worktree_id` e `probe_worktree` (`src/focus/orca.rs`) | A consulta nova usa o mesmo `worktree show` e a mesma validação do id |
| Nome da sessão limpo | `render::visible` em `State::snapshot` | Aplicado ao `displayName`. Ele escapa controles e invisíveis e não limita o tamanho |
| `SessionInfo` | `src/protocol.rs` | Ganha `workspace` |
| Diferença do stream | `session_changed`, `src/daemon/stream.rs:88-95` | Passa a comparar `workspace`; sem isso o widget não recebe o nome |
| `format_elapsed` | `widget/src/model.rs:995-1008` | O tempo da segunda linha, sem mudança |
| `show_agent_label` | `widget/src/model.rs:902` | Sem mudança |
| Expiração do `Terminou` | `widget/src/expiry.rs`, `Model::advance` | Sem mudança; o tempo some junto com o cartão |
| Tema | `StyleManager::is_dark` e `connect_dark_notify`, `widget/src/ui.rs:114`, `:315` | Escolhe o SVG; na troca de tema, redesenha |
| Recursos embutidos | `include_bytes!` de `widget/assets/` (`widget/src/view.rs:23-36`), como o ícone da AD-066 | Os oito SVGs entram do mesmo jeito; nada muda no instalador nem no pacote |
| Capturas | `widget/src/capture.rs` (`fixture`, `multiagente_fixture`) | Cenas novas `origem-*` |

---

## Components

### `protocol`

- **Location**: `src/protocol.rs`
- **Interfaces**: `SessionInfo.workspace: Option<String>` com `#[serde(default, skip_serializing_if = "Option::is_none")]`, também no `Default`. Cliente antigo ignora o campo; widget novo com daemon antigo recebe `None`.

### `daemon::workspace` (novo)

- **Purpose**: Resolver o nome do workspace uma vez por sessão e worktree.
- **Location**: `src/daemon/workspace.rs`
- **Interfaces**:
  - `Session.workspace: Option<Workspace { id: String, name: Option<String> }>` em memória.
  - `State::claim_workspace_lookup(key) -> Option<String>`: devolve o id da origem só quando ele difere do id guardado, e já o grava com `name: None`. A gravação antes da consulta é o que impede a segunda.
  - `State::set_workspace(key, id, name)`: ignora se a sessão saiu ou se o id mudou.
  - `workspace::ensure(state, key)`: chamada depois de `set_origin`; faz o `claim`, roda o CLI em `spawn_blocking`, grava e avisa o stream.
  - Lê `result.worktree.displayName` de `worktree show --worktree id:<id> --json`, conferido no CLI local.
  - Origem apagada apaga o workspace.
  - O nome guardado passa por `render::visible` e é cortado em até 120 caracteres visíveis, sem partir um escape, para não inflar o `GET /v1/sessions` nem o stream. Vazio ou só espaços vira `None`.
- **Reuses**: `focus::FocusEnv::from_process().orca_cli`

### `widget::agents` (novo): a tabela de agentes

- **Purpose**: Um lugar só com o nome em texto e o símbolo de cada agente.
- **Location**: `widget/src/agents.rs`
- **Interfaces**:
  - `enum Symbol { Claude, Cursor, Opencode, Outro }`
  - `look(wire: &str) -> (Symbol, String)`: `claude`/vazio → `Claude`; `cursor` → `Cursor`; `opencode` → `opencode`; outro → `(Outro, wire)`.
  - `svg(Symbol, dark: bool) -> &'static [u8]`: os oito `include_bytes!`.
  - `texture(Symbol, dark)`: decodifica uma vez e guarda (thread local); no máximo oito texturas.

### `widget::model`

- **Location**: `widget/src/model.rs`
- **Interfaces**:
  - `SessionView` ganha `symbol: Option<Symbol>` e `place: Option<String>`; o nome do agente para dica e leitor de tela sai de `agents::look`.
  - `place(&SessionInfo) -> Option<String>`: `workspace <w>`, senão `projeto <basename do cwd>`, senão `None`. `cwd` `/` dá `projeto /`.
  - `agent`: `Some(nome)` quando `show_agent_label` ou `symbol == Outro`.
  - `clock_interval(expanded: bool, cards: usize) -> Option<Duration>`: `Some(60 s)` só com expandido e `cards > 0`.
  - `set_integrations` devolve `bool` (mudou ou não).

### `widget::view` e `widget::ui`

- **Location**: `widget/src/view.rs`, `widget/src/ui.rs`
- **Interfaces**:
  - `symbol_widget(session, size)`: imagem do `agents::texture`, com nome acessível e dica; sobreposição do ponto. Se a textura não decodificar, o rótulo em texto aparece no lugar.
  - `request_card` recebe o `SessionView` (símbolo e lugar), além do pedido.
  - `ui.rs`: um `timeout` de 60 s criado quando `clock_interval` passa a `Some` e removido quando passa a `None`. Eventos do stream não o rearmam.
  - `ui.rs:643-650`: o `timeout` de 30 s continua consultando as integrações e perde o `redraw()` incondicional.

A pílula recolhida não muda (ORI-12): `build_pill` e `pill_view` ficam como estão.

---

## Data Models

```rust
// src/protocol.rs
struct SessionInfo { /* campos de hoje */ workspace: Option<String> }

// daemon, em memória
struct Workspace { id: String, name: Option<String> }

// widget
enum Symbol { Claude, Cursor, Opencode, Outro }
struct SessionView { /* campos de hoje */ symbol: Option<Symbol>, place: Option<String> }
```

O contrato usa `Option<Symbol>`: `None` é a sessão sem agente no modelo (os literais dos testes congelados), e o cartão dela não desenha símbolo.

---

## Testes existentes e suíte congelada

**Capturas**: nenhum teste de captura existente muda de corpo. `capture::tests::fixtures_match_the_mockups` e `v3_fixtures_exist_with_the_capture_sizes` continuam como estão; só os construtores das cenas (fora do `#[cfg(test)]`) ganham os campos novos. Os `.running.png` das features anteriores são históricos e não são refeitos. As capturas novas ficam em `.specs/features/origem-sessao/captures/`.

**Mudança que a feature exige na suíte de `f5a276e`**, liberada em `dev/frozen-suite.sh` na própria task, no molde da AD-067: linhas acrescentadas em literais de struct (T1 e T4), só com o valor `None` e só nos arquivos que a feature toca: `workspace: None,` em `src/daemon/stream.rs`, `widget/src/model.rs` e `widget/src/ui.rs`; `symbol: None,` e `place: None,` em `widget/src/view.rs` (Tech Lead, 2026-12-25). Nenhum corpo de teste existente muda. Se a implementação achar outra mudança necessária, para e leva ao Tech Lead.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Sem CLI do Orca, CLI lento ou com erro | `name: None`, sem nova tentativa | Segunda linha mostra o projeto |
| SVG não decodifica (sem o loader do librsvg) | O rótulo em texto aparece no lugar do símbolo | Cartão legível |
| Daemon antigo | `workspace` ausente | Segunda linha mostra o projeto |
| Agente que o widget não conhece | Hexágono e nome em texto | Cartão identificável |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| O `timeout` de 30 s já redesenha, inclusive recolhido | `widget/src/ui.rs:643-650` | Descumpre NF-02 | T6 tira o `redraw()` e só redesenha quando as integrações mudam |
| `session_changed` compara uma lista fixa de campos | `src/daemon/stream.rs:88-95` | O nome do workspace nunca chegaria ao widget | T2 acrescenta o campo e testa o stream |
| Decodificar SVG depende do loader do gdk-pixbuf; a imagem de desenvolvimento só instala `libgtk-4-dev` e `libadwaita-1-dev` | `dev/Dockerfile` | Teste ou símbolo falha | T3 prova a decodificação no contêiner e acrescenta `librsvg2-common` se faltar |
| O relógio reconstrói a árvore inteira | `widget/src/ui.rs` (`redraw`) | Uma dica aberta some uma vez por minuto | Aceito: é o mesmo caminho dos eventos do stream |
| `clock_interval` de 60 s fixos | `widget/src/ui.rs` | Tempo até 59 s atrasado | Registrado na spec para o dono confirmar |
| Símbolos ocupam largura nos 340 px | `widget/src/view.rs` | Nome cortado mais cedo | O símbolo toma o lugar do ícone de 40 px; teste de largura em T5 |
| Ponto de `Rodando` e de `Esperando você` têm a mesma cor | `widget/src/style.css` (`.dot`, `.dot.accent`) | A cor sozinha não separa os dois | Título do grupo, dica e nome acessível dizem o estado |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Quando consultar o Orca | No primeiro evento com origem, fora do caminho da resposta | O hook não espera o CLI |
| Falha da consulta | Guardada como resposta final | "Uma consulta por sessão"; sem laço de tentativas |
| Formato do símbolo | SVG embutido, decodificado pelo GTK | É o arquivo do PD, em vetor, sem passo de geração |
| Tema | Um SVG por tema, escolhido por `is_dark` | Os arquivos do PD têm cores fixas; o CSS não as recolore |
| Nome do agente | Tabela própria do widget, conferida contra `Agent::label` num teste | O daemon continua com a dele para a notificação |

> Decisão de projeto desta feature: AD-068 em `.specs/STATE.md`.
