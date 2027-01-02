# Interface do widget Specification

**Approved**: 2026-12-02 - user: "spec e design aprovados, pode seguir para as tasks"

## Problem Statement

O widget (`widget-flutuante`, fases 1–6) funciona, mas a tela é um retângulo genérico: texto e botões sem hierarquia, sem ícones, sem a linguagem do GNOME. O dono o descreveu como "feio", e um widget que incomoda tende a ser recolhido ou fechado, o que invalida a métrica de duas semanas de uso real (≥ 85% dos pedidos decididos por widget ou notificação). Este ciclo redesenha a janela e a pílula conforme o mockup aprovado, com GTK4 + libadwaita, sem mudar o contrato com o daemon.

## Goals

- [ ] As telas do widget batem com as três capturas do mockup (claro, escuro, pílula), julgadas pelo sub-agente de telas.
- [ ] O dono identifica a sessão que pede permissão por cor e ícone, sem ler o texto.
- [ ] Nenhuma regressão: testes atuais do widget passam; RSS e latência ficam dentro do medido na fase 6.
- [ ] O dono aprova a aparência ao fim do ciclo, sem reserva do tipo "ainda está feio" (critério de pronto do PRD).

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Funcionalidade nova além do que esta spec descreve | PRD: casca visual; o que entrou por pedido do dono na fase 6 está nas AD-028 a AD-031 |
| Ícone de bandeja (tray) | Não existe hoje; o dono incluiu só o ícone do app (AD-026) |
| Animações contínuas (spinner girando) | RNF-02 do PRD: CPU parada em repouso |
| Outras ferramentas (passo 4) e responder ao agente (passo 5) | Roadmap |
| Mudanças na API ou no contrato do daemon | PRD: não mexe em contrato; a rota `POST /v1/sessions/{id}/open` continua a mesma (AD-028 muda só o comportamento atrás dela) |
| Biblioteca de UI nova | RNF-04 do PRD |

Fora do escopo continua o acima: tray, animações, outras ferramentas, responder ao agente, biblioteca de UI nova e mudanças de contrato. Abrir com caminho de verdade, a trava de posição do alfinete, o `×` que fecha o widget e a instância única entraram por pedido do dono na fase 6, depois da aprovação desta spec, e estão registrados nas AD-028 a AD-031.

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Rótulos dos botões | Como no mockup: `Aprovar`, `Negar`, `Sempre`, `Abrir` e um `×`; tooltip e nome acessível completos: `Sempre permitir: <regra>`, `Abrir sessão`, `Dispensar` | Dono: "Mockup + tooltip completo (Recommended)" (AD-019) | y |
| Conteúdo do pedido | Bloco mono do mockup com todas as linhas do corpo atual (assunto, `Novo conteúdo:`, `⚠ fora do sandbox`); a linha de aviso com a cor de aviso | Dono: "Bloco mono com o corpo inteiro (Recommended)" (AD-020) | y |
| Alfinete | Liga/desliga o sempre no topo de AD-012 e trava a posição da janela (AD-029); estado persistido no `widget.json`; azul quando ligado | Dono: "Liga/desliga sempre no topo (Recommended)" (AD-021) | y |
| Ponto do cabeçalho | Azul conectado; cinza com `Daemon parado` quando o stream cai | Dono: "Conexão com o daemon (Recommended)" (AD-022) | y |
| Texto da pílula | Contagens não zero em quatro partes, na ordem da lista: `pendente`, `rodando`, `esperando`, `terminou`; só `pendente` flexiona (`1 pendente`, `2 pendentes`); `Nenhuma sessão` só sem sessão visível | Dono: "Regra do mockup" (AD-023), revista pelo dono em 2026-12-09 ("Contar esperando e terminou") e aprovada pelo Tech Lead (AD-036) | y |
| Largura | 340 px | Dono: "340 px como o mockup (Recommended)" (AD-024) | y |
| Como tirar as fotos de verificação | `sentinel-widget --capture <estado> <arquivo.png>` renderiza a janela com dados fixos num PNG em escala 2, no host | Dono: "Modo de captura no widget (Recommended)" (AD-025) | y |
| Ícone do app | Incluído: ícone simbólico do Sentinel usado na janela e no `.desktop` do autostart | Dono: "Incluir ícone do app" (AD-026) | y |
| Desenho do ícone | O desenho do dono: `docs/assets/icone-sentinel.svg` (fonte) e `docs/assets/icone-sentinel-128.png`, sem redesenho | Dono enviou os arquivos em 2026-12-02 (AD-026) | y |
| Escala das capturas | As capturas são escala 2 (760×1240 = janela de 380×620 lógicos com sombra; a janela ocupa 340 px) | Medido nos PNG | n |
| Ícones de estado | Ícones simbólicos do tema Adwaita: aviso (`dialog-warning-symbolic`), pergunta (`dialog-question-symbolic`), carregando (`process-working-symbolic`, estático), concluído (`object-select-symbolic`) | Mais próximos do mockup e já presentes no GNOME | n |
| Cores dos estados | Classes semânticas do Adwaita: Pede permissão = `warning`, Esperando você = `accent`, Rodando = neutra (`dim-label`), Terminou = `success` | Batem com o mockup e acompanham o tema | n |
| Esperando você sem `×` | Como no mockup: só `Abrir`; `×` (Dispensar) só em Terminou | Dono: "Como o mockup (Recommended)" (AD-019) | y |
| Seleção por teclado (WID-46) | Pedido selecionado com o anel de foco padrão do Adwaita | O mockup não desenha seleção | n |
| Rótulo do botão de recolher | Só o ícone `pan-down-symbolic` (aberto) / clique na pílula expande; tooltip `Recolher` | Como no mockup | n |
| Contraste | Só cores do tema Adwaita; nenhuma cor fixa | RNF-03 do PRD (WCAG AA) e UI-05 | n |

