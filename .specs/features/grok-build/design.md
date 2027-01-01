# Grok Build como agente Design

**Spec**: `.specs/features/grok-build/spec.md`
**Status**: Draft

---

## Architecture Overview

O Grok entra como o Cursor entrou (AD-058, AD-061): um adaptador puro traduz o payload para `EventBody`, o daemon fala o vocabulário de eventos de hoje e a diferença entre agentes vira dado no enum `Agent`. Nada novo no contrato: `promptId` viaja em `EventBody.generation_id`.

```mermaid
flowchart LR
    G[Grok Build<br/>~/.grok/hooks/sentinel.json] -->|sentinel hook --agent grok| H[hook/grok.rs]
    H -->|adaptador agents/grok.rs| D[daemon POST /v1/event]
    G -.->|importa ~/.claude/settings.json| C[sentinel hook<br/>ignora payload nativo, PR 112]
    D --> S[Sessions: regra de turno] --> W[widget] & N[notificações]
```

**Depende de dois PRs abertos**: 112 (ignorar o payload no hook do Claude, detecção de `grok_present`, limpeza na volta de versão) e 110 (`widget/src/agents.rs`, símbolo por agente). A implementação começa depois dos dois na `main`.

---

## Code Reuse Analysis

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `Agent` | `src/agent.rs` | Variante `Grok` |
| Adaptador e hook do Cursor | `src/agents/cursor.rs`, `src/hook/cursor.rs` | Modelo de `grok.rs`; `Translated` passa para `src/agents/mod.rs` |
| Dedup de fim de turno | `src/daemon/events.rs:44-72`, `State::turn_ended` e `end_turn`, `ENDED_TURNS = 8` | Vale para `Cursor` e `Grok`; o Grok ganha o turno aberto |
| Regra do `sentinel.js` para link | `src/installer/agents/opencode.rs` (`is_link`, `back_up`) | Mesma regra em `installer/agents/grok.rs` |
| `write_json_atomic` | `src/installer/agents/mod.rs` | Só depois de conferir que o destino não é link: ela resolve links |
| Fallback de retomada | `src/focus.rs` (`resume_in_terminal`, `resumable_id`) | `grok --resume`; programa do Cursor resolvido antes |
| Limpeza na volta de versão | `src/update/mod.rs` (`remove_old_agent_integrations`, PR 112) | Acrescentar o Grok com limiar próprio |
| Símbolo `Outro` | `widget/src/agents.rs` (PR 110) | `grok` mapeia para o hexágono, com nome `Grok` |

---

## Components

### `agent`

`Agent::Grok`: `wire` `grok`, `label` `Grok`, `ALL` com 4. `comms()` vazio e `cmdline_marker()` `None` até o spike. `resume_command` `["grok", "--resume", id]`. `can_decide` `false`. `observe_reason` passa a ser um `match`: Cursor com o texto de hoje, Grok com `o Sentinel só observa o Grok; a permissão é respondida no terminal`. O `HookAgent` do `src/main.rs` ganha `grok`.

### `agents/grok.rs` (tradutor)

`translate(&Value) -> Translated`, lendo as chaves camelCase:

| `hookEventName` | Condição | Sai |
| --------------- | -------- | --- |
| `user_prompt_submit` | - | `UserPromptSubmit` |
| `stop` | `reason == "end_turn"` | `Stop` |
| `stop` | outro `reason` | `Ignore` |
| `stop` | sem `reason` | `Unrecognized` |
| `stop_failure`, `stop_cancelled` | - | `Stop` |
| qualquer um | `subagentType` presente | `Ignore` |
| outro nome | - | `Ignore` |
| - | sem `sessionId` ou `hookEventName` | `Unrecognized` |

`session_id` = `sessionId`; `cwd` = `cwd` ou `workspaceRoot`; `generation_id` = `promptId`; `last_assistant_message` = `lastAssistantMessage`; `transcript_path` sempre `None` (senão o daemon leria arquivo do Grok). Nomes conferidos no spike; se o payload real divergir, o spike manda.

### `hook/grok.rs`

Igual a `hook/cursor.rs`: traduz, confere o dono da porta (AD-008), envia `POST /v1/event`, nunca escreve no stdout, sai 0. Processo: antes de tudo, se os argumentos de qualquer ancestral têm `agent leader` (em sequência), não há `agent_pid` nem origem, sem olhar o nome do executável. Senão, `find_agent(self_pid, Agent::Grok)`; sem marcador, `None`.

`hook/cursor.rs` e `hook.rs`: o ramo `Agent::Cursor` sai cedo quando `GROK_HOOK_EVENT` existe (variável reservada que o Grok injeta em todo hook). O hook do Claude não muda: o filtro do PR 112 usa só chaves que o Claude Code nunca manda (`hookEventName`, `sessionId`, `workspaceRoot`, ou `promptId` sem `transcript_path`).

### `daemon`

