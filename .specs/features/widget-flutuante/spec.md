# Widget flutuante Specification

**Approved**: 2026-11-28 - user: "spec aprovada, pode seguir para o design e tasks"

## Problem Statement

As notificações do MVP resolvem um pedido de cada vez, mas não mostram o conjunto: com várias sessões do Claude Code não há lugar que diga qual pede permissão, qual espera o usuário, qual está rodando e qual terminou. O widget é uma janela pequena e sempre visível que mostra isso e deixa decidir os pedidos por ela, como um novo cliente da API do `sentinel daemon`, sem criar um segundo caminho de decisão. O risco de o GNOME esconder os botões das notificações (spike T2 do MVP) continua aberto, e o widget é a saída para ele.

## Goals

- [ ] Em duas semanas de uso real, ≥ 85% dos pedidos são resolvidos pelo widget ou pela notificação (`source` em `widget` ou `notification` no `events.jsonl`).
- [ ] Mediana entre pedido e decisão ≤ 8 s (`latency_ms`); pedidos no timeout ≤ 5% (`source = timeout`).
- [ ] Zero agentes travados ou aprovados sem clique por causa do widget.
- [ ] Widget aberto ≤ 80 MB de RSS; daemon ocioso continua ≤ 30 MB.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Responder ou dar instruções ao agente | Passo 5 do roadmap |
| Cursor, Orca, Codex, Gemini | Passo 4 do roadmap |
| Histórico completo da conversa da sessão | O widget mostra só o trecho final (WID-15) |
| Atalho global que decide pedidos | D-7: aprovar sem ver o pedido enfraquece RNF-01 |
| Contador regressivo até o timeout (RW-11 do PRD) | Decisão do dono em 2026-11-28: fora da v1 |
| Linha de atividade ao vivo (`PostToolUse`, ex.: `Edit · README.md`) | D-5 (c) adiado: mais tráfego e log |
| Extensão do GNOME Shell (sempre no topo ou foco de janela no Wayland) | D-4 (b) e AD-003: fica para depois |
| macOS, Windows e uso remoto | PRD: só Linux local |
| Walks em KDE e X11 | RNW-07: seguem freedesktop, teste manual não executado, como no MVP |
| Telemetria | RNW-11 |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| D-1 Widget e notificações | (c) Notificações de permissão só quando nenhum widget está conectado ao stream | Dono: "Notif. só sem widget (Recommended)" | y |
| D-2 Stack da UI | GTK4 + libadwaita via `gtk4-rs` | Dono: "GTK4, binário separado (Recommended)". Substitui o "widget Tauri" citado em AD-002/AD-004 | y |
| D-3 Onde mora o código | Workspace Cargo com o crate `sentinel` e um novo crate binário `sentinel-widget`, que usa `protocol.rs` e `config.rs` como biblioteca | Mesma resposta. Hook não carrega GTK (WID-34) | y |
| Regras de exibição do pedido | As mesmas da notificação: escapes de invisíveis (SEC-06–08, VIS-01–04), corte 120 + … + 79 (AD-006), linha `Novo conteúdo:` de Edit/Write (AD-009), `⚠ fora do sandbox` sem "Sempre permitir" (AD-010). RW-06 do PRD ("truncado em 200") não vale | Dono: "Mesmas regras (Recommended)". O PRD (2026-11-18) é anterior a AD-006–AD-010 | y |
| Pré-requisitos | Spike T2 e walk C64 do MVP e o spike D-4 são as primeiras tarefas; o resultado do spike D-4 decide WID-19 antes da UI | Dono: "Tarefas iniciais da spec (Recommended)" | y |
| D-4 Sempre no topo no GNOME Wayland | Decidido pelo spike: padrão (a) XWayland + `_NET_WM_STATE_ABOVE`; alternativa (c) o usuário marca "Sempre no topo" (Alt+Espaço). O resultado vira AD antes da UI | PRD: spike antes de decidir; dono escolheu fazer o spike como tarefa inicial | y |
| D-5 Estado "Rodando" | Hook não bloqueante `UserPromptSubmit` via `POST /v1/event`, registrado por `install` | Dono: "+ UserPromptSubmit (Recommended)" | y |
| D-6 Atualização | Stream SSE `GET /v1/stream` | Dono: "SSE + teclas só focado (Recommended)" | y |
| D-7 Teclado | Enter/Esc/setas só com o widget focado; nenhum atalho global | Mesma resposta | y |
| D-8 Início | `sentinel install` cria `~/.config/autostart/sentinel-widget.desktop`; `uninstall` remove | Dono: "Autostart pelo install (Recommended)" | y |
| Dispensar (RW-14) | Limpa o estado da sessão no daemon e fecha a notificação de status dela | Dono: "Dispensar fecha notif.; sem contador (Recommended)" | y |
| Numeração das decisões | As decisões deste ciclo entram como AD-011 em diante | O PRD diz "AD-006 em diante", mas AD-006–AD-010 já existem em `.specs/STATE.md` | n |
| Checagem do dono da porta no widget | O widget faz a mesma checagem de AD-008 (`/proc/net/tcp`, uid) antes de mandar o token | O PRD não cita; AD-008 vale para todo cliente que manda o token (hook e status) | n |
| Formato do stream | Eventos SSE nomeados `snapshot`, `session`, `request`; `data` é JSON. `snapshot` traz o mesmo corpo de `GET /v1/sessions`; `request` segue o exemplo do PRD; `session` traz o `SessionInfo` de RD-01, ou `{"id": ..., "status": "gone"}` quando a sessão sai | Exemplo do PRD; um formato só para lista e diffs | n |
| Keep-alive do stream | Comentário SSE `: ping` a cada 15 s | Detecta cliente morto sem esperar o TCP; barato | n |
| Mais de um widget conectado | Todos recebem o stream; as notificações só voltam quando o último cai | RD-04 fala em "último cliente" | n |
| Widget conecta com notificações de permissão já na tela | As notificações existentes ficam; o primeiro clique (widget ou notificação) decide | Fechar notificações ao conectar é mudança de comportamento que o PRD não pede | n |
| Último widget cai | O daemon mostra a notificação de cada pedido ainda pendente na hora em que detecta a queda | Walk do PRD: "notificação aparece em até 1 s" | n |
| `always` num pedido sem regra (`can_always = false`) | `POST /v1/requests/{id}/decision` responde `409` e não resolve o pedido | Mesmo código do "já resolvido"; o widget nunca mostra o botão nesse caso | n |
| Corpo de erro da API | `409`/`400`/`404` com `{"error": "<motivo>"}` | Igual ao estilo do daemon atual | n |
| Ação desconhecida no corpo de RD-02 | `400`, pedido intocado | Entrada malformada nunca decide (RNF-01) | n |
| Arquivo de posição e modo | `$XDG_STATE_HOME/sentinel/widget.json` (padrão `~/.local/state/sentinel/`) | Mesmo diretório do `events.jsonl`; não é config do usuário | n |
| "Já resolvido" | Mensagem `Já resolvido` no lugar dos botões por 2 s | RW-10 do PRD | n |
| Tempo no estado | Mostrado em minutos inteiros (`agora`, `3 min`, `1 h 5 min`) | O PRD pede "tempo no estado" sem formato | n |
| Mensagem de daemon fora | `Daemon parado` e reconexão a cada 2 s, também quando o token é recusado (`401`) ou a porta é de outro uid | RW-19 do PRD; a causa fica no stderr do widget | n |

