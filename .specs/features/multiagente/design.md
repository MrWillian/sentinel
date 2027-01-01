# Sessões de outros agentes Design

**Spec**: `.specs/features/multiagente/spec.md`
**Status**: Approved - Aprovado (dono, 2026-12-20)

O design usa o discovery técnico do Tech Lead (20/12) para os acoplamentos ao Claude. Cada `arquivo:linha` abaixo foi conferido em `f5a276e`. O que o design deixava para o spike (T1) está decidido com o resultado dele (`spike.md`, AD-065).

---

## Architecture Overview

O Claude fica como está. Cada agente novo ganha um **adaptador**: um tradutor puro que transforma o payload do agente nos corpos que o daemon já entende (`PermissionBody`, `EventBody`), mais um campo `agent`. O daemon continua falando o vocabulário de eventos do Claude (`Stop`, `UserPromptSubmit`, `Notification`, `PermissionRequest`), então a máquina de estados (`src/daemon/state.rs:31-40`), a fila de pedidos, o SSE e o widget não mudam de forma. A diferença entre agentes vira dado: o enum `Agent` diz o rótulo, o `comm` do processo, o comando de retomada, se aceita resposta de fora e o motivo quando não aceita.

```mermaid
flowchart LR
    CL[Claude Code<br/>settings.json] -->|sentinel hook| H[hook.rs]
    CU[Cursor CLI<br/>hooks.json] -->|sentinel hook --agent cursor| H
    OC[opencode v2<br/>plugin sentinel.js] -->|POST /v1/agents/opencode/event| D
    H -->|POST /v1/permission, /v1/event| D[daemon]
    D --> S[Sessions + PendingRequest<br/>state.rs]
    S -->|SSE /v1/stream, GET /v1/sessions| W[widget]
    S --> N[notificações D-Bus]
    W -->|POST /v1/requests/id/decision| D
    D -->|resposta once/always/reject| OC
```

A aprovação do opencode (caminho A, confirmado no T1):

```mermaid
sequenceDiagram
    participant O as opencode (servidor v2)
    participant P as plugin sentinel.js
    participant D as daemon
    participant W as widget
    O->>P: permission.asked
    P->>D: POST /v1/agents/opencode/event (token)
    D->>W: pedido (SSE) e notificação
    W->>D: decision (allow / always / deny)
    D-->>P: resposta da requisição longa
    P->>O: ctx.permission.reply({ sessionID, requestID, decision })
```

