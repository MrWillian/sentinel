# origem-sessao screens

**Verifier**: independent sub-agent (author != verifier)
**Round**: 1
pictures: author's

No separate reference capture/mockup exists inside this repository (the "origem v2" mockup and symbol previews live outside git), and no browser is available; each author `.running.png` was judged against the state fixed by `spec.md` and `design.md`.

| Screen | Compared with | Verdict | Finding |
| --- | --- | --- | --- |
| `captures/origem-expandido-claro.running.png` | `spec.md` / `design.md` (author's capture, light theme) | matches | none |
| `captures/origem-expandido-escuro.running.png` | `spec.md` / `design.md` (author's capture, dark theme) | matches | none |
| `captures/origem-nome-longo.running.png` | `spec.md` / `design.md` (author's capture, long names) | matches | none |
| `captures/origem-um-agente.running.png` | `spec.md` / `design.md` (author's capture, single agent) | matches | none |

### `captures/origem-expandido-claro.running.png`

| Element | Result | Picture draws |
| --- | --- | --- |
| Window frame/header: app icon, title `Sentinel`, state dot, pin, collapse chevron, close `×` | same | |
| Summary chips: `2 precisam de você` (amber), `1 rodando`, `1 terminou` | same | |
| Permission request card band: amber strip with Claude ring symbol (32 px, no state dot), warning icon, `Pede permissão`, time `agora` at right | same | |
| Permission request card body: session `dev-mobile`, text label `Claude`, second line only `workspace app-mobile` (no ` · time`), command excerpt `Bash · npm run test -- -- coverage`, `Aprovar` and `Negar` buttons | same | |
| Group header `ESPERANDO VOCÊ` | same | |
| `api-server` card: opencode brackets symbol with accent state dot at lower-right, name `api-server`, text label `opencode`, second line `projeto api-server · 2 min`, quoted excerpt, `Abrir` button | same | |
| Group header `RODANDO` | same | |
| `danio` card: Cursor triangle symbol with accent state dot, name `danio`, text label `Cursor`, second line `workspace danio · 5 min`, `Só observação neste agente` line | same | |
| Group header `TERMINOU` | same | |
| `docs-site` compact card: Claude ring symbol with success dot, name `docs-site`, text label `Claude`, `Abrir`, close `×`, second line `workspace guia · 1 min` | same | |
| Old `<Estado> · <tempo>` subtitle line absent on non-Terminou cards | same | |
| Agent text labels present in every card because three distinct agents (Claude, opencode, Cursor) are listed | same | |
| Symbols distinguish agents by shape (ring, brackets, triangle) as well as color; light-theme SVGs decode | same | |
| Arrangement and 340 px fit: symbol replaces the state-icon square on the left, label on the name row, place/time second line, no overlap or overflow | same | |

### `captures/origem-expandido-escuro.running.png`

| Element | Result | Picture draws |
| --- | --- | --- |
| Window frame/header in dark theme: app icon, title `Sentinel`, state dot, pin, collapse chevron, close `×` | same | |
| Summary chips: `2 precisam de você` (amber), `1 rodando`, `1 terminou` | same | |
| Permission request card band: amber strip with dark-theme Claude ring symbol, warning icon, `Pede permissão`, time `agora` at right | same | |
| Permission request card body: session `dev-mobile`, label `Claude`, second line only `workspace app-mobile`, command excerpt, `Aprovar` and `Negar` buttons | same | |
| Group header `ESPERANDO VOCÊ` | same | |
| `api-server` card: dark-theme opencode brackets symbol with accent dot, label `opencode`, second line `projeto api-server · 2 min`, quoted excerpt, `Abrir` | same | |
| Group header `RODANDO` | same | |
| `danio` card: dark-theme Cursor triangle symbol with accent dot, label `Cursor`, second line `workspace danio · 5 min`, `Só observação neste agente` | same | |
| Group header `TERMINOU` | same | |
| `docs-site` compact card: dark-theme Claude ring symbol with success dot, label `Claude`, `Abrir`, close `×`, second line `workspace guia · 1 min` | same | |
| Old `<Estado> · <tempo>` subtitle line absent | same | |
| Agent labels shown for all three distinct agents; shapes distinct by outline; dark-theme SVGs decode and stay legible on dark surfaces | same | |
| Arrangement and 340 px fit within the dark widget | same | |

### `captures/origem-nome-longo.running.png`

| Element | Result | Picture draws |
| --- | --- | --- |
| Window frame/header: app icon, title `Sentinel`, state dot, pin, collapse chevron, close `×` | same | |
| Summary chips: `1 precisa de você`, `2 rodando`, `1 terminou` | same | |
| Permission request card band: Claude ring symbol, warning icon, `Pede permissão`, time `agora` at right | same | |
| Permission request card body: truncated session `refatoracao-do-modulo-d…`, label `Claude`, second line only truncated place `workspace Migração do ba…` (no time in line), command excerpt, `Aprovar` and `Negar` | same | |
| Group header `RODANDO` | same | |
| Cursor card: Cursor triangle symbol with accent dot, truncated session `refatoracao-do-mod…`, label `Cursor`, second line `workspace Migração d… · 2 h 5 min` with time uncut | same | |
| Unknown-agent card: hexagon symbol with accent dot, truncated session `refatoracao-do…`, truncated agent value `agente-aind…` in text, second line `projeto refatoracao-do-m… · 7 min` with time uncut | same | |
| Group header `TERMINOU` | same | |
| `Terminou` compact card: opencode brackets symbol with success dot, truncated session `refator…`, label `opencode`, `Abrir`, close `×`, second line `workspace Migração do b… · 1 min` with time uncut | same | |
| Truncation rule: long session, workspace, project and agent text cut on one line with ellipsis; all times (`2 h 5 min`, `7 min`, `1 min`) fully visible | same | |
| 340 px fit: all cards stay inside the widget with no overflow or clipped time | same | |
| Old `<Estado> · <tempo>` subtitle line absent | same | |

### `captures/origem-um-agente.running.png`

| Element | Result | Picture draws |
| --- | --- | --- |
| Window frame/header: app icon, title `Sentinel`, state dot, pin, collapse chevron, close `×` | same | |
| Summary chips: `0 precisam de você`, `2 rodando`, `1 terminou` | same | |
| Group header `RODANDO` | same | |
| `sentinel (b2)` card: Claude ring symbol with accent dot, name `sentinel (b2)`, no agent text label, second line `workspace tern · 1 h 5 min` | same | |
| `sentinel (a1)` card: Claude ring symbol with accent dot, name `sentinel (a1)`, no agent text label, second line `workspace danio · 12 min` | same | |
| Group header `TERMINOU` | same | |
| `site` compact card: Claude ring symbol with success dot, name `site`, no agent text label, `Abrir`, close `×`, second line `projeto site · agora` | same | |
| One known agent only: symbol shown on every card including `Terminou`, text label hidden on every card | same | |
| Symbols still take the left-square position with state dot; second line shows place and time; old `<Estado> · <tempo>` subtitle absent | same | |
| Arrangement and 340 px fit within the widget | same | |
