# Interface do widget Design

**Spec**: `.specs/features/widget-interface/spec.md`
**Context**: `.specs/features/widget-interface/context.md`
**Status**: Approved

---

## Architecture Overview

O redesenho troca só a camada de apresentação. Hoje `ui::paint` monta widgets GTK genéricos direto do `ViewModel`. Ele passa a ter três peças:

1. **`ViewModel` mais rico (puro, testado):** grupos por estado, variante e texto da pílula, cabeçalho (ponto, contagem, alfinete), linhas do bloco mono com marcação de ferramenta e aviso, botões com rótulo curto + tooltip + classe de estilo. Toda regra que muda o que aparece fica aqui (regra 6 do método).
2. **`view.rs` (GTK, sem regra):** constrói a árvore de widgets de um `ViewModel` usando classes do Adwaita (`card`, `heading`, `caption`, `dim-label`, `monospace`, `suggested-action`, `destructive-action`, `pill`, `warning`, `success`, `accent`) e um CSS pequeno (`style.css`) só com espaçamento, raio e o bloco mono, usando as cores nomeadas do tema (`@warning_color`, `@accent_color`, `@success_color`, `@card_bg_color`).
3. **`capture.rs`:** monta o mesmo `view` com um `ViewModel` de dados fixos, renderiza a janela num PNG em escala 2 e sai (AD-025).

`ui.rs` fica com o ciclo de vida (stream, timers, posição, sempre no topo, alfinete, a trava de posição do alfinete, o `×` que fecha o widget e a instância única) e chama `view::build`.

```mermaid
flowchart LR
  SSE[sse.rs] --> M[model.rs Model]
  M -->|view(now)| VM[ViewModel]
  VM --> V[view.rs build]
  V --> W[janela GTK]
  F[capture.rs fixtures] --> VM2[ViewModel fixo]
  VM2 --> V
  V -->|WidgetPaintable → PNG| PNG[captura .running.png]
  P[persist.rs] -->|x, y, collapsed, pinned| UI[ui.rs]
  UI --> V
  UI -->|alfinete| T[raise_above / _NET_WM_STATE_ABOVE]
```

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `Model::view`, `session_view`, `RequestView::from_pending` | `widget/src/model.rs:118, 262-300` | Estendidos: grupos, pílula, cabeçalho, linhas do corpo; ordem por estado (WID-06) não muda |
| `state_label`, `state_rank`, `format_elapsed` | `widget/src/model.rs:317-360` | Mesmos textos de estado e tempo |
| Constantes `APPROVE`, `DENY`, `ALWAYS`, `OPEN_SESSION`, `DISMISS`, `EMPTY` | `widget/src/model.rs:6-12` | `ALWAYS`/`OPEN_SESSION`/`DISMISS` viram texto de tooltip; novos rótulos curtos `SHORT_ALWAYS = "Sempre"`, `SHORT_OPEN = "Abrir"`, `DISMISS_ICON = "×"` |
| `persist::Placement` | `widget/src/persist.rs` | Ganha `pinned: bool` com `#[serde(default = "true")]` (arquivo antigo continua válido) |
| `raise_above`, `x11_xid`, `place` | `widget/src/ui.rs:439-490` | O alfinete liga/desliga `_NET_WM_STATE_ABOVE` (remove com a ação `_NET_WM_STATE_REMOVE`) |
| `api::open`, `api::dismiss`, `send_decision` | `widget/src/api.rs`, `ui.rs:285` | Mesmas ações; só o botão muda |
| `installer::autostart::desktop_text` | `src/installer/autostart.rs:55` | Ganha `Icon=` |
| Ícone do dono | `docs/assets/icone-sentinel.svg`, `icone-sentinel-128.png` | Embutido no binário com `gtk4::gio::resources` não está disponível sem `glib-build-tools`; usa `include_bytes!` + `gdk::Texture::from_bytes` para a janela e o `StatusPage`, e o instalador copia o SVG para `~/.local/share/icons/hicolor/scalable/apps/sentinel.svg` |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Tema do GNOME | `adw::StyleManager::default()` com `ColorScheme::Default` (segue o sistema); o CSS só usa cores nomeadas, então a troca é automática (UIW-17, UIW-18) |
| Sempre no topo (AD-012) | Alfinete alterna `_NET_WM_STATE_ABOVE` via `x11rb` no XID da janela |
| Autostart | `.desktop` com `Icon=sentinel`; ícone instalado no tema `hicolor` do usuário |

---

## Components

### ViewModel do redesenho