O Cursor não tem seta de volta: o hook só envia e sai (`exit 0`, sem saída), então o Cursor nunca recebe `allow`, `deny` ou `ask` do Sentinel.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `HookInput` (parse do stdin do Claude) | `src/protocol.rs:6-28` | Fica como está para o Claude. Os adaptadores novos têm o próprio parse tolerante |
| `PermissionBody`, `EventBody` | `src/protocol.rs:31-69` | Ganham `agent`, `agent_pid`, `agent_starttime` com `#[serde(default)]`; `claude_pid` e `claude_starttime` ficam |
| `SessionInfo`, `PendingInfo` | `src/protocol.rs:~85-120` | Ganham `agent`, `observe_only`, `observe_reason` e `can_decide`, todos com `#[serde(default)]` (padrão do teste `sessions_json_accepts_the_old_body_and_the_new_one`) |
| `Phase::after_event` | `src/daemon/state.rs:31-40` | Sem mudança: os adaptadores emitem os nomes de evento de hoje |
| `Session`, `touch_session` | `src/daemon/state.rs:78-96`, `:236-279` | Ganham `agent: Agent`; `Session.claude` fica e passa a guardar o processo de qualquer agente (nome histórico, ver Tech Decisions) |
| `events::handle`, `permission::handle` | `src/daemon/events.rs`, `src/daemon/permission.rs` | Recebem `agent`; `permission::handle` recusa pedido de agente `observe_only` |
| `procinfo` (`comm_is_claude`, `find_claude`, `is_live_claude`, `verified`) | `src/procinfo.rs:73-125` | Ganham variantes por agente que recebem o `Agent` (lista de `comm` ou, no Cursor, o argumento da `cmdline`); as de hoje ficam e chamam as novas com `Agent::Claude` |
| `focus::Target`, `claude --resume` | `src/focus.rs:129-134`, `:152`, `:180-183`, `:452` | O fallback de retomada passa a pedir o comando ao `Agent`. Para o Claude e o Cursor a regra de origem Orca (`:162-176`, `:230-262`) não muda; o opencode usa só o worktree por caminho (ver `focus` abaixo) |
| `render::subject`, `first_allow_rule`, `can_always` | `src/render.rs:112-134`, `:206-240` | O `subject` do opencode vem do adaptador (`action` e `resources`); o Claude segue pelos nomes de ferramenta de hoje |
| Instalador (`install`, `write_hooks`, `is_ours`, `install_record`, `write_backup`, `write_atomic`) | `src/installer/mod.rs:159-325`, `:153`, `:455`, `:488`; `src/installer/settings.rs:26-44` | O modelo do Claude (acrescentar sem apagar, reconhecer o que é nosso, backup, escrita atômica, registro do que foi criado) é copiado para `agents/cursor.rs` |
| `sentinel update` | `src/update/mod.rs` (`install` na linha ~311) | Roda o `install` do pacote sem flags; o `install` lê a escolha gravada |
| Widget (`model.rs`, `view.rs`) | `widget/src/model.rs`, `widget/src/view.rs:368-462` | Só mostra `session.name`; ganha o rótulo e a linha de observação |
| Perf (`dev/perf/`) | `dev/perf/container.sh`, `measure.sh` | A medição reaproveita `--sessions N`, com o campo `agent` nas sessões sintéticas |
| Fixtures | `tests/fixtures/*.json` (`permission_request.json`, `stop.json`, `notification.json`, `settings_existing.json`) | O estilo e o local dos novos |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Claude Code | Inalterado: `~/.claude/settings.json`, `sentinel hook` |
| Cursor CLI | `~/.cursor/hooks.json`: entradas `"<exe>" hook --agent cursor` em `beforeSubmitPrompt` e `stop`, acrescentadas depois das de terceiros (Orca e rtk). O Cursor também roda os hooks de `~/.claude/settings.json` com os nomes dele |
| opencode v2 | Plugin `~/.config/opencode/plugins/sentinel.js` (autocarregado; nenhuma edição de `opencode.json`), falando com o daemon em `127.0.0.1` com o token |
| Servidor do opencode v2 | O daemon não fala com ele. O plugin usa `ctx.event.subscribe`, `ctx.session.get`, `ctx.permission.list` e `ctx.permission.reply` |
| Orca | Nenhuma. O `ORCA_WORKTREE_ID` continua sendo lido do ambiente do processo do agente (`src/focus.rs:230-262`) |

---

## Components

### `agent` (o enum e a tabela por agente)

- **Purpose**: Concentrar tudo o que muda de um agente para outro.
- **Location**: `src/agent.rs` (novo)
- **Interfaces**:
  - `enum Agent { Claude, Opencode, Cursor }`
  - `Agent::from_wire(&str) -> Option<Agent>`, `Agent::wire(self) -> &'static str` (`claude`, `opencode`, `cursor`)
  - `Agent::label(self)` (`Claude`, `opencode`, `Cursor`)
  - `Agent::comms(self) -> &'static [&'static str]` (`claude`; `opencode`, `opencode2`, `opencode.exe`; vazio para o Cursor, cujo `comm` é `MainThread`)
  - `Agent::cmdline_marker(self) -> Option<(&'static str, &'static str)>`: para o Cursor, o trecho `/cursor-agent/versions/` e o fim `/index.js` que um argumento de `/proc/<pid>/cmdline` tem de ter; `None` para os outros
  - `Agent::resume_command(self, session_id) -> Vec<String>` (`claude --resume`, `opencode -s`, `agent --resume`)
  - `Agent::can_decide(self) -> bool` (Claude e opencode `true`, Cursor `false`)
  - `Agent::observe_reason(self) -> Option<&'static str>` (Cursor: `o Cursor não avisa o Sentinel quando pede permissão`)
- **Dependencies**: nenhuma
- **Reuses**: o padrão de enum com `as_str` de `Phase` (`src/daemon/state.rs:18-30`)

### `protocol` (campos novos, só acréscimos)