**Open questions:** none - todas as decisões de produto respondidas pelo dono; os defaults acima marcados `n` ficam para correção.

---

## User Stories

### P1: Lista de sessões com hierarquia ⭐ MVP

**User Story**: Como dono olhando o widget de canto de olho, quero ver cada sessão com cor, ícone, nome em destaque e estado em texto secundário, para achar a que pede permissão em menos de um segundo.

**Why P1**: Cenário 1 do PRD (varredura rápida), UI-01, UI-02, UI-06.

**Acceptance Criteria**:

1. WHEN o widget está aberto no tema claro com uma sessão pedindo permissão e uma rodando THEN o widget SHALL mostrar a tela em `.specs/features/widget-interface/captures/expandido-claro.png` (UIW-01).
2. WHEN o widget está aberto no tema escuro com sessões nos quatro estados THEN o widget SHALL mostrar a tela em `.specs/features/widget-interface/captures/expandido-escuro.png` (UIW-02).
3. The widget SHALL agrupar as sessões sob os títulos `PEDE PERMISSÃO`, `ESPERANDO VOCÊ`, `RODANDO` e `TERMINOU`, nessa ordem, omitindo grupos vazios (UIW-03).
4. The widget SHALL mostrar em cada linha de sessão o nome em destaque e, abaixo, `<Estado> · <tempo>`; em Esperando você e Terminou, o `snippet` entre aspas no lugar do estado, cortado com `…` numa linha (UIW-04).
5. The widget SHALL dar a cada estado um ícone e uma cor distintos, os quatro diferentes entre si (UIW-05).
6. The widget SHALL usar só espaçamentos múltiplos de 4 px (UIW-06).

**Independent Test**: `sentinel-widget --capture expandido-claro` e `--capture expandido-escuro` geram PNGs que o sub-agente de telas compara com as capturas.

---

### P1: Pedido de permissão legível ⭐ MVP

**User Story**: Como dono, quero o pedido num card com o comando em fonte mono e o botão esperado em destaque, para decidir rápido sem perder nada do que aprovo.

**Why P1**: UI-03, UI-08; AD-006/007/009/010 continuam.

**Acceptance Criteria**:

1. The widget SHALL mostrar o corpo do pedido (o mesmo `body` do daemon, com escapes e cortes de AD-006) num bloco de fonte monoespaçada, uma linha por linha do corpo, com o nome da ferramenta na cor de destaque (UIW-07).
2. WHEN o corpo tem a linha `⚠ fora do sandbox` THEN o widget SHALL mostrá-la na cor de aviso (UIW-08).
3. The widget SHALL mostrar `Aprovar` com a classe `suggested-action`, `Negar` com `destructive-action` e `Sempre` sem classe de destaque, na mesma linha (UIW-09).
4. WHERE o pedido tem `can_always = true` the widget SHALL mostrar `Sempre` com o tooltip e o nome acessível `Sempre permitir: <regra>` (UIW-10).
5. The card do pedido SHALL mostrar `Pede permissão · <tempo desde a chegada do pedido>` (UIW-11).