**Open questions:** none - todas as decisões de produto respondidas pelo dono; os defaults técnicos acima ficam para correção.

---

## User Stories

### P1: Ver todas as sessões num lugar ⭐ MVP

**User Story**: Como pessoa rodando várias sessões do Claude Code, quero ver numa janela só cada sessão e o estado dela, para saber qual precisa de mim sem trocar de janela.

**Why P1**: É o objetivo principal do PRD; as notificações não dão essa visão.

**Acceptance Criteria**:

1. WHEN o widget recebe o snapshot do daemon THEN o widget SHALL listar cada sessão ativa com o nome dado por `State::display_name` (pasta do `cwd`, mais os 4 primeiros caracteres do id quando outra sessão ativa tem a mesma pasta), o estado e o tempo no estado (WID-01).
2. WHILE a sessão tem pelo menos um pedido pendente the daemon SHALL informar o estado `pede_permissao` (WID-02).
3. WHILE a sessão não tem pedido pendente e o último evento é `Notification` de tipo `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog` ou `agent_needs_input` the daemon SHALL informar o estado `esperando` (WID-03).
4. WHILE a sessão não tem pedido pendente e o último evento é `UserPromptSubmit` ou uma decisão de permissão the daemon SHALL informar o estado `rodando` (WID-04).
5. WHILE a sessão não tem pedido pendente e o último evento é `Stop` the daemon SHALL informar o estado `terminou` (WID-05).
6. The widget SHALL ordenar a lista em Pede permissão, Esperando você, Rodando, Terminou e, dentro de cada grupo, pelo `state_since` mais antigo primeiro (WID-06).
7. WHEN uma sessão ou pedido muda no daemon THEN o daemon SHALL enviar o evento correspondente no stream em até 500 ms (WID-07).
8. WHEN o daemon expira uma sessão pelo TTL (60 min) THEN o stream SHALL enviar `session` com `"status": "gone"` e o widget SHALL tirá-la da lista (WID-08).
9. The widget SHALL mostrar os rótulos de estado `Pede permissão`, `Esperando você`, `Rodando` e `Terminou` (WID-09).