- **Purpose**: Carregar o agente pelo fio sem quebrar corpos antigos.
- **Location**: `src/protocol.rs`
- **Interfaces**:
  - `PermissionBody.agent: Option<String>`, `.agent_pid: Option<u32>`, `.agent_starttime: Option<u64>`; o mesmo em `EventBody`. Quem lê usa `agent_pid.or(claude_pid)`.
  - `SessionInfo.agent: String` (default `claude`), `.observe_only: bool`, `.observe_reason: Option<String>`; `PendingInfo.can_decide: bool` (default `true`).
  - `IntegrationInfo { agent, since }` e `GET /v1/integrations -> Vec<IntegrationInfo>`.
- **Dependencies**: `agent`
- **Reuses**: `#[serde(default)]` e o teste de corpo antigo e novo

### `adapters` (os tradutores puros)

- **Purpose**: Transformar o payload de cada agente em corpos do daemon, sem rede nem `/proc`, para testar com payloads reais.
- **Location**: `src/agents/mod.rs`, `src/agents/cursor.rs`, `src/agents/opencode.rs` (novos)
- **Interfaces**:
  - `cursor::translate(&Value) -> Translated` onde `Translated` é `Event(EventBody)`, `Ignore` ou `Unrecognized(String)`. `beforeSubmitPrompt` vira `UserPromptSubmit`; `stop` (qualquer `status`) vira `Stop`; os outros eventos viram `Ignore`; payload sem `conversation_id` ou sem `hook_event_name` vira `Unrecognized`. Não há `cwd` no payload: o diretório é `workspace_roots[0]`.
  - `opencode::translate(&Value) -> Translated` onde também existe `Permission(PermissionBody)`. A entrada é o envelope do plugin, `{ event, directory, agent_pid, agent_starttime, text }`, com o evento cru em `event` e o corpo dele em `event.data`. `session.execution.started` vira `UserPromptSubmit`; `session.execution.succeeded`, `.interrupted` e `.failed` viram `Stop` (negar um pedido termina em `interrupted`); `form.created` vira `Notification` com `notification_type: "elicitation_dialog"` (o tipo que `WAITING_TYPES` já reconhece), com a sessão em `data.form.sessionID`; `permission.asked` vira `Permission`; `permission.replied` vira `Replied(request_id)`.
  - Os eventos de execução não trazem diretório: ele vem de `directory`, que o plugin lê com `ctx.session.get`. O resumo não vem em `succeeded`: o plugin guarda o `data.text` do último `session.text.ended` da sessão e o manda em `text`.
  - Fim de turno repetido: o Cursor manda dois `stop` num turno abortado ou com erro. O daemon guarda os 8 últimos `generation_id` de cada sessão do Cursor e ignora o `stop` de um já visto (sem mudar estado nem notificar); sem `generation_id`, notifica. O opencode notifica todo `Stop` sem texto. No Claude um `Stop` sem texto continua notificando sempre, por decisão do Tech Lead: a suíte congelada protege o Claude e não há `stop` duplo nele.
  - `claude::is_foreign_payload(&Value) -> bool`: verdadeiro quando o payload traz `cursor_version` (o importado pelo Cursor tem `session_id`, então a falta dele não serve de sinal).
- **Dependencies**: `protocol`, `agent`
- **Reuses**: `translate::event_body` (`src/hook/translate.rs`) como modelo

### `hook` (a flag `--agent`)

- **Purpose**: Rodar o hook do Cursor com a mesma entrada de `sentinel hook`.
- **Location**: `src/hook.rs`, `src/main.rs`
- **Interfaces**: `sentinel hook [--agent cursor]`. Sem a flag é o hook do Claude de hoje, mais o `is_foreign_payload`. Com `--agent cursor`: lê o stdin, traduz, faz `POST /v1/event` com `agent: "cursor"` e o pid/starttime do processo do Cursor da cadeia de pais (achado pela `cmdline`), e **nunca** escreve no stdout. Qualquer falha termina em `exit 0` sem saída.
- **Dependencies**: `adapters`, `procinfo`
- **Reuses**: o `run` e o timeout de evento de `src/hook.rs:49-130`