**Independent Test**: Teste unitário do `ViewModel`: corpo com três linhas gera três linhas mono; aviso marcado; rótulos e tooltips.

---

### P1: Pílula com urgência ⭐ MVP

**User Story**: Como dono com o widget recolhido, quero que a pílula grite quando há pedido pendente, para notar de canto de olho.

**Why P1**: Cenário 2 do PRD, UI-04.

**Acceptance Criteria**:

1. WHEN o widget está recolhido com pelo menos um pedido pendente THEN o widget SHALL mostrar a pílula de cima de `.specs/features/widget-interface/captures/recolhido-pilula.png` (ponto âmbar, borda de aviso, contagem de pendentes em negrito) (UIW-12).
2. WHEN o widget está recolhido sem pedido pendente e com sessões rodando THEN o widget SHALL mostrar a pílula de baixo de `.specs/features/widget-interface/captures/recolhido-pilula.png` (ponto verde) (UIW-13).
3. The pílula SHALL mostrar só as contagens diferentes de zero, na ordem `pendente · rodando · esperando · terminou`, separadas por ` · `, com `pendente`/`pendentes` conforme o número e `rodando`, `esperando` e `terminou` invariáveis (UIW-14, AD-036).
4. WHEN não há sessão visível THEN a pílula SHALL mostrar `Nenhuma sessão` com ponto cinza; sessões dispensadas não contam (UIW-15, AD-036).
5. WHEN o usuário clica na pílula THEN o widget SHALL expandir (UIW-16).
6. The pílula SHALL usar o tom de aviso com pendente, o de sucesso com rodando e sem pendente, o de destaque com só esperando e o neutro com só terminou. Ela SHALL NOT cortar uma parte ao meio: quando o texto completo não couber em 340 px, SHALL tirar partes inteiras, primeiro `terminou` e depois `rodando`, sem nunca tirar `pendente` nem `esperando`, e SHALL levar o texto completo ao tooltip; o `…` SHALL aparecer só se `pendente` e `esperando` sozinhos ainda não couberem (UIW-14, AD-036).

**Independent Test**: Teste unitário do texto e do tom da pílula para (1,1), (0,2), (2,0), (0,0), só esperando, só terminou e as quatro partes juntas.

---

### P1: Tema e estados do cabeçalho ⭐ MVP

**User Story**: Como dono que alterna tema claro/escuro, quero que o widget acompanhe e mostre se está conectado e se está no topo.

**Why P1**: Cenário 3 do PRD, UI-05, AD-021, AD-022, AD-029, AD-030, AD-031.

**Acceptance Criteria**:

1. WHEN o tema do sistema muda entre claro e escuro THEN o widget SHALL trocar de tema na hora, via `Adw.StyleManager`, sem reiniciar (UIW-17).
2. The widget SHALL usar só cores e classes do tema Adwaita, sem cor fixa no CSS (UIW-18).
3. The cabeçalho SHALL mostrar o ponto, `Sentinel` e o selo `N sessões` (`1 sessão` no singular) com o total de sessões visíveis (UIW-19).
4. WHILE o stream está conectado the ponto SHALL ser azul (cor de destaque); WHILE está caído the ponto SHALL ser cinza e o cabeçalho SHALL mostrar `Daemon parado` (UIW-20).
5. WHEN o usuário clica no alfinete THEN o widget SHALL alternar o sempre no topo (AD-012), mostrar o alfinete azul quando ligado e cinza quando desligado, e gravar o estado no `widget.json` (UIW-21).
6. WHILE o alfinete está ligado the widget SHALL travar a posição da janela expandida, sem alça de arraste no cabeçalho; a pílula recolhida SHALL arrastar com o alfinete ligado ou desligado, sem mudar o estado dele (UIW-21, AD-029, AD-075).
7. WHEN o widget abre THEN ele SHALL restaurar o estado do alfinete gravado; sem estado gravado, ligado (UIW-22).
8. WHEN o usuário clica o `×` do cabeçalho THEN o widget SHALL gravar `x`, `y`, `collapsed` e `pinned` e encerrar o processo do widget, sem derrubar o daemon (UIW-43, AD-030).
9. The `×` do cabeçalho SHALL ter o tooltip e o nome acessível `Fechar o widget`, distintos de `Dispensar` do card (UIW-43, AD-030).
10. WHEN o widget é lançado de novo THEN ele SHALL apresentar a janela existente, sem abrir uma segunda com o seu próprio estado (UIW-44, AD-031).