- `events.rs`: o filtro de turno passa de `agent == Cursor` para `Cursor | Grok`.
- `state.rs`: `Session` ganha `open_turn: Option<String>`. Só para o Grok: no `UserPromptSubmit` com `generation_id`, se `open_turn` é outro, `end_turn(key, open_turn)`; grava o novo. No `Stop`, limpa quando é o mesmo.
- `short_id`: `Grok` junto de `Opencode` (sufixo do fim do id).
- A chave `grok:<id>` e o `observe_only` já saem das regras genéricas.

### `installer/agents/grok.rs`

- `home(paths, grok_home: Option<&Path>) -> PathBuf`: `GROK_HOME` absoluto ou `~/.grok`. Vem de um método novo `System::grok_home()` **com implementação padrão `None`**, para o `System` falso de `tests/install.rs` continuar compilando.
- `hooks_file` = `<home>/hooks/sentinel.json`:

```json
{ "hooks": {
  "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "\"/…/sentinel\" hook --agent grok || true", "timeout": 5 }] }],
  "Stop": [ … ], "StopFailure": [ … ], "StopCancelled": [ … ]
} }
```

- "Nosso" = todo handler do arquivo é um comando `sentinel hook --agent grok`, com ou sem `|| true`.
- `install` e `uninstall`: `symlink_metadata` primeiro; link nunca é tocado. Arquivo que não é nosso: backup `sentinel.json.sentinel-bak-<data>` (não termina em `.json`, o Grok não o carrega).
- Registro: `agents.integrated.grok = { "file": … }`; o `uninstall` usa o caminho gravado.

### `installer/agents/mod.rs` (detecção)

- `grok_present`: a pasta do Grok existe, ou um `grok`, `agent` ou `cursor-agent` do `PATH` resolve para `.grok` ou `agent-host*`. O `is_grok_binary` do PR 112 aceita qualquer nome com `grok`; para o binário `grok` só o destino conta.
- `legacy_cursor`: `~/.local/share/cursor-agent/versions` com uma pasta, ou launcher do `PATH` que não é o Grok.
- `cursor` = `legacy_cursor || (~/.cursor && !grok_present)`.
- `grok_only_cursor_on_path` passa a ser falso quando a pasta `versions` tem uma versão.
- O aviso "ainda não é suportado" sai.

### `update`

`const FIRST_WITH_GROK: Version` = a versão que publicar o Grok. Entra como `0.7.0` e desce para `0.6.0` se a release for essa: um limiar alto demais só remove e o `install` antigo que conhece o Grok recria; baixo demais deixa hook órfão. A limpeza usa `grok::uninstall`, com o caminho do registro, antes do `install` antigo, e aborta o downgrade se falhar. O `|| true` cobre a volta feita pelo `install-release.sh`, que não passa pelo `update`.

### `focus`

`Target.agent` já escolhe o comando. Sessão do Grok sem `agent_pid` e sem origem (líder compartilhado ou processo não achado) segue a regra do opencode: worktree do Orca que contém o `cwd` e, sem ele, aviso com o diretório e `grok --resume <id>`, sem terminal novo e sem ler ambiente de processo. Para o Cursor, o programa é o `cursor-agent` da versão mais nova em `~/.local/share/cursor-agent/versions` (maior nome de pasta), passado como argumento posicional ao `bash -lc`, nunca interpolado. Sem essa pasta: `agent` como hoje, salvo quando o Grok está presente, caso em que sai o aviso com o diretório.

### `widget`

`widget/src/agents.rs`: `grok` vira `Symbol::Outro` com nome `Grok`, sem variante nova nem SVG novo; quando o PD entregar o desenho, ganha variante própria. A dica do símbolo do Grok é `Grok Build`; o nome acessível é `Grok`. A regra de mostrar o nome em texto segue a ORI-02.

---

## Spike (T1)

Contêiner `ubuntu:24.04`, `--network none`, `HOME` e `GROK_HOME` temporários, o binário do Grok montado só leitura a partir de uma cópia, API falsa em `127.0.0.1`. Nada de `~/.grok` do dono é montado. Se o Grok não rodar sem conta ou sem rede, o spike para e pergunta.

Perguntas, na ordem em que mudam o design:

1. **Quem é o pai do hook** na TUI, em `-p` e com `grok host-server`. Se um servidor compartilhado roda os hooks, o pid e o ambiente não são do terminal (o mesmo caso do opencode, AD-065 b): o Grok fica sem `agent_pid` e sem origem, e o spike termina em `Decisão: voltar ao dono`.
2. **Marcador**: `comm`, `exe` ou argumento da `cmdline`, com `starttime`.
3. Payload real e ordem dos relatos; `Stop` de fim de sessão; subagente.
4. O que roda dos arquivos do Claude e do Cursor; `GROK_HOOK_EVENT` presente; pasta sem confiança.

---

## Frozen-suite (AGE-17)