- **Purpose**: Toda regra visível (UIW-03 a UIW-05, UIW-07 a UIW-16, UIW-19 a UIW-26, UIW-34 a UIW-36).
- **Location**: `widget/src/model.rs`
- **Interfaces**:
  - `ViewModel { header: HeaderView, groups: Vec<GroupView>, empty: Option<&str>, pill: PillView }`
  - `HeaderView { connected: bool, count_text: String /* "1 sessão" | "N sessões" */, down_text: Option<&str>, pinned: bool }`
  - `GroupView { title: &str /* "PEDE PERMISSÃO" … */, tone: Tone, sessions: Vec<SessionView> }`; grupos vazios omitidos
  - `Tone { Warning, Accent, Neutral, Success }` e `icon_name(tone) -> &str`
  - `SessionView` ganha `subtitle: String` (`"<Estado> · <tempo>"` ou `"\"<snippet>\""`), `tone`, `actions: Vec<ActionButton>`
  - `RequestView` ganha `lines: Vec<CodeLine>` (`CodeLine { tool: Option<String>, text: String, warning: bool }`), `subtitle: "Pede permissão · <tempo desde created_at>"`, `buttons: Vec<ActionButton>`
  - `ActionButton { label: &str, tooltip: String, style: ButtonStyle, action: Action }`
  - `PillView { text_parts: Vec<(String, bool /* negrito */)>, tone: Tone /* Warning | Success | Neutral */ }`
  - `Model::view(now, connected, pinned)`
- **Reuses**: ordem e textos atuais

### view.rs

- **Purpose**: Construir a árvore GTK de um `ViewModel`, sem regra própria.
- **Location**: `widget/src/view.rs` (novo)
- **Interfaces**: `build(vm: &ViewModel, handlers: &Handlers) -> gtk4::Widget`; `build_pill(vm, handlers) -> gtk4::Widget`; `Handlers` com callbacks de ação, alfinete, recolher/expandir
- **Detalhes**:
  - Janela 340 px, raio 12 px, `card` por sessão; card de pedido com borda `warning` (CSS)
  - Cabeçalho: ponto (`.dot.accent` ou `.dot.dim`), `Sentinel` em `heading`, selo `pill dim-label`, alfinete `flat` com ícone `view-pin-symbolic` (`accent` quando ligado), recolher `pan-down-symbolic`
  - Títulos de grupo em `caption-heading` com a cor do tom
  - Linha de sessão: ícone num quadrado 40 px com fundo do tom (alpha), nome `heading` com `ellipsize=End`, subtítulo `dim-label` (ou cor do tom em Pede permissão) com `ellipsize=End`
  - Bloco mono: `Box` com classe `code-block` (fundo `@view_bg_color`/`alpha(@card_fg_color,0.06)`), um `Label` por `CodeLine`, `monospace`, ferramenta em `accent`, aviso em `warning`
  - Botões em `Box` homogêneo; `set_tooltip_text` e `update_property(&[Property::Label(...)])` com o texto completo
  - Vazio: `adw::StatusPage` com o ícone do app e `Nenhuma sessão ativa`
  - Espaçamentos 4/8/12/16 px
- **Reuses**: nada de regra; só GTK

### style.css

- **Purpose**: Espaçamento, raio, bloco mono, ponto e borda do card de pedido.
- **Location**: `widget/src/style.css` (carregado com `include_str!` + `gtk4::CssProvider`)
- **Regra**: só cores nomeadas do tema; teste unitário falha se o arquivo tiver `#` seguido de hexa ou `rgb(` (UIW-18)

### Alfinete

- **Purpose**: UIW-21, UIW-22.
- **Location**: `widget/src/persist.rs` (campo), `widget/src/ui.rs` (efeito), `widget/src/view.rs` (`drag_area`, regra `drag`)
- **Interfaces**: `Placement.pinned` (padrão `true`); `ui::set_above(xid, bool)`; `view::drag_area(child, pinned) -> gtk4::Widget`; `view::drag(pinned) -> Drag`
- **Trava de posição (AD-029)**: `drag_area` embrulha a região arrastável num `gtk4::WindowHandle` só com o alfinete desligado. Com o alfinete ligado ele devolve um `gtk4::Box` comum, então o arraste não acontece nem no cabeçalho nem na pílula recolhida, e o resto do cabeçalho (foco, botões) continua igual. A prova estrutural é o teste `view::tests::a_pinned_header_has_no_window_handle`: ele percorre a árvore do cabeçalho e reprova se achar um `GtkWindowHandle` com o alfinete ligado; roda no host com `--ignored` porque precisa de display. O pedido 5 do review do #26 quer essa regra no `model.rs` (`HeaderView.draggable`), com o `view` só lendo o resultado; isso sai no PR de acompanhamento.

### Fechar e instância única

