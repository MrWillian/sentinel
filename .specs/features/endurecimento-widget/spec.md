# Endurecimento do widget Specification

**Approved**: 2026-11-29 - user: "spec aprovada, pode seguir para design e task"

## Problem Statement

O widget (`sentinel-widget`, PR #10) virou o caminho principal de decisão: com ele conectado, a notificação só aparece como reserva (D-1). Ele nunca passou pela auditoria que o fluxo da notificação teve (`endurecimento-aprovacao`, `aprovacao-sem-ocultos`). A auditoria de 2026-11-29 (`main` @ `ea0a97a`, checklist AUD-01 a AUD-09 do PRD) achou um furo real: os cliques do widget mandam o token sem checar o dono da porta (AD-008). Achou também um pedido que pode ficar invisível com a UI travada, o nome da sessão sem escapes e o trecho da última resposta (WID-39) nunca preenchido. Os demais itens estão corretos no código, mas sem teste que prove isso.

## Goals

- [ ] O widget só manda o token a um processo que escuta na porta com o uid do usuário, em toda chamada.
- [ ] Nenhum pedido fica invisível por mais de 3 s com o widget conectado e a UI dele travada.
- [ ] Todo texto que o widget mostra e que vem da sessão (nome e trecho) passa pelos escapes de AD-006.
- [ ] Cada item da checklist AUD-01 a AUD-09 tem decisão registrada (AD-013 a AD-018) e, quando há comportamento a garantir, um teste que falharia sem ele.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Modo completo da skill `security-audit` (6 fases, agentes, relatório) | Dono: "Não, checklist basta (Recommended)" |
| Fuzz/testes de propriedade do parser SSE e da rota de decisão | Dono: "Não; testes direcionados bastam (Recommended)" |
| Gravar `widget.json` com `0600` | Dono: "Não é risco, só AD (Recommended)" (AD-016) |
| Limite de clientes no stream ou de conexões não autenticadas (AUD-08, parte DoS) | Só o próprio uid tem o token; sem token o daemon responde `401` antes de contar o cliente. Mesmo uid já tem acesso total, fora do modelo de ameaça (como em `endurecimento-aprovacao`) |
| Trocar o transporte para socket Unix ou fechar a janela entre checagem e conexão de AD-008 | Mesma janela aceita em AD-008 |
| Re-auditar o fluxo da notificação | Já auditado em `endurecimento-aprovacao` e `aprovacao-sem-ocultos` |
| Defesa contra processos do próprio usuário (ler o token, editar `widget.json`, abrir o stream) | Mesmo uid; fora do modelo de ameaça |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| AUD-01: dono da porta nos cliques | `api.rs` roda `portcheck::check` antes de cada POST; porta de outro uid ou ausente → nada é enviado e o widget mostra `Daemon parado` | Dono: "Checar dono em todo POST (Recommended)" (AD-013) | y |
| AUD-08: widget com a UI travada | Ack de exibição: o widget confirma ao daemon, pela thread da UI, quando desenhou o pedido; sem confirmação em 3 s o daemon mostra a notificação mesmo com widget conectado | Dono: "Ack de exibição (Recommended)" (AD-014) | y |
| AUD-03: nome da sessão | `display_name` sai escapado (AD-006) no snapshot, no stream e no `sentinel status` | Dono: "Escapar o nome no daemon (Recommended)" (AD-015) | y |
| WID-39 não implementado | Implementar o trecho (RF-11) nesta spec, já escapado | Dono: "Incluir nesta spec, escapado (Recommended)" (AD-015) | y |
| AUD-06: `widget.json` | Sem mudança de código; AD-016 e um teste de arquivo corrompido/valores extremos | Dono: "Não é risco, só AD (Recommended)" | y |
| AUD-02, 04, 05, 07 | Sem mudança de código; AD-017 e um teste adversarial por item | Dono: "AD + teste adversarial (Recommended)" | y |
| Fuzz | Fora deste ciclo | Dono: "Não; testes direcionados bastam (Recommended)" | y |
| Modo da auditoria | Revisão focada da checklist (guidance mode da skill) | Dono: "Não, checklist basta (Recommended)" | y |
| Rota do ack | `POST /v1/requests/{id}/seen`, sem corpo; `200`, `409` (inexistente ou resolvido), `401` sem token | Mesmo padrão de `/decision` | n |
| Prazo do ack | 3 s contados da chegada do pedido | Cobre um widget lento sem deixar o pedido sumir por muito tempo; bem menor que o timeout de 120 s | n |
| Ack depois do prazo | Notificação já mostrada continua; o primeiro clique (widget ou notificação) decide | Igual ao caso "widget conecta com notificação na tela" da spec do widget | n |
| Quem manda o ack | A thread da UI, depois de pôr o pedido na tela; nunca a thread do stream | É o que prova que a tela está viva | n |
| Escape duplo no título da notificação | `render::escape` é idempotente para o texto já escapado (as sequências são ASCII); o título fica igual ao de hoje | Evita mudar AD-006/VIS-06 | n |
| `sentinel status` com nome escapado | Passa a mostrar o nome escapado | Fecha também o item "sequências ANSI no status", adiado nas auditorias anteriores, para o nome | n |
| AUD-09 | `ldd` dos dois binários de release comparado com a lista registrada em `verification.md` da fase 6 | PRD: confirmar que continua assim após as correções | n |

**Open questions:** none - todas as decisões de produto respondidas pelo dono; os defaults técnicos acima ficam para correção.

---

## User Stories

### P1: O token só vai para o daemon do usuário ⭐ MVP

**User Story**: Como usuário numa máquina com outros usuários, quero que o widget nunca entregue o token a um processo de outro uid, para que ninguém aprove meus pedidos pelo daemon.

**Why P1**: AUD-01, furo real. Com o daemon fora, outro uid que ocupe a porta recebe o token no próximo clique e depois pode chamar `POST /v1/requests/{id}/decision` no daemon real.

**Acceptance Criteria**:

1. WHEN o widget vai enviar Aprovar, Negar, Sempre permitir, Abrir sessão ou Dispensar THEN o widget SHALL checar em `/proc/net/tcp` que o socket em LISTEN em `127.0.0.1:<porta>` pertence ao uid do usuário antes de abrir a conexão (WSEC-01).
2. IF a porta pertence a outro uid ou não tem LISTEN THEN o widget SHALL não abrir a conexão nem ler o token, e a ação SHALL terminar como falha (WSEC-02).
3. WHEN a checagem de WSEC-02 falha THEN o widget SHALL mostrar `Daemon parado` (WSEC-03).
4. The widget SHALL checar o dono da porta antes de cada abertura de `GET /v1/stream`, inclusive nas reconexões (WSEC-04).

**Independent Test**: Teste unitário de `api.rs` com `check` injetado retornando `Ownership::Other`: o servidor TCP de teste não recebe nenhuma conexão.

---

### P1: Nenhum pedido fica invisível ⭐ MVP

**User Story**: Como usuário com o widget aberto, quero que um pedido apareça como notificação se o widget não o mostrar, para que uma UI travada não esconda o pedido até o timeout.

**Why P1**: AUD-08. Hoje a thread do stream mantém a conexão viva com a UI travada, e o daemon não mostra notificação.

**Acceptance Criteria**:

1. WHEN o widget põe um pedido pendente na tela THEN a thread da UI SHALL enviar `POST /v1/requests/{id}/seen` uma única vez para esse pedido (WSEC-05).
2. WHILE pelo menos um cliente está no stream, IF nenhum `seen` chega para o pedido em 3 s contados da chegada THEN o daemon SHALL chamar `Notifier::show` para ele (WSEC-06).
3. WHILE pelo menos um cliente está no stream, WHEN um `seen` chega em até 3 s THEN o daemon SHALL não chamar `Notifier::show` para o pedido (WSEC-07).
4. IF `POST /v1/requests/{id}/seen` chega para um pedido inexistente ou resolvido THEN o daemon SHALL responder `409` (WSEC-08).
5. The daemon SHALL nunca resolver um pedido por causa de um `seen`; o pedido continua pendente (WSEC-09).
6. The daemon SHALL manter o timeout do pedido contado da chegada quando a notificação aparece por WSEC-06 (WSEC-10).

**Independent Test**: Teste de integração com `FakeNotifier` e cliente SSE de teste que não manda `seen`: o `show` acontece entre 3 s e 4 s depois do pedido. Com `seen` em 1 s, nenhum `show`.

---

### P1: O texto da sessão aparece sem ocultos ⭐ MVP

**User Story**: Como usuário, quero que o nome da sessão e o trecho da última resposta apareçam no widget com os mesmos escapes do pedido, para não ser enganado sobre de onde vem um pedido.

**Why P1**: AUD-03. O nome da pasta vai cru para o widget. O trecho (WID-39) nunca foi implementado e, quando for, não pode nascer sem escapes.

**Acceptance Criteria**:

1. WHEN o daemon monta `name` de uma sessão em `GET /v1/sessions` ou no stream THEN o daemon SHALL aplicar os escapes de AD-006 (SEC-06–08, VIS-01–04) ao nome (WSEC-11).
2. WHEN o nome da sessão só tem ASCII imprimível THEN o título da notificação de permissão e de status SHALL ser idêntico ao de antes desta spec (WSEC-12).
3. WHEN o daemon recebe `Stop` THEN o `snippet` da sessão SHALL ser o fim de `last_assistant_message` com até 200 caracteres; sem ela, o fim do texto do JSONL; sem os dois, `Turno encerrado.` (RF-11) (WSEC-13).
4. WHEN o daemon recebe `Notification` de um dos 4 tipos de espera THEN o `snippet` SHALL ser a `message` do evento (WSEC-14).
5. The daemon SHALL aplicar os escapes de AD-006 ao `snippet` antes de guardá-lo (WSEC-15).
6. WHEN o daemon recebe `UserPromptSubmit` THEN o `snippet` da sessão SHALL voltar a vazio (WSEC-16).

**Independent Test**: Sessão com `cwd` `/tmp/proj\u{202e}txt` e `Stop` com `last_assistant_message` contendo U+2028: `/v1/sessions` mostra `proj\u{202e}txt` e o snippet com `\u{2028}`.

---

### P2: As garantias confirmadas têm teste

**User Story**: Como dono do projeto, quero que cada garantia que a auditoria confirmou por leitura seja provada por teste, para que uma mudança futura não a quebre em silêncio.

**Why P2**: AUD-02, 04, 05, 07 estão corretos hoje (AD-017); o PRD pede validar com teste, não só leitura.

**Acceptance Criteria**:

1. IF `GET /v1/stream` chega sem token válido com um pedido pendente THEN o daemon SHALL responder `401` sem nenhum dado do pedido no corpo, e a contagem de clientes SHALL continuar a mesma (WSEC-17).
2. IF `POST /v1/requests/{id}/decision` pede `always` num Bash com `dangerouslyDisableSandbox` ligado THEN o daemon SHALL responder `409` e o pedido SHALL continuar pendente (WSEC-18).
3. WHEN dois clientes mandam decisões diferentes para o mesmo pedido ao mesmo tempo THEN exatamente uma SHALL receber `200`, a outra `409`, e o stdout do hook SHALL corresponder à que recebeu `200` (WSEC-19).
4. WHEN o processo do widget é morto (SIGKILL) com um pedido pendente THEN o hook SHALL não receber `allow` e o daemon SHALL mostrar a notificação do pedido (WSEC-20).

**Independent Test**: Testes de integração em `tests/widget_audit.rs` com `FakeNotifier` e servidor em `127.0.0.1:0`; WSEC-20 mata um processo filho que segura o stream.

---

### P3: Estado local e binários

**User Story**: Como dono do projeto, quero registrar que o arquivo do widget e as bibliotecas dos binários continuam sem risco.

**Why P3**: AUD-06 e AUD-09, baixo risco.

**Acceptance Criteria**:

1. IF `widget.json` está corrompido, tem tipos errados, chaves a mais ou números fora de `i32` THEN o widget SHALL abrir com a posição e o modo padrão, sem pânico (WSEC-21).
2. The binário `sentinel` de release SHALL não linkar `libgtk-4`, e o `sentinel-widget` de release SHALL linkar só bibliotecas da lista registrada em `verification.md` (WSEC-22).

**Independent Test**: Teste unitário de `persist::load` com cada arquivo inválido; `ldd` dos dois binários de release.

---

## Edge Cases

- IF o daemon reinicia e o `id` de um pedido visto antes não existe mais THEN o `seen` SHALL receber `409` e o widget SHALL não tratar isso como erro visível (WSEC-23).
- IF o widget recebe o mesmo pedido de novo por um novo `snapshot` (reconexão) THEN o widget SHALL mandar `seen` de novo para esse pedido (WSEC-24).
- WHEN não há cliente no stream THEN o daemon SHALL mostrar a notificação na hora, sem esperar os 3 s (WSEC-25).

---

## Implicit-requirement sweep

| Dimension | Coverage |
| --------- | -------- |
| Input validation & bounds | WSEC-11, WSEC-15 (escapes), WSEC-13 (200 caracteres), WSEC-21 |
| Failure / partial-failure states | WSEC-02, WSEC-06, WSEC-20, WSEC-23 |
| Idempotency / retry / duplicate handling | WSEC-05 (um `seen` por pedido), WSEC-08, WSEC-19, WSEC-24 |
| Auth boundaries & rate limits | WSEC-01–04, WSEC-17; rate limit N/A because só o próprio uid tem o token (Out of Scope) |
| Concurrency / ordering | WSEC-06/07 (corrida ack × prazo), WSEC-19 |
| Data lifecycle / expiry | WSEC-16 (snippet limpo); snippet só em memória (RNW-11 do widget) |
| Observability | N/A because o log de decisão não muda; `seen` não é decisão |
| External-dependency failure | WSEC-06 (UI travada), WSEC-20 (widget morto) |
| State-transition integrity | WSEC-09 (`seen` não resolve) |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| WSEC-01 | P1: Token (AUD-01) | Phase 2 | Done |
| WSEC-02 | P1: Token (AUD-01) | Phase 2 | Done |
| WSEC-03 | P1: Token (AUD-01) | - | Pending |
| WSEC-04 | P1: Token (AUD-01) | Phase 3 | Done |
| WSEC-05 | P1: Pedido visível (AUD-08) | Phase 2 | In Progress |
| WSEC-06 | P1: Pedido visível (AUD-08) | Phase 1 | Done |
| WSEC-07 | P1: Pedido visível (AUD-08) | Phase 1 | Done |
| WSEC-08 | P1: Pedido visível (AUD-08) | Phase 1 | Done |
| WSEC-09 | P1: Pedido visível (AUD-08) | Phase 1 | Done |
| WSEC-10 | P1: Pedido visível (AUD-08) | Phase 1 | Done |
| WSEC-11 | P1: Texto da sessão (AUD-03) | Phase 1 | Done |
| WSEC-12 | P1: Texto da sessão (AUD-03) | Phase 1 | Done |
| WSEC-13 | P1: Texto da sessão (WID-39) | Phase 1 | Done |
| WSEC-14 | P1: Texto da sessão (WID-39) | Phase 1 | Done |
| WSEC-15 | P1: Texto da sessão (AUD-03) | Phase 1 | Done |
| WSEC-16 | P1: Texto da sessão (WID-39) | Phase 1 | Done |
| WSEC-17 | P2: Garantias (AUD-02) | Phase 3 | Done |
| WSEC-18 | P2: Garantias (AUD-04) | Phase 3 | Done |
| WSEC-19 | P2: Garantias (AUD-05) | Phase 3 | Done |
| WSEC-20 | P2: Garantias (AUD-07) | Phase 3 | Done |
| WSEC-21 | P3: Estado local (AUD-06) | Phase 3 | Done |
| WSEC-22 | P3: Binários (AUD-09) | Phase 4 | Done |
| WSEC-23 | Edge cases | Phase 2 | Done |
| WSEC-24 | Edge cases | Phase 2 | Done |
| WSEC-25 | Edge cases | Phase 1 | Done |

**Coverage:** 25 total, 23 done, 1 in progress, 1 pending.

---

## Differences from the source

A fonte é o PRD `docs/PRD Auditoria de seguranca do widget.md` (2026-11-29) e a spec aprovada `widget-flutuante`. Desvios:

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| `widget-flutuante` D-1/WID-19: com widget conectado, pedido novo não gera notificação | Gera, se o widget não confirmar que mostrou o pedido em 3 s | y - AD-014 |
| `widget-flutuante` WID-01: nome da sessão igual ao `display_name` cru | Nome escapado (AD-006) | y - AD-015 |
| `widget-flutuante` WID-36: checagem de dono só citada para o stream | Checagem em toda chamada | y - AD-013 |
| PRD: "correções de risco Alto viram tasks" | Correções também para o achado de disponibilidade (AD-014) e o trecho não implementado (WID-39) | y - dono, 2026-11-29 |

## Sources

- `docs/PRD Auditoria de seguranca do widget.md` (2026-11-29, PM) - checklist AUD-01 a AUD-09 e cenários
- Auditoria de 2026-11-29 em `main` @ `ea0a97a` (skill `security-audit`, revisão focada): `widget/src/api.rs:31-52`, `widget/src/sse.rs:115-175`, `widget/src/ui.rs:352-410`, `widget/src/persist.rs`, `src/daemon/stream.rs`, `src/daemon/decision.rs`, `src/daemon/server.rs`, `src/daemon/state.rs:350-394, 516`
- `.specs/features/widget-flutuante/spec.md` - WID-01, WID-19, WID-36, WID-39
- `.specs/STATE.md` AD-006, AD-008, AD-011

---

## Success Criteria

- [x] AD-013 a AD-018 registradas em `.specs/STATE.md`, cobrindo AUD-01 a AUD-09.
- [ ] Walk: com o daemon parado e um `nc -l 127.0.0.1 7777` de outro usuário, clicar Negar no widget não abre conexão (o `nc` não recebe nada).
- [ ] Walk: `kill -STOP` no widget com um pedido chegando: a notificação aparece em até 4 s.
- [x] Todos os testes atuais passam sem alteração, exceto os que mudam pelo nome escapado, listados em `tasks.md`.