**Independent Test**: Teste unitário de `persist` com o campo novo; teste do `ViewModel` do cabeçalho conectado/caído; teste estrutural de `view::drag_area` (com o alfinete ligado, nenhum `GtkWindowHandle` no cabeçalho); teste de `close_widget` gravando `x`, `y`, `collapsed` e `pinned` antes de encerrar.

---

### P2: Estado vazio e ações da sessão

**User Story**: Como dono, quero que o widget vazio pareça intencional e que abrir/dispensar seja direto.

**Why P2**: Cenário 4 do PRD, UI-07, AD-028.

**Acceptance Criteria**:

1. WHEN não há sessão visível THEN o widget SHALL mostrar um `Adw.StatusPage` com o ícone do app e o título `Nenhuma sessão ativa` (UIW-23).
2. WHEN o usuário clica `Abrir` numa sessão em Esperando você ou Terminou THEN o widget SHALL pedir ao daemon o mesmo `open` de hoje (WID-40) (UIW-24).
3. WHEN o usuário clica `Abrir` THEN o daemon SHALL focar o worktree do Orca quando a sessão roda nele, SHALL abrir um terminal com `claude --resume <id>` só quando o processo original do Claude é conhecido e não existe mais, e SHALL cair no aviso com o diretório copiado nos demais casos (UIW-42, AD-028). O processo conta como vivo apenas se `/proc/<pid>` existe, `comm` é `claude` e o `starttime` é o guardado na chegada do hook; fora disso conta como terminado, e o resume é permitido. O PID e o `starttime` guardados vêm do hook, que sobe a própria cadeia de ancestrais (no máximo 16 níveis) até o primeiro processo com `comm == "claude"`; o daemon os confere em `/proc` na chegada e, divergindo ou sem PID, a sessão fica sem PID e não há resume.
4. WHEN o usuário clica `×` numa sessão em Terminou THEN o widget SHALL pedir ao daemon o mesmo `dismiss` de hoje (WID-41) (UIW-25).
5. The `×` SHALL ter o tooltip e o nome acessível `Dispensar`, e `Abrir` SHALL ter `Abrir sessão` (UIW-26).

**Independent Test**: Teste do `ViewModel` vazio e dos botões por estado.

---

### P2: Ícone do app

**User Story**: Como dono, quero um ícone do Sentinel na janela e no autostart, consistente com o novo visual.

**Why P2**: Questão em aberto do PRD, decidida em AD-026.

**Acceptance Criteria**:

1. The repositório SHALL instalar como ícone do app o desenho do dono, `docs/assets/icone-sentinel.svg` e o PNG em `.specs/features/widget-interface/captures/icone-sentinel-128.png`, sem alteração do desenho (UIW-27).
2. WHEN `sentinel install` cria o `.desktop` do autostart THEN o arquivo SHALL ter a linha `Icon=` apontando para o ícone instalado (UIW-28).
3. The janela do widget SHALL usar o ícone do app (UIW-29).

**Independent Test**: Teste de `installer::autostart` confere a linha `Icon=`.

---

### P1: Modo de captura e não regressão ⭐ MVP

**User Story**: Como revisor, quero gerar as telas com dados fixos e provar que nada do comportamento mudou.

**Why P1**: AD-025; RNF-01, RNF-02 do PRD.

**Acceptance Criteria**:

1. WHEN `sentinel-widget --capture <expandido-claro|expandido-escuro|recolhido-pendente|recolhido-rodando> <arquivo.png>` roda THEN o widget SHALL gravar um PNG em escala 2 com os dados fixos do estado, sem conectar ao daemon, e sair com código 0 (UIW-30).
2. The testes atuais do widget e do daemon SHALL passar, mudando só as asserções de rótulo e de texto da pílula que AD-019 e AD-023 alteram (UIW-31).
3. The widget aberto ocioso SHALL ficar com RSS e CPU dentro do medido em `verification.md` da fase 6 (UIW-32).
4. The binário `sentinel-widget` SHALL não ganhar dependência de UI nova além de `gtk4` e `libadwaita` (UIW-33).