**Independent Test**: Três sessões em paralelo (uma com pedido, uma após `Stop`, uma após `UserPromptSubmit`) aparecem nos estados certos e na ordem de WID-06; com `FakeNotifier` e um cliente SSE de teste, cada mudança chega ao stream em até 500 ms.

---

### P1: Decidir um pedido pelo widget ⭐ MVP

**User Story**: Como usuário, quero aprovar, negar ou sempre permitir um pedido pelo widget, com as mesmas garantias da notificação, para não precisar caçar a notificação ou voltar ao terminal.

**Why P1**: Sem isso o widget só observa; é o segundo objetivo do PRD.

**Acceptance Criteria**:

1. The widget SHALL mostrar cada pedido pendente com o mesmo título, corpo e regra de "Sempre permitir" que `render.rs` monta para a notificação, incluindo escapes (SEC-06–08, VIS-01–04), corte 120 + … + 79 (AD-006), linha `Novo conteúdo:` (AD-009) e `⚠ fora do sandbox` (AD-010) (WID-10).
2. The widget SHALL mostrar os botões `Aprovar` e `Negar` em todo pedido pendente, e `Sempre permitir` só quando o pedido tem `can_always = true` (WID-11).
3. The daemon SHALL calcular `can_always` como verdadeiro só quando o pedido tem sugestão `addRules`/`allow` (RF-19) e não é Bash com `dangerouslyDisableSandbox` ligado (AD-010) (WID-12).
4. WHEN o usuário clica `Aprovar`, `Negar` ou `Sempre permitir` num pedido do widget THEN o widget SHALL enviar `POST /v1/requests/{id}/decision` com `approve`, `deny` ou `always`, e o hook SHALL imprimir no stdout exatamente a mesma saída que a notificação produziria para a mesma ação (WID-13).
5. WHEN o daemon resolve um pedido por `POST /v1/requests/{id}/decision` THEN o `events.jsonl` SHALL registrar `source = "widget"` e `latency_ms` contado da chegada do pedido (WID-14).
6. WHEN um pedido é resolvido por qualquer caminho (widget, notificação, timeout, terminal, desconexão do hook, shutdown) THEN o stream SHALL enviar `request` com `status` diferente de `pending` e o widget SHALL tirá-lo da lista em até 500 ms (WID-15).
7. IF `POST /v1/requests/{id}/decision` chega para um pedido inexistente ou já resolvido THEN o daemon SHALL responder `409` e a saída do hook SHALL continuar a da primeira decisão (WID-16).
8. WHEN o widget recebe `409` de uma decisão THEN o widget SHALL mostrar `Já resolvido` no lugar dos botões por 2 s (WID-17).
9. The widget SHALL enviar uma decisão só em resposta a um clique ou tecla do usuário sobre um pedido visível; fechar, travar ou derrubar o widget SHALL nunca gerar `allow` (WID-18).