### `daemon` (agente na sessão, rota do opencode, integrações)

- **Purpose**: Guardar o agente, recusar o que um agente que só observa não pode gerar, receber os eventos do plugin e anotar integrações quebradas.
- **Location**: `src/daemon/state.rs`, `events.rs`, `permission.rs`, `server.rs`, `session_actions.rs`, e `src/daemon/integrations.rs` (novo)
- **Interfaces**:
  - `Session.agent: Agent`. A chave da sessão é o id puro para o Claude e `"<agent>:<id>"` para os outros (assim dois agentes com o mesmo id não colidem e os testes do Claude seguem iguais).
  - `POST /v1/agents/{agent}/event`: corpo cru do agente, o daemon chama o tradutor. Para `agent` desconhecido, `400`.
  - `integrations::note_unrecognized(agent, now)`: guarda o primeiro instante por agente; `GET /v1/integrations` lista. O nome é sempre um `Agent` conhecido ou o literal `desconhecido`; o texto livre do corpo nunca é gravado. `integrations::note_recognized(agent)` apaga o aviso do agente; o daemon a chama quando um evento reconhecido do mesmo agente chega depois do não reconhecido. Sem esse evento o aviso fica até o daemon reiniciar (spec, AC 25 do núcleo).
  - Em `permission::handle`: IF `!agent.can_decide()` THEN responde `{decision: null}` sem criar `PendingRequest`.
  - Para o opencode: `permission::handle` segura a requisição como hoje e o plugin devolve a resposta ao servidor. O pedido fecha sem decisão, como o do Claude, em duas situações: o prazo `config.timeout_secs` passa (`Resolution::Timeout`), ou a conexão do plugin cai com o pedido aberto (`Resolution::Disconnect`, `src/daemon/permission.rs:321`); a sessão vai a `Esperando você` (`Phase::after_resolution`).
  - O plugin é instanciado uma vez por diretório no mesmo servidor, e cada instância recebe todos os eventos, mas só a do diretório da sessão pode responder (conferido na v2.6.7: `ctx.permission.list` só traz o pedido nela, e o `reply` das outras falha com `Permission request not found`). Por isso só a dona reporta o pedido. O daemon ainda deduplica por id do pedido (`per_…`) e do evento (`evt_…`).
  - Resposta recusada pelo opencode: o plugin envia `sentinel.reply_failed`; o daemon registra no stderr e no log de eventos (`source: "reply_failed"`) e, se o pedido continua aberto, o cartão volta a `Pede permissão` sem botões, pedindo a resposta no terminal.
  - Turno encerrado com pedido aberto (`session.execution.*` de fim; interromper não gera `permission.replied`): o pedido é cancelado (`Resolution::Cancelled`) e a sessão vai a `Terminou`.
  - Nome repetido no mesmo diretório: os ids do opencode começam por `ses_` e um timestamp, então o sufixo são os 4 últimos caracteres, ou 6 quando os 4 ainda coincidem. Claude e Cursor seguem com os 4 primeiros.
- **Dependencies**: `agent`, `adapters`, `protocol`
- **Reuses**: `PendingRequest`/`oneshot`, `Resolution`, o SSE e o `eventlog`

### `opencode_client` (tipos da resposta)

- **Purpose**: Nomear a resposta que volta ao plugin (`once`, `always`, `reject`). Não há cliente HTTP: o daemon não fala com o servidor do opencode.
- **Location**: `src/daemon/opencode_client.rs` (novo)
- **Dependencies**: `protocol`

### `focus` (`Abrir` por agente)

- **Purpose**: Retomar cada sessão sem levar ao lugar errado.
- **Location**: `src/focus.rs`
- **Interfaces**:
  - Claude e Cursor: a regra de hoje, com `Agent::resume_command`. No Cursor a leitura de `environ` é negada, e o worktree sai pelo caminho, o fallback que já existe; "processo morto" é decidido pela `cmdline` e pelo `starttime`.
  - opencode: sem foco por pid e sem `ORCA_WORKTREE_ID` do processo (o pid é do servidor compartilhado, com o ambiente de quem o subiu). Abre o worktree que contém o diretório da sessão; sem worktree, a notificação mostra o diretório e `opencode -s <id>`, e nenhum terminal é aberto.
  - O comando usa o id cru da sessão, não a chave `<agente>:<id>`.
  - Quando a origem da sessão da AD-048 entrar, a de uma sessão do opencode nunca vem do ambiente do servidor (que é o de quem o subiu): só do diretório da sessão.