**Independent Test**: `--capture` dos quatro estados; `dev/cargo test`; medida de RSS.

---

## Edge Cases

- WHEN um nome de sessão não cabe na largura THEN o widget SHALL cortá-lo com `…` numa linha, sem quebrar o layout (UIW-34).
- WHEN uma sessão tem mais de um pedido pendente THEN o widget SHALL mostrar um card por pedido, na ordem de chegada (UIW-35).
- WHEN a pílula mostra `Já resolvido` após um 409 THEN o card SHALL mostrar o texto no lugar dos botões, como hoje (WID-17) (UIW-36).

---

## Implicit-requirement sweep

| Dimension | Coverage |
| --------- | -------- |
| Input validation & bounds | UIW-04, UIW-34 (cortes); texto do pedido já escapado pelo daemon (AD-006) |
| Failure / partial-failure states | UIW-20 (daemon parado), UIW-36 |
| Idempotency / retry / duplicate handling | N/A because nenhuma ação nova; as ações seguem WID-13/40/41 |
| Auth boundaries & rate limits | N/A because nenhuma chamada nova; dono da porta segue AD-013 quando mergeado |
| Concurrency / ordering | UIW-03, UIW-35 |
| Data lifecycle / expiry | UIW-21/22 (alfinete persistido no `widget.json`, sem dado sensível) |
| Observability | N/A because só visual |
| External-dependency failure | UIW-17 (tema), UIW-20 |
| State-transition integrity | UIW-12–16 (variantes da pílula), UIW-21 |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| UIW-01 | P1: Lista (UI-01, UI-02) | - | Pending |
| UIW-02 | P1: Lista (UI-01, UI-05) | - | Pending |
| UIW-03 | P1: Lista | Phase 2 | Done |
| UIW-04 | P1: Lista (UI-02) | Phase 2 | Done |
| UIW-05 | P1: Lista (UI-01) | Phase 2 | Done |
| UIW-06 | P1: Lista (UI-06) | Phase 3 | Done |
| UIW-07 | P1: Pedido (UI-08) | Phase 2 | In progress |
| UIW-08 | P1: Pedido (AD-010) | Phase 2 | In progress |
| UIW-09 | P1: Pedido (UI-03) | Phase 2 | In progress |
| UIW-10 | P1: Pedido (AD-019) | Phase 2 | In progress |
| UIW-11 | P1: Pedido | Phase 2 | In progress |
| UIW-12 | P1: Pílula (UI-04) | - | Pending |
| UIW-13 | P1: Pílula (UI-04) | - | Pending |
| UIW-14 | P1: Pílula (AD-036) | Phase 6 | Done - texto com as quatro partes e limite de 340 px |
| UIW-15 | P1: Pílula (AD-036) | Phase 6 | Done - Nenhuma sessão só sem sessão visível |
| UIW-16 | P1: Pílula | - | Pending |
| UIW-17 | P1: Tema (UI-05) | - | Pending |
| UIW-18 | P1: Tema (RNF-03) | Phase 3 | Done |
| UIW-19 | P1: Cabeçalho | Phase 2 | In progress |
| UIW-20 | P1: Cabeçalho (AD-022) | Phase 2 | In progress |
| UIW-21 | P1: Cabeçalho (AD-021, AD-029) | Phase 6 | Done |
| UIW-22 | P1: Cabeçalho (AD-021) | Phase 6 | Done |
| UIW-23 | P2: Vazio (UI-07) | - | Pending |
| UIW-24 | P2: Ações | Phase 2 | In progress |
| UIW-25 | P2: Ações | Phase 2 | In progress |
| UIW-26 | P2: Ações (AD-019) | Phase 2 | Done |
| UIW-27 | P2: Ícone (AD-026) | Phase 4 | Done |
| UIW-28 | P2: Ícone (AD-026) | Phase 4 | Done |
| UIW-29 | P2: Ícone (AD-026) | - | Pending |
| UIW-30 | P1: Captura (AD-025) | Phase 4 | Done |
| UIW-31 | P1: Não regressão (RNF-01) | - | Pending |
| UIW-32 | P1: Não regressão (RNF-02) | - | Pending |
| UIW-33 | P1: Não regressão (RNF-04) | Phase 5 | Done |
| UIW-34 | Edge cases | - | Pending |
| UIW-35 | Edge cases | Phase 2 | Done |
| UIW-36 | Edge cases | Phase 2 | Done |
| UIW-42 | P2: Ações (AD-028) | Phase 6 | In progress - a ordem do worktree e do terminal está no código; o resume só com o `claude` conhecido (hook sobe a cadeia, daemon confere) e ausente (`comm` + `starttime`) fica para o PR de acompanhamento |
| UIW-43 | P1: Cabeçalho (AD-030) | Phase 6 | Done |
| UIW-44 | P1: Cabeçalho (AD-031) | - | Done - o guard `active_window()` está no código e o walk de C44 foi registrado em `verification.md` (2026-12-06, Dev II, debug de `e17328b`; o trecho é idêntico ao da main) |