**Independent Test**: Com `FakeNotifier`, um cliente de teste chama RD-02 com cada ação e o stdout do hook é comparado com o da notificação; uma segunda chamada recebe `409`.

---

### P1: Notificação só quando não há widget ⭐ MVP

**User Story**: Como usuário com o widget aberto, quero que o pedido apareça num lugar só, e que as notificações voltem se o widget cair, para não ver duplicata nem perder pedido.

**Why P1**: D-1 (c); sem isso o widget duplica cada pedido ou vira ponto único de falha.

**Acceptance Criteria**:

1. WHILE pelo menos um cliente está conectado a `GET /v1/stream` the daemon SHALL não chamar `Notifier::show` para pedidos de permissão novos (WID-19).
2. WHEN o último cliente do stream desconecta THEN o daemon SHALL chamar `Notifier::show` para cada pedido ainda pendente sem notificação, na hora em que detecta a desconexão (WID-20).
3. WHILE nenhum cliente está conectado ao stream the daemon SHALL mostrar notificações de permissão exatamente como no MVP (WID-21).
4. The daemon SHALL manter o timeout de cada pedido contado da chegada (RF-21), sem reiniciar quando a notificação é mostrada por WID-20 (WID-22).

**Independent Test**: Teste de integração com `FakeNotifier`: com cliente SSE conectado, um pedido não gera `show`; ao fechar o cliente, o pedido pendente gera `show`.

---

### P1: Mudanças no contrato do daemon ⭐ MVP

**User Story**: Como widget (e como `sentinel status`), quero uma API que traga estado, pedidos e decisões, sem quebrar o cliente que já existe.

**Why P1**: Base de todas as outras histórias.

**Acceptance Criteria**:

1. WHEN um cliente chama `GET /v1/sessions` THEN o daemon SHALL incluir em cada pedido `id`, `created_at` (RFC 3339 UTC) e `can_always`, e em cada sessão `state`, `state_since` (RFC 3339 UTC) e `snippet`, mantendo `id`, `name`, `cwd`, `last_event`, `pending[].tool` e `pending[].subject` (WID-23).
2. WHEN `sentinel status` lê o novo formato de `/v1/sessions` THEN ele SHALL imprimir o mesmo texto que imprime hoje para os mesmos dados (WID-24).
3. WHEN um cliente abre `GET /v1/stream` THEN o daemon SHALL enviar primeiro um evento `snapshot` com o corpo de `GET /v1/sessions` e depois um evento `session` ou `request` a cada mudança (WID-25).
4. IF uma chamada a `GET /v1/stream` ou `POST /v1/requests/{id}/decision` chega sem token válido THEN o daemon SHALL responder `401` (WID-26).
5. IF o corpo de `POST /v1/requests/{id}/decision` não tem `action` igual a `approve`, `deny` ou `always` THEN o daemon SHALL responder `400` e o pedido SHALL continuar pendente (WID-27).
6. IF `POST /v1/requests/{id}/decision` pede `always` num pedido com `can_always = false` THEN o daemon SHALL responder `409` e o pedido SHALL continuar pendente (WID-28).
7. WHEN `POST /v1/event` recebe `UserPromptSubmit` THEN o daemon SHALL responder `202`, marcar a sessão como `rodando` e não mostrar notificação (WID-29).
8. WHEN `sentinel install` roda THEN ele SHALL registrar o hook `UserPromptSubmit` em `~/.claude/settings.json`, de forma idempotente, e `sentinel uninstall` SHALL removê-lo (WID-30).
9. IF o hook recebe `UserPromptSubmit` malformado THEN ele SHALL sair com código 0 sem saída, como em RF-20 (WID-31).
10. The daemon SHALL aceitar conexões só em `127.0.0.1` (WID-32).

**Independent Test**: Testes de contrato em `tests/server_api.rs` e `tests/status_cli.rs`; teste de integração do stream com cliente SSE de teste.