- **Purpose**: UIW-43, UIW-44 (AD-030, AD-031).
- **Location**: `widget/src/ui.rs`, `widget/src/view.rs` (botão)
- **`×` do cabeçalho**: `view::header` monta um `flat` com o ícone `window-close-symbolic`, tooltip e nome acessível `Fechar o widget`; o clique chama o handler `close`, que chama `window.close()`. O `connect_close_request` lê a origem atual, chama `close_widget(paths, (x, y), collapsed, pinned, end)` — que grava `x`, `y`, `collapsed` e `pinned` com `persist::save` e só então encerra — e devolve `Propagation::Proceed`, deixando o GTK destruir a janela. Como o app é instância única, a última janela fechada termina o processo; o daemon, outro processo, segue rodando. O `×` do card continua sendo `Dispensar` (AD-019/WID-41).
- **Instância única**: `build` começa com `if let Some(existing) = app.active_window() { existing.present(); return; }`. Um segundo lançamento só reativa a janela existente; sem isso, uma segunda janela teria o seu próprio `pinned` e os handlers de `_NET_WM_STATE` duplicados.

### Abrir sessão

- **Purpose**: UIW-24, UIW-42 (AD-028, estende AD-003).
- **Location**: `src/focus.rs` (ordem das tentativas), `src/hook.rs` (a chegada do hook), `src/daemon/state.rs` (o PID guardado na sessão); o widget só chama `api::open`.
- **Chegada do hook**: o hook sobe a própria cadeia de ancestrais, no máximo 16 níveis, até o primeiro processo com `comm == "claude"` (critério positivo, não "primeiro não-shell") e manda esse PID e o `starttime` (campo 22 de `/proc/<pid>/stat`) em vez de `parent_id()`. O daemon relê `/proc/<pid>/stat` na chegada, confere `comm == "claude"` e o `starttime`, e só então guarda `claude_pid` e `starttime` na sessão; divergência ou PID ausente deixa a sessão sem PID (AD-028). A conferência no clique não serve: o shell do hook já morreu.
- **Ordem das tentativas** no clique, em `focus::open_session`:
  1. **X11**: só quando `DISPLAY` existe e a sessão não é Wayland; foca a janela cujo `_NET_WM_PID` é o `claude_pid` guardado ou um ancestral.
  2. **Worktree do Orca** (o CLI roda com timeout de 5 s; quando sai, o daemon para de ler depois de 200 ms e não mata nada, e no timeout mata só o PID do CLI, sem `process_group`, AD-028): resolve o CLI do Orca (nunca o leitor de tela do GNOME) e o worktree da sessão, por `ORCA_WORKTREE_ID` em `/proc/<pid>/environ` (e nos pais) ou pelo `cwd` contra `worktree ps --json`; ativa com `worktree activate`, com timeout de 5 s.
  3. **Terminal com `claude --resume`**: só quando o PID guardado **não** conta como vivo. Conta como vivo apenas se `/proc/<pid>` existe, `comm` é `claude` e o `starttime` bate com o guardado; um PID reusado por outro processo conta como terminado. Sem PID guardado, não há resume. O `gnome-terminal` recebe o diretório e o id como argv separados, e o processo é desanexado com `setsid`.
  4. **Aviso**: copia o diretório para a área de transferência e diz que a sessão não abriu, ou mostra `Sessão em <dir>`.
- **Estado do código (d027951)**: o hook ainda manda `parent_id()` e o passo 3 usa `claude_pid.is_none_or(pid_is_gone)` sobre esse PID cru (`src/focus.rs:174`), sem `starttime`; o CLI do Orca ainda roda em `process_group(0)` com `kill(-group, SIGKILL)`. O PR de acompanhamento corrige os dois. Testes que ele acrescenta, e que o check C45 de `tasks.md` aponta como pendentes: `a_short_lived_shell_pid_is_not_the_claude_pid` (PID que não confere cai no aviso, sem resume), `a_claude_gone_after_arrival_is_resumed` (`claude` conferido na chegada e ausente no clique leva ao resume) e `a_reused_pid_is_not_a_live_claude` (mesmo PID, `comm` ou `starttime` diferente, não bloqueia o resume); mais o do neto que segura o stdout, em que o `Abrir` volta no prazo.

### Modo de captura