### `plugin sentinel.js` (opencode)

- **Purpose**: Encaminhar os eventos do opencode ao daemon e, no caminho A, responder às permissões.
- **Location**: `src/installer/agents/opencode_plugin.js` (embutido com `include_str!`, escrito pelo `install`)
- **Interfaces**: `export default { id, setup(ctx) }`; assina `ctx.event.subscribe`, lê a porta e o token do arquivo de configuração do Sentinel a cada evento, busca o diretório com `ctx.session.get`, guarda o texto do último `session.text.ended`, envia o envelope a `POST /v1/agents/opencode/event` com o pid e o `starttime` do próprio processo (o servidor), responde com `ctx.permission.reply` e, ao reconectar, lista as permissões pendentes com `ctx.permission.list`. Uma resposta `Permission request not found` é ignorada. Sem daemon: descarta o evento sem erro.
- **Dependencies**: o contexto de plugin da v2 (medido na 2.6.5)
- **Reuses**: o desenho do plugin do Orca (`~/.config/opencode/plugins/orca-opencode-status-tui/tui.js`, lido só como referência; o Sentinel não depende dele)

### `installer/agents` (um instalador por agente)

- **Purpose**: Detectar, integrar e desfazer cada agente sem tocar no que é de terceiros.
- **Location**: `src/installer/agents/mod.rs`, `cursor.rs`, `opencode.rs` (novos); `src/installer/mod.rs`, `src/main.rs`
- **Interfaces**:
  - `Install { --agent <nome>... , --skip-agent <nome>... }` (repetíveis).
  - `choice::{Choice, resolve(detected, choice) -> Vec<Agent>}`: aplicado = (detectados ∪ `include`) − `skip`. Gravada no registro de instalação (`install_record`, `src/installer/mod.rs:153`) em `agents: { include: [], skip: [], integrated: { <agent>: <o que foi acrescentado> } }`.
  - `cursor::install/uninstall(paths)`: leitura do `hooks.json` em `serde_json` com `preserve_order`; acrescenta as entradas do Sentinel no fim do array de cada evento; reconhece "nosso" pelo comando `"<exe>" hook --agent cursor` (como `is_ours`, `src/installer/settings.rs:26-44`); substitui no mesmo lugar uma entrada nossa antiga; backup e escrita atômica como o Claude; JSON inválido: não escreve.
  - `opencode::install/uninstall(paths)`: o plugin leva a marca `// @sentinel-plugin`. O `install` escreve `sentinel.js` se o conteúdo mudou; um `sentinel.js` sem a marca é guardado antes em `sentinel.js.sentinel-bak-<data>`, com aviso. O `uninstall` só remove o arquivo com a marca; sem ela, mantém e avisa. Um `sentinel.js` que é link simbólico (AGE-11, mesma regra da AGE-10) nunca é seguido, substituído, copiado nem removido, com ou sem marca, mesmo quebrado: o `install` avisa que o plugin não foi atualizado e como resolver, e segue com os outros agentes.
  - `detect(paths, path_var) -> Vec<Agent>`: Cursor se `~/.cursor` existe ou `cursor-agent`/`agent` está no `PATH`; opencode se `opencode`/`opencode2` está no `PATH` ou `~/.config/opencode` existe.
  - O resumo do `install` lista por agente integrado o que entrou e onde, e o que o `uninstall` remove.
- **Dependencies**: `agent`, o `System` de `src/installer/mod.rs`
- **Reuses**: `write_backup`, `write_atomic`, `check_hooks_shape`, `Report`, o `System` falso dos testes de `tests/install.rs`

### `widget` (rótulo, linha de observação, aviso)