---

### P1: Garantias do MVP intactas ⭐ MVP

**User Story**: Como usuário, quero que tudo funcione como hoje com o widget fechado, travado ou ausente.

**Why P1**: RNF-01 do MVP continua mandando.

**Acceptance Criteria**:

1. The projeto SHALL passar todos os testes atuais do MVP sem alterá-los (WID-33).
2. The `sentinel hook` SHALL continuar ≤ 100 ms em eventos não bloqueantes e SHALL não linkar bibliotecas de UI (WID-34).
3. The widget SHALL ler o token em `$XDG_CONFIG_HOME/sentinel/` e mandar `Authorization: Bearer` em toda chamada, inclusive no stream (WID-35).
4. IF o socket em LISTEN em `127.0.0.1:<porta>` não pertence ao uid do usuário THEN o widget SHALL não mandar o token e SHALL mostrar `Daemon parado` (WID-36).
5. The `sentinel-widget` SHALL compilar no container de `dev/cargo` (AD-005) e rodar no host GNOME 46 sem instalar nada além do que o desktop já tem (WID-37).
6. The widget SHALL não gravar trechos de mensagens nem pedidos em disco; só posição e modo da janela (WID-38).

**Independent Test**: `dev/cargo test` sem mudança nos testes do MVP; `ldd target/release/sentinel` sem `libgtk`.

---

### P2: Detalhe da sessão

**User Story**: Como usuário, quero ler o fim da última resposta de uma sessão e abri-la pelo widget, sem ir ao terminal.

**Why P2**: Objetivo do PRD, mas o widget já é útil sem ele.

**Acceptance Criteria**:

1. WHEN o usuário clica numa sessão THEN o widget SHALL expandir o `snippet` dela: para `Stop`, os 200 primeiros caracteres de `last_assistant_message`, com o JSONL como fallback, senão `Turno encerrado.` (RF-11); para `Notification`, a mensagem do evento (WID-39).
2. WHEN o usuário clica `Abrir sessão` THEN o widget SHALL pedir ao daemon o mesmo comportamento de AD-003 (foco no X11, diretório no clipboard no Wayland) (WID-40).
3. WHEN o usuário clica `Dispensar` numa sessão em `Terminou` ou `Esperando você` THEN o daemon SHALL tirar a sessão desse estado e fechar a notificação de status dela, se houver (WID-41).

**Independent Test**: Função pura do widget gera o detalhe a partir de um `SessionInfo`; teste de integração do daemon para Dispensar com `FakeNotifier` verifica `close`.

---

### P2: Janela

**User Story**: Como usuário, quero uma janela pequena que fique à vista e que eu possa recolher, para ter o estado sem perder espaço.

**Why P2**: Necessária para a UI real, mas depende do spike D-4.

**Acceptance Criteria**:

1. The widget SHALL abrir sem decoração, com cerca de 310 px de largura, e arrastável (WID-42).
2. WHERE o ambiente permite manter a janela no topo (resultado do spike D-4) the widget SHALL ficar sempre no topo (WID-43).
3. WHEN o usuário clica no controle de recolher THEN o widget SHALL virar uma pílula com `N pendentes · M rodando`, e um clique na pílula SHALL expandi-lo (WID-44).
4. WHEN o widget é aberto THEN ele SHALL restaurar a posição e o modo (aberto ou recolhido) da última execução (WID-45).
5. WHILE o widget está focado, WHEN o usuário aperta Enter, Esc, seta para cima ou seta para baixo THEN o widget SHALL aprovar, negar, selecionar o pedido anterior ou o seguinte, respectivamente (WID-46).
6. WHILE o daemon não responde, recusa o token ou a porta é de outro uid the widget SHALL mostrar `Daemon parado` e tentar reconectar a cada 2 s (WID-47).
7. WHEN `sentinel install` roda THEN ele SHALL criar `~/.config/autostart/sentinel-widget.desktop`, e `sentinel uninstall` SHALL removê-lo (WID-48).
8. The widget SHALL usar os rótulos `Aprovar`, `Negar`, `Sempre permitir`, `Abrir sessão` e `Dispensar` (WID-49).