- **Purpose**: UIW-30.
- **Location**: `widget/src/capture.rs` (novo) + argumento em `main.rs`
- **Interfaces**: `capture::fixture(name) -> Option<(ViewModel, Theme, Size)>` (puro, testado: `expandido-claro`, `expandido-escuro`, `recolhido-pendente`, `recolhido-rodando`, com os dados das capturas: `api-server`, `npm run test -- --coverage`, `frontend 12 min`, `infra`, `docs-site`…); `capture::run(name, path) -> ExitCode` cria a janela com `GDK_SCALE=2` e `set_size_request`, força `ColorScheme::ForceLight/ForceDark`, e depois do `map` espera largura e altura maiores que zero (a cada 50 ms, no máximo 2 s; o idle do `map` ainda vê 0×0). Se não alocar, sai com código diferente de zero. Renderiza com `gtk4::WidgetPaintable::new(Some(&window))` → `Snapshot` no tamanho lógico vezes `scale_factor` → `renderer.render_texture(node, None)`, compõe esse bitmap no centro de um canvas branco do tamanho da fixture (760×1240 ou 520×280) e grava o canvas com `texture.save_to_png(path)`
- **Saída**: PNG com o tamanho da captura correspondente (760×1240 ou 520×280); o fundo transparente fora da janela vira branco como nas capturas

### Ícone do app

- **Purpose**: UIW-27 a UIW-29.
- **Location**: `widget/assets/sentinel.svg` e `sentinel-128.png` (cópia sem alteração de `docs/assets/`), `src/installer/autostart.rs`
- **Interfaces**: instalador copia o SVG para `$XDG_DATA_HOME/icons/hicolor/scalable/apps/sentinel.svg` e o PNG para `.../128x128/apps/sentinel.png`; `.desktop` com `Icon=sentinel`; `uninstall` remove os dois

---

## Data Models

```rust
// persist.rs
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub collapsed: bool,
    #[serde(default = "pinned_default")]   // true
    pub pinned: bool,
}
```

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `widget.json` antigo sem `pinned` | `serde(default)` → `true` | Nenhum |
| Falha ao renderizar no `--capture` (sem display) | Mensagem no stderr, código 1 | Só no modo de captura |
| Ícone não instalado (install antigo) | Janela usa o ícone embutido; `.desktop` cai no ícone genérico | Ícone genérico no autostart até reinstalar |
| `_NET_WM_STATE_ABOVE` sem efeito (Chrome Wayland nativo, AD-012) | Alfinete continua mudando de cor e persistindo | Igual ao caminho manual de AD-012 |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| O endurecimento (`seen`, `Outcome::Down`, dono da porta) já está em `main` (PR #18) e mexeu em `model.rs`, `api.rs`, `ui.rs` | `widget/src/model.rs:126-140`, `ui.rs` | O redesenho não pode perder o envio do `seen` nem o `Daemon parado` | `view.rs` recebe o `ViewModel` já com o estado de conexão; o envio do `seen` continua em `ui.rs` depois de `view::build`; os testes de `widget_audit.rs` e `model.rs` do endurecimento não mudam |
| `WidgetPaintable` só desenha widget mapeado; precisa de display | `capture.rs` | `--capture` não roda no container | Roda no host (como os walks); a T1 é um spike que prova o PNG em escala 2 antes de qualquer tela. **Incerto**: não verifiquei se `GDK_SCALE=2` com XWayland dá exatamente 2x no PNG |
| Cantos arredondados e sombra da janela sem decoração | `ui.rs` (`set_decorated(false)`) | No X11 sem compositor os cantos ficam quadrados | Em GNOME há compositor; a captura compara o conteúdo da janela, a sombra é do mockup |
| `ui.rs` tem 500 linhas misturando ciclo de vida e montagem | `widget/src/ui.rs:302-430` (`paint`) | Mudança grande num arquivo só | `view.rs` absorve a montagem; `ui.rs` só troca `paint` por `view::build` |
| libadwaita compilado com `v1_2` | `widget/Cargo.toml` | Classes `accent`/`success`/`warning` e `StatusPage` existem desde 1.0; `caption-heading` desde 1.0 | Sem mudança de feature |
| Testes atuais que conferem `Sempre permitir`, `Abrir sessão`, `Dispensar` como rótulo e o texto da pílula | `widget/src/model.rs` (testes) | Quebram por AD-019/AD-023 | Únicas asserções que mudam (UIW-31); lista exata na T2/T4 |
| Ícone colorido no tema `hicolor` | instalador | Nenhum | — |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Onde mora o visual | `view.rs` sem regra + `ViewModel` puro | Regra 6 do método: tudo que muda o que aparece é testável sem display |
| CSS | Arquivo pequeno com cores nomeadas | Tema claro/escuro automático; teste garante que não há cor fixa |
| Captura | `WidgetPaintable` + `render_texture` | Sem ferramenta externa de screenshot (recusada no Wayland, AD-012) |
| Ícone embutido | `include_bytes!` | Evita `glib-build-tools`/gresource no build |