- **Purpose**: Mostrar o agente e o que é só observação.
- **Location**: `widget/src/model.rs` (regras puras), `widget/src/view.rs` (ligação GTK), `widget/src/style.css`
- **Interfaces**:
  - `model::show_agent_label(&[SessionInfo]) -> bool`: `true` quando há dois agentes distintos na lista.
  - `model::card_actions(&SessionInfo, has_pending) -> CardActions`: `Buttons` ou `ObserveLine`.
  - `model::amber_count`, `running_count`, `done_count`: o `observe_only` entra em rodando e terminou e nunca no âmbar (o `pending` do Cursor é sempre vazio, a regra fica explícita e testada).
  - `model::integration_notice(&[IntegrationInfo]) -> Vec<String>`.
- **Dependencies**: `protocol`
- **Reuses**: a regra e os testes de contadores do v3 (`widget/src/model.rs`); `view.rs:368-462`

### `status` e `render` (texto)

- **Purpose**: Dizer o agente nas notificações e o aviso no `status`.
- **Location**: `src/status.rs`, `src/render.rs`
- **Interfaces**: o título e o corpo da notificação ganham o nome do agente quando `show_agent_label` (a mesma regra do widget, calculada no daemon por `Sessions::agents_in_use() >= 2`); `status` imprime `integração <agente>: eventos não reconhecidos desde <data/hora>`.
- **Dependencies**: `daemon`
- **Reuses**: `render.rs:112-240`

---

## Data Models

```rust
// src/agent.rs
enum Agent { Claude, Opencode, Cursor }

// src/protocol.rs (acréscimos, todos com #[serde(default)])
struct SessionInfo { /* campos de hoje */ agent: String, observe_only: bool, observe_reason: Option<String> }
struct PendingInfo { /* campos de hoje */ can_decide: bool }
struct IntegrationInfo { agent: String, since: String /* RFC 3339 */ }

// registro de instalação (JSON), acréscimo
// "agents": { "include": ["cursor"], "skip": ["opencode"],
//             "integrated": { "cursor": { "file": "~/.cursor/hooks.json", "events": ["beforeSubmitPrompt","stop"] },
//                             "opencode": { "file": "~/.config/opencode/plugins/sentinel.js" } } }
```