**Independent Test**: Funções puras do widget (pílula, ordem, rótulos) testadas sem display; walk manual no GNOME 46 Wayland.

---

## Edge Cases

- IF o widget e a notificação decidem o mesmo pedido ao mesmo tempo THEN o daemon SHALL aplicar só a primeira via `State::resolve` e responder `409` à segunda (WID-50).
- IF a lista não tem sessão ativa THEN o widget SHALL mostrar `Nenhuma sessão ativa` (WID-51).
- WHEN o widget reconecta depois de uma queda THEN ele SHALL substituir a lista inteira pelo novo `snapshot` (WID-52).
- IF o usuário responde o pedido no terminal (o hook desconecta) THEN o pedido SHALL sair do widget pelo caminho de WID-15 (WID-53).
- IF o stream fica 45 s sem dados nem `: ping` THEN o widget SHALL tratar como queda e reconectar (WID-54).

---

## Implicit-requirement sweep

| Dimension | Coverage |
| --------- | -------- |
| Input validation & bounds | WID-27, WID-28, WID-31; textos com os limites de AD-006 (WID-10) |
| Failure / partial-failure states | WID-20, WID-47, WID-52, WID-54 |
| Idempotency / retry / duplicate handling | WID-16, WID-50; install idempotente (WID-30) |
| Auth boundaries & rate limits | WID-26, WID-32, WID-35, WID-36; rate limit N/A because só o próprio uid acessa o loopback com token |
| Concurrency / ordering | WID-06, WID-19, WID-20, WID-50 |
| Data lifecycle / expiry | WID-08, WID-38 |
| Observability | WID-14 |
| External-dependency failure | WID-20 (widget cai), WID-47 (daemon cai); servidor de notificações já coberto por VIS-16–20 |
| State-transition integrity | WID-02–WID-05, WID-41 |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| WID-01 | P1: Ver todas as sessões (RW-01) | - | Pending |
| WID-02 | P1: Ver todas as sessões (RW-02) | - | Pending |
| WID-03 | P1: Ver todas as sessões (RW-02) | - | Pending |
| WID-04 | P1: Ver todas as sessões (RW-02, D-5) | - | Pending |
| WID-05 | P1: Ver todas as sessões (RW-02) | - | Pending |
| WID-06 | P1: Ver todas as sessões (RW-03) | - | Pending |
| WID-07 | P1: Ver todas as sessões (RW-04, RNW-03) | - | Pending |
| WID-08 | P1: Ver todas as sessões (RW-05) | - | Pending |
| WID-09 | P1: Ver todas as sessões (RNW-10) | - | Pending |
| WID-10 | P1: Decidir um pedido (RW-06, AD-006/009/010) | - | Pending |
| WID-11 | P1: Decidir um pedido (RW-07) | - | Pending |
| WID-12 | P1: Decidir um pedido (RW-07, AD-010) | - | Pending |
| WID-13 | P1: Decidir um pedido (RW-08) | - | Pending |
| WID-14 | P1: Decidir um pedido (RD-02) | - | Pending |
| WID-15 | P1: Decidir um pedido (RW-09) | - | Pending |
| WID-16 | P1: Decidir um pedido (RD-02) | - | Pending |
| WID-17 | P1: Decidir um pedido (RW-10) | - | Pending |
| WID-18 | P1: Decidir um pedido (RNW-01) | - | Pending |
| WID-19 | P1: Notificação só sem widget (RD-04) | - | Pending |
| WID-20 | P1: Notificação só sem widget (RD-04) | - | Pending |
| WID-21 | P1: Notificação só sem widget (RNW-02) | - | Pending |
| WID-22 | P1: Notificação só sem widget (RF-21) | - | Pending |
| WID-23 | P1: Contrato do daemon (RD-01) | - | Pending |
| WID-24 | P1: Contrato do daemon (RD-01) | - | Pending |
| WID-25 | P1: Contrato do daemon (RD-03) | - | Pending |
| WID-26 | P1: Contrato do daemon (RNW-05) | - | Pending |
| WID-27 | P1: Contrato do daemon (RD-02) | - | Pending |
| WID-28 | P1: Contrato do daemon (RD-02) | - | Pending |
| WID-29 | P1: Contrato do daemon (RD-05) | - | Pending |
| WID-30 | P1: Contrato do daemon (RD-05) | - | Pending |
| WID-31 | P1: Contrato do daemon (RF-20) | - | Pending |
| WID-32 | P1: Contrato do daemon (RNW-05) | - | Pending |
| WID-33 | P1: Garantias do MVP (RNW-02) | - | Pending |
| WID-34 | P1: Garantias do MVP (RNW-04) | - | Pending |
| WID-35 | P1: Garantias do MVP (RNW-05) | - | Pending |
| WID-36 | P1: Garantias do MVP (AD-008) | - | Pending |
| WID-37 | P1: Garantias do MVP (RNW-08) | - | Pending |
| WID-38 | P1: Garantias do MVP (RNW-11) | - | Pending |
| WID-39 | P2: Detalhe da sessão (RW-12) | - | Pending |
| WID-40 | P2: Detalhe da sessão (RW-13) | - | Pending |
| WID-41 | P2: Detalhe da sessão (RW-14) | - | Pending |
| WID-42 | P2: Janela (RW-15) | - | Pending |
| WID-43 | P2: Janela (RW-15, D-4) | - | Pending |
| WID-44 | P2: Janela (RW-16) | - | Pending |
| WID-45 | P2: Janela (RW-17) | - | Pending |
| WID-46 | P2: Janela (RW-18) | - | Pending |
| WID-47 | P2: Janela (RW-19) | - | Pending |
| WID-48 | P2: Janela (D-8) | - | Pending |
| WID-49 | P2: Janela (RNW-10) | - | Pending |
| WID-50 | Edge cases | - | Pending |
| WID-51 | Edge cases | - | Pending |
| WID-52 | Edge cases | - | Pending |
| WID-53 | Edge cases | - | Pending |
| WID-54 | Edge cases | - | Pending |