**Nenhuma exceção é necessária.** `dev/frozen-suite.sh`, `EXCEPTIONS`, `NOTICE_EXCEPTIONS` e `added_field` não mudam: não há campo novo no contrato, `System::grok_home` tem implementação padrão e `git grep -i grok f5a276e -- src tests widget` não acha nada. Se o spike ou a implementação pedir uma exceção, a task para e volta ao Tech Lead.

Os testes que usam `grok` como nome de agente desconhecido não estão na base congelada e mudam assim:

| Arquivo (teste) | De | Para |
| --------------- | -- | ---- |
| `src/agent.rs` (`wire_names_round_trip`) | `"grok"` | `"outro-agente"` |
| `src/protocol.rs` (`body_without_agent_is_claude`) | `"agent":"grok"` | `"agent":"outro-agente"` |
| `tests/agent_core.rs` (`unknown_agent_is_a_400_and_creates_no_session`) | `"agent": "grok"` (duas) | `"agent": "outro-agente"` |
| `tests/agent_core.rs` (`unknown_agent_name_is_recorded_as_desconhecido_never_the_body_text`) | `"grok-<script>alert(1)</script>"` e `contains("grok")` | `"intruso-<script>alert(1)</script>"` e `contains("intruso")` |
| `tests/agent_opencode.rs` | `/v1/agents/grok/event` | `/v1/agents/outro-agente/event` |
| `widget/src/agents.rs` (PR 110) | linha `"grok"` de `each_known_agent_has_its_shape` e `look("grok")` | `"outro-agente"` |
| `widget/src/model.rs` (PR 110: `unknown_agent_shows_the_hexagon_and_its_name`, `pill_does_not_change_with_the_agent`) | `"grok"` | `"outro-agente"` |
| `widget/src/view.rs` (PR 110: `the_symbol_name_is_the_agent_name_on_the_card`, `the_symbol_has_the_agent_name_as_label_and_tooltip`) | `"grok"` | `"outro-agente"` |

Os testes do PR 112 que esperam o aviso "ainda não é suportado" (`tests/agent_install.rs`) mudam com a T7; também não estão na base.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Daemon fora do ar, token ilegível, payload ruim | Hook sai 0 sem saída | O Grok segue o fluxo dele |
| Binário sem suporte ao Grok chamado pelo hook | `\|\| true` | Nada bloqueia |
| Formato novo | `unrecognized` ao daemon | Aviso por agente no `status` e no cabeçalho |
| `sentinel.json` é link ou de terceiro | Não toca, ou faz backup | Aviso no `install` |
| Remoção falha na volta de versão | Downgrade cancelado | Versão atual continua |
| Pasta sem confiança no Grok | Nenhum hook roda | Sem cartão; o resumo do `install` e o README avisam |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| Exit 2 de hook bloqueia o pedido no Grok, e o `clap` sai 2 em `--agent` desconhecido | `src/main.rs:30-33` | Volta de versão trava o Grok | `\|\| true` e `grok::uninstall` |
| Hooks rodando num `host-server` compartilhado | guia do Grok, "daemon route" | `Abrir` no terminal ou worktree errado | Pergunta 1 do spike |
| Queda do líder compartilhado sem `agent_pid` | `spike.md` | Sessão fica `Rodando` até o prazo de inatividade | Risco aceito |
| Sem `agent_pid`, o `Abrir` de fora do Orca só mostra aviso | `src/focus.rs` (ABR-45) | GRK-05 não se cumpre | O marcador é condição do spike; sem ele, volta ao dono |
| `write_bytes_atomic` segue links | `src/installer/agents/mod.rs` | Escrever fora da pasta do Grok | Conferir o link antes; teste com link válido e quebrado |
| O `hooks.json` do Cursor é escrito através do link (preserva o link), e o `sentinel.js` nunca é seguido | `installer/agents/cursor.rs`, `opencode.rs` | A regra "igual à dos dois" é ambígua | O `sentinel.json` segue a do `sentinel.js`, a mais estrita; o Cursor não muda aqui |
| `detect` hoje toma `~/.cursor` por Cursor | `src/installer/agents/mod.rs` | Hooks do Cursor em quem só tem Grok | Regra nova de detecção |
| `backgroundTasks` acorda a sessão depois do `Stop` | guia do Grok | `Terminou` e depois trabalho sem `Rodando` | Spike registra se há `UserPromptSubmit`; sem ele, limite documentado |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Id do turno | Reusar `generation_id` | Sem campo novo no contrato nem exceção na suíte |
| Turno aberto | Só no daemon, em memória | Os relatos do Grok não têm ordem entre si |
| Símbolo | `Outro` com nome próprio | O dono quer o hexágono até o desenho sair |
| `\|\| true` no comando | No arquivo, não no binário | Protege contra binários que já foram publicados |

> **Project-level decisions**: AD-071 em `.specs/STATE.md`.