**Relationships**: uma `Session` tem um `Agent`; um `PendingRequest` herda `can_decide` da sessão. O widget só lê `SessionInfo`; a regra "mostrar o rótulo" e a "linha de observação" rodam em `widget/src/model.rs`, que os testes alcançam, e não em `view.rs`.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Daemon fora do ar | Hook e plugin saem sem erro e sem saída | O agente segue o fluxo próprio dele (AGE-14) |
| Payload de formato novo | O tradutor devolve `Unrecognized`, o hook sai `0`, o daemon anota o agente | Aviso por agente no cabeçalho e no `status`; o cartão mantém o último estado (AGE-13) |
| `agent` desconhecido no corpo | `400`, nada criado, anotado como não reconhecido | Aviso por agente |
| Pedido de permissão de agente que só observa | `{decision: null}`, nenhuma pendência | Nenhum botão sem efeito (AGE-04) |
| `ctx.permission.reply` falha | O plugin avisa o daemon (`sentinel.reply_failed`), que registra e mantém o cartão pedindo permissão, sem botões | Responde no terminal |
| Evento do opencode perdido na reconexão | O plugin lista as permissões pendentes e reenvia as que faltam; o daemon deduplica por id do pedido | Nenhum pedido some |
| `hooks.json` com JSON inválido | Não escreve, diz qual arquivo e por quê, integra os outros | A integração do Cursor fica de fora até o arquivo ser corrigido |
| O mesmo evento chega de duas instâncias do plugin | O daemon deduplica por id do pedido e do evento | Um pedido e uma notificação |
| Sessão do agente morta | O `starttime` não bate: expira como hoje | Sem sessão fantasma (AGE-18) |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| `HookInput.session_id` sem default faz o parse falhar em silêncio com payload de outro agente | `src/protocol.rs:8`, `src/hook.rs:71` | O hook do Claude dentro do Cursor sai mudo hoje; mudar o parse pode criar sessões fantasma | AGE-19: `claude::is_foreign_payload` ignora explicitamente; teste com o payload real do T1 |
| O núcleo toca protocolo, daemon, procinfo, foco e widget; ~7000 linhas de testes, e literais de struct de teste listam todos os campos | `src/protocol.rs`, `src/daemon/state.rs`, `src/focus.rs`, `tests/*.rs`, `src/render.rs:383`, `:1191`, `src/eventlog.rs:121`, `src/daemon/stream.rs:218`, `:231`, `widget/src/model.rs:938`, `:951`, `src/focus.rs:648`, `:673`, `:690` | Regressão no Claude; testes que não compilam | Só acréscimos; as únicas edições de teste aceitas são o campo novo nos literais; `dev/frozen-suite.sh` compara o corpo dos testes por nome em `tests/`, `src/**` e `widget/src/**` com `f5a276e` ao fim de cada task, com a exceção estreita da T2 que iguala `ebe9101` |
| `Session.claude` e `claude_pid` guardam o pid de qualquer agente | `src/daemon/state.rs:87`, `src/protocol.rs:43`, `:64` | Nome enganoso no código | Comentário no campo; renomear fica para depois (exige alterar testes, proibido aqui) |
| `comm_is_claude` e `is_live_claude` decidem a vida da sessão pelo `comm` | `src/procinfo.rs:73-125` | O `comm` do Cursor (`MainThread`) é o de qualquer programa em Node | O Cursor casa pela `cmdline`; teste com `/proc` falso por agente (`procinfo::fake`) |
| O `Stop` do Claude depende de `last_assistant_message` ou do JSONL do transcript | `src/daemon/events.rs:30-37`, `src/transcript.rs:12-45` | Resumo vazio ou errado em outros agentes | AGE-12: o resumo vem do adaptador; sem texto, sem resumo; teste por agente |
| Credenciais em texto puro nos arquivos do opencode (`opencode.json`, `service.json`) | spike T1 | Vazamento em log ou fixture | O Sentinel não os lê (caminho A); teste que põe uma senha falsa no `HOME` de teste e a procura no log, no `events.jsonl` e na saída |
| API v2 do opencode experimental, eventos voláteis | discovery 2.2 | Pedido perdido, aprovação que não chega | Reconexão + listagem de pendentes, deduplicação por id, contrato por versão (AGENF-05) |
| Plugin morto com a requisição longa aberta | `src/daemon/permission.rs:72`, `:321` | Pedido pendente para sempre no widget | Prazo `timeout_secs` e `Resolution::Disconnect` fecham o pedido sem decisão e levam a sessão a `Esperando você` (spec, opencode AC 18) |
| Nome de agente livre no corpo chegaria ao widget | `src/daemon/integrations.rs` (novo) | Texto arbitrário no cabeçalho | Só `Agent` conhecido ou o literal `desconhecido` entra no registro |
| Docs do Cursor mudam e hoje trazem duas superfícies (`hooks.json` camelCase e `~/.grok/hooks`) | discovery 2.3 | A integração quebra em silêncio | AGE-13 torna a quebra visível; o T1 diz qual superfície o `cursor-agent` obedece; contrato por versão |
| `hooks.json` do Cursor tem hooks do Orca e do rtk e o Cursor roda todos | discovery 2.3 | Apagar ou reordenar quebra o Orca ou o rtk | Só acrescenta no fim; fixtures com entradas de terceiros em `install` e `uninstall` (AGE-11) |
| O Cursor trata JSON inválido de um hook de ação como bloqueio | discovery 2.3 | Um hook nosso com saída ruim travaria o agente | O hook do Cursor nunca escreve no stdout e só assina `beforeSubmitPrompt` e `stop`, que não bloqueiam |
| Plugin do opencode em JS precisa de teste automatizado | `dev/Dockerfile` | Sem teste, o plugin quebra em silêncio | A imagem de desenvolvimento ganha o `node`; o teste roda o plugin contra um contexto falso e um daemon falso em `127.0.0.1` |
| Medição de memória com três agentes depende do harness sintético | `dev/perf/` | Número que não vale | O harness ganha o campo `agent` e usa o mesmo comando do v3; o resultado entra em `measurements.md` |
| A suíte roda no `dev/cargo` (Docker) e a CI usa a mesma imagem | `.github/workflows/ci.yml` | Teste que só passa fora do contêiner | Todo teste novo roda no `dev/cargo test`; nada de rede real nem de tela do dono |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Vocabulário de eventos | Os adaptadores emitem os nomes de evento do Claude; o `Phase::after_event` não muda | O discovery propôs trocar as strings por um enum `Kind`; isso mexe em `state.rs` e nos testes dele. Traduzir na borda mantém o Claude e a suíte intactos (AD-058) |
| Renomear `claude_pid` e `Session.claude` | Não renomear; acrescentar `agent_pid` e ler `agent_pid.or(claude_pid)` | O PRD e o discovery falam em renomear com alias; renomear muda linhas de teste que não são só um campo acrescentado, e AGE-17 só aceita essa edição |
| Literais de struct nos testes existentes | Aceitar a edição mecânica que só acrescenta o campo novo (`agent: ...`, `can_decide: ...`, `Target.agent`), e nenhuma outra | Acrescentar um campo quebra a compilação dos literais que listam todos os campos: `PermissionBody` (`src/render.rs:383`, `src/eventlog.rs:121`), `EventBody` (`src/render.rs:1191`), `SessionInfo` (`src/daemon/stream.rs:218`, `widget/src/model.rs:938`), `PendingInfo` (`src/daemon/stream.rs:231`, `widget/src/model.rs:951`), `Target` (`src/focus.rs:648`, `:673`, `:690`). Apontados na revisão do Dev Sênior; sem a regra, a promessa "nenhum teste alterado" não se cumpre |
| Chave da sessão | Id puro para o Claude, `"<agent>:<id>"` para os outros | Sem colisão entre agentes e nenhum teste do Claude muda |
| Quem responde ao servidor do opencode | O plugin, por `ctx.permission.reply` (caminho A, T1) | O Sentinel não lê a senha (AGENF-01, AD-065) |
| Rota do opencode | `POST /v1/agents/{agent}/event` com o envelope do plugin e o evento cru dentro | O plugin só acrescenta o que o evento não traz (diretório, pid, texto); a tradução, que muda com a versão, fica em Rust, onde o contrato é testável |
| Cursor | Só assina `beforeSubmitPrompt` e `stop`; nunca escreve no stdout | Não pode bloquear nem ser tomado por decisão; o `sessionStart`/`sessionEnd` ficam fora (fire-and-forget, sem valor no estado) |
| Aviso de integração | Por agente, o primeiro instante, em `GET /v1/integrations`; sem tipo de evento novo no SSE | Uma rota pequena evita mexer no contrato do stream (`/v1/stream`); o widget a consulta ao receber o `snapshot` e a cada 30 s (T13) |
| Teste de contrato | `tests/fixtures/agents/<agente>/<versão>/*.json`, um teste por arquivo que o roda pelo tradutor | A versão está no caminho; versão nova é diretório novo, sem mexer nos anteriores (AGENF-05) |
| Congelar a suíte | `dev/frozen-suite.sh` compara, para cada arquivo de `tests/`, `src/**` e `widget/src/**`, o corpo de cada teste e de cada helper de teste de `f5a276e` com o de `HEAD` por nome (a região é `tests/**` inteiro, os arquivos `*_tests.rs` e o bloco `#[cfg(test)]` até o fim do arquivo). Aceita só linhas acrescentadas que dão valor a um campo da lista fechada e a exceção estreita caminho:fn de cinco testes de `tests/install.rs`, somente quando o corpo no HEAD é igual ao de referência em `ebe9101`; qualquer linha apagada ou alterada, um `assert` afrouxado ou um nome que sumiu falha. Testes novos são aceitos | "Sem alterar testes" vira uma verificação que roda, e o que ela prova é o que a spec promete (AGE-17) |
| `node` na imagem de desenvolvimento | Entra só em `dev/Dockerfile` (e na CI, que usa a imagem); fica no README | Dependência nova do ambiente de desenvolvimento: o binário e quem instala não precisam de `node` |
| Rótulo no widget | Regra por contagem de agentes distintos na lista, calculada em `model.rs` | Roda onde os testes alcançam; o daemon usa a mesma regra para a notificação |
| Sem versão nova | A 0.5.0 só na release | Pedido do dono; o `Cargo.toml` passou a `0.5.0` no PR da release |

> **Project-level decisions** que esta feature fixa: AD-057 a AD-063 em `.specs/STATE.md`.