**Coverage:** 54 total, 0 mapped to tasks (Tasks ainda não feito).

---

## Differences from the source

A fonte é o PRD `PRD Sentinel Widget flutuante (passo 3)` (2026-11-18). Desvios:

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| RW-06: assunto truncado em 200 caracteres | Mesmas regras de `render.rs` (AD-006, AD-009, AD-010) | y - dono, 2026-11-28: "Mesmas regras (Recommended)" |
| RW-11: contador regressivo até o timeout | Fora da v1 | y - dono, 2026-11-28 |
| "As confirmadas viram AD-006 em diante" | AD-011 em diante | n - AD-006–AD-010 já existem |
| AD-002/AD-004 citam widget Tauri e um crate só | GTK4 + workspace com `sentinel-widget` | y - dono, 2026-11-28 (D-2/D-3) |

## Sources

- `PRD Sentinel Widget flutuante (passo 3).md` (2026-11-18, @will-code) - requisitos RW/RD/RNW e decisões D-1 a D-8
- `Sentinel — Tutorial de Arquitetura.md` (2026-11-23) - arquitetura as-built
- `.specs/STATE.md` AD-001 a AD-010 - decisões herdadas
- `src/protocol.rs`, `src/daemon/state.rs` @ `605af4f` - contrato atual de `/v1/sessions`, `Resolution`, `display_name`
- Sem captura de tela: o mockup anterior citado no PRD não veio com o pedido; a UI segue outcomes, não layout

---

## Success Criteria

- [ ] Walk: pedido real `rm -rf build/` aparece no widget e não como notificação; `Negar` no widget chega ao Claude Code.
- [ ] Walk: fechar o widget com um pedido aberto faz a notificação aparecer em até 1 s.
- [ ] Walk: responder o pedido no terminal faz ele sumir do widget.
- [ ] Walk: widget visível sobre um navegador em tela cheia (conforme o resultado do spike D-4).
- [ ] Walk: três sessões em paralelo nos estados certos e na ordem de WID-06.
- [ ] Métricas de duas semanas dos Goals atingidas.