**Coverage:** 39 total, 18 done, 10 in progress, 11 pending.

Os critérios UIW-42 a UIW-44 entraram depois da aprovação, por pedido do dono na fase 6 (AD-028 a AD-031). Os checks estão em `tasks.md` (C42 a C45). A UIW-44 saiu de In progress com o walk de C44 registrado em `verification.md` (2026-12-06), porque nenhum teste de unidade exercita o `active_window()`: ele só responde com um app mapeado. Os IDs UIW-37 a UIW-41 pertencem às tarefas da fase 6 em `tasks.md` e não são citados nesta spec. As linhas de UIW-01 a UIW-36 mantêm o status que a tabela já tinha; só UIW-21 e UIW-22 foram revistas aqui, porque a fase 6 as entregou (C21 e C22 em `tasks.md`) e porque UIW-21 passou a incluir a trava de posição (AD-029).

---

## Differences from the source

As capturas do mockup são a fonte e valem como estão. O produto se afasta delas, ou da spec aprovada `widget-flutuante`, nestes pontos:

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| Mockup: card do pedido com uma linha (`Bash · npm run test …`) | Todas as linhas do corpo atual no bloco mono (com uma linha só, igual ao mockup) | y - AD-020 |
| Mockup: não desenha o estado sem conexão | Ponto cinza e `Daemon parado` no cabeçalho | y - AD-022 |
| `widget-flutuante` WID-49: `Sempre permitir`, `Abrir sessão`, `Dispensar` escritos | `Sempre`, `Abrir`, `×` com tooltip completo | y - AD-019 |
| `widget-flutuante` WID-42: ~310 px | 340 px | y - AD-024 |
| `widget-flutuante` WID-44: `N pendentes · M rodando` | Contagens não zero em quatro partes: pendente, rodando, esperando, terminou | y - AD-036 (substitui o texto da AD-023) |
| `widget-flutuante` WID-41: Dispensar em Terminou e Esperando você | `×` só em Terminou, como o mockup | y - AD-019 |

## Sources

- `docs/PRD Interface do widget.md` (2026-11-29, PM) - UI-01 a UI-09, RNF-01 a RNF-04
- ![expandido-claro](captures/expandido-claro.png) - binding - janela expandida, tema claro: Pede permissão (api-server, Bash, Aprovar/Negar/Sempre) e Rodando (frontend)
- ![expandido-escuro](captures/expandido-escuro.png) - binding - janela expandida, tema escuro: os quatro estados, Abrir e `×`
- ![recolhido-pilula](captures/recolhido-pilula.png) - binding - pílula com pendente (âmbar) e só rodando (verde)
- ![icone-sentinel-128](captures/icone-sentinel-128.png) - binding - ícone do app, desenho do dono (fonte vetorial em `docs/assets/icone-sentinel.svg`)
- `.specs/features/widget-flutuante/spec.md` - WID-01 a WID-54
- `.specs/STATE.md` AD-006, AD-007, AD-009, AD-010, AD-012, AD-028 a AD-031
- `widget/src/ui.rs`, `widget/src/model.rs` @ `5e67969`

---

## Success Criteria

- [ ] Sub-agente de telas julga as quatro capturas `--capture` iguais às do mockup.
- [ ] Walk no GNOME 46 do dono: alternar tema claro/escuro com o widget aberto troca na hora.
- [ ] Dono aprova a aparência ao fim do ciclo.
