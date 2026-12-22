# Spike T1: Cursor, opencode e `comm`

**Spec**: `.specs/features/multiagente/spec.md` (P1: Spike da etapa 0, AC 1 a 8)
**Base**: `main` em `c1f1298`
**Resultado**: o caminho A da AD-060 funciona e o hook atual não cria sessão dentro do Cursor. Dois critérios aprovados não se cumpriam como estavam escritos (processo do Cursor e servidor compartilhado do opencode); o dono aprovou as mudanças (AD-065). Decisão no fim do arquivo.

## Como foi medido

- Versões: `claude` 2.1.346, `opencode`/`opencode2` 2.6.5, `cursor-agent`/`agent` 2026.12.10-bbb5732.
- Contêiner `ubuntu:24.04` com `--network none` (só loopback), sem display, `HOME` temporário, binários dos agentes montados somente para leitura (AC 7).
- Modelos falsos em `127.0.0.1`, sem conta nem chave real: para o opencode, um servidor no formato OpenAI `chat/completions`; para o Cursor, uma API falsa (`--endpoint http://127.0.0.1:…`) que responde o login e a lista de modelos e, por HTTP/2, o `agent.v1.AgentService/Run`, pedindo um comando de shell e encerrando o turno. Scripts descartáveis, fora do histórico.
- TUIs dirigidas por `script` dentro do contêiner.
- No host, só leitura: `/proc/<pid>/comm` e `exe` dos processos de `claude` e `opencode` que já rodavam, nomes das chaves (sem valores) e modo dos arquivos de configuração do opencode, o código do plugin do Orca como referência e o conteúdo dos pacotes dos agentes. Nenhuma configuração do dono foi alterada, nenhuma sessão foi aberta no Orca.
- O que vem de API falsa: os payloads e o comportamento são do programa real; o texto do modelo, os ids e os caminhos (`/tmp/p`) são sintéticos.

## 1. Hook atual dentro do Cursor CLI (AC 1)

O Cursor importa os hooks de `~/.claude/settings.json` por padrão (num `HOME` novo, sem nenhuma opção ligada) e roda também os de `~/.cursor/hooks.json`. Payloads em `spike/cursor-hook-claude-import.json`.

| Hook no `settings.json` do Claude | Roda no Cursor como | `hook_event_name` recebido |
| --- | --- | --- |
| `SessionStart` | `sessionStart` | `sessionStart` |
| `UserPromptSubmit` | `beforeSubmitPrompt` | `beforeSubmitPrompt` |
| `Stop` | `stop` | `stop` |
| `PermissionRequest` | não roda (mapeado para nada no código do Cursor) | - |
| `Notification` | não roda (sem equivalente) | - |

- Campos comuns: `conversation_id`, `generation_id`, `model`, `session_id`, `hook_event_name`, `cursor_version`, `workspace_roots`, `user_email`, `transcript_path`. **`session_id` vem**, igual ao `conversation_id`. **Não há `cwd`**: o diretório está em `workspace_roots`.
- `beforeSubmitPrompt` acrescenta `prompt` e `attachments`; `stop` acrescenta `status` (visto: `completed`, `aborted`, `error`) e `loop_count`.
- `user_email` veio `null` (conta falsa). Com conta real vem o e-mail: as fixtures futuras precisam trocá-lo.
- Em `-p` (sem TUI) só `sessionStart` e `sessionEnd` rodaram; `beforeSubmitPrompt` e `stop` rodam na TUI.
- **O que `sentinel hook` faz hoje**: lê o JSON sem erro, não reconhece o nome do evento em camelCase, sai `0` com 0 bytes no stdout e não cria sessão (`status`: `Nenhuma sessão ativa`). Controle no mesmo contêiner: o mesmo corpo com `UserPromptSubmit` cria sessão. A AC 8 do Cursor (AGE-19) já vale hoje, pelo nome do evento.
- **Correção ao design**: `claude::is_foreign_payload` não pode se basear em "sem `session_id`", porque ele vem. O sinal é `cursor_version` (ou `conversation_id`) presente.
- Ambiente do hook: `CURSOR_VERSION`, `CURSOR_PROJECT_DIR`, `CLAUDE_PROJECT_DIR`, `CURSOR_INVOKED_AS`, e as variáveis herdadas do terminal (`ORCA_WORKTREE_ID` de teste chegou ao hook).
- Cadeia de pais do hook: `bash -c` → processo principal do Cursor.

## 2. Servidor do opencode v2 (AC 2)

### Autenticação

- **HTTP Basic**, cabeçalho `Authorization: Basic base64("opencode:<senha>")`. O usuário é fixo: `opencode`.
- Também aceita `?auth_token=base64("opencode:<senha>")` na URL. `Bearer`, outro usuário, usuário vazio e cabeçalho próprio dão `401`, sem `WWW-Authenticate`.
- Onde a credencial vive (modo de serviço, o padrão da TUI), ambos `0600`:
  - `~/.config/opencode/service.json`, chave `password`;
  - `~/.local/state/opencode/service.json`, chaves `id`, `version`, `url`, `pid`, `password`.
- Com `opencode2 serve` avulso a senha é impressa na saída; o binário também lê `OPENCODE_PASSWORD` e `OPENCODE_SERVER_PASSWORD`. No modo `acp` (chat do Orca) o filho é `serve --stdio`; onde fica a senha dele **não foi medido** (o caminho A não precisa).

### Quem responde à permissão: **o plugin (caminho A)**

- O plugin de servidor (`export default { id, setup(ctx) }` em `~/.config/opencode/plugins/*.js`, carregado sem editar `opencode.json`) tem `ctx.permission.reply({ sessionID, requestID, decision })`, além de `ctx.permission.list({ sessionID })` e `get`. **Não precisa de senha.**
- Medido com `once`, `reject` e `always`: a chamada resolve, o servidor emite `permission.replied` e o comando roda (`once`, `always`) ou não (`reject`). A chamada de resposta usa `decision`, também na rota HTTP `POST /api/session/{id}/permission/{req}/reply`; o evento `permission.replied` traz o campo `reply` (`spike/opencode-2.6.5/permission.replied.json`).
- Eventos por `ctx.event.subscribe()`, com o corpo em `data`. Payloads em `spike/opencode-2.6.5/`: `permission.asked`, `permission.replied`, `form.created`, `session.execution.started`, `session.execution.succeeded` e, a mais, `session.execution.interrupted` e `session.execution.failed`.

### O que o design não previa

1. **Um servidor para todos os terminais.** A TUI (`opencode` ou `opencode2`) sobe um filho `opencode.exe serve --service` e as seguintes o reusam. Com dois terminais (`ORCA_WORKTREE_ID=first` e `second`) houve um servidor só, e o plugin viu `first` para as sessões dos dois diretórios. Consequências:
   - o pid do plugin é o do serviço: fechar o terminal não mata o processo, e a sessão não expira por processo morto (AGE-18);
   - ler `ORCA_WORKTREE_ID` do ambiente do processo (`src/focus.rs:234`) daria o worktree de quem subiu o serviço: o `Abrir` poderia ir ao worktree **errado**;
   - o foco por pid no X11 e o `opencode -s <id>` (só quando o processo morreu) também não valem.
2. **O plugin é instanciado por diretório, no mesmo processo, e cada instância recebe todos os eventos.** Com 2 diretórios, cada evento chegou 2 vezes; a primeira resposta vale e a segunda dá `Permission request not found`. O daemon precisa deduplicar por id do pedido (inclusive duas requisições longas do mesmo pedido), ou o plugin filtrar por `location` e tratar os eventos que não a trazem.
3. `session.execution.*` e `permission.replied` **não têm `location`**, e nenhum tem o diretório em `data`: o plugin o busca com `ctx.session.get({ sessionID })`, que devolve `location.directory` da sessão (igual nas duas instâncias). O `id` do evento (`evt_…`) também é igual nas duas.
4. Negar termina em `session.execution.interrupted`, não em `succeeded`. Sem mapear `interrupted` (e `session.execution.failed`, capturado com o modelo falso respondendo `400`), a sessão fica `Rodando`.
5. Em `form.created` o id da sessão é `data.form.sessionID`.
6. O resumo não vem em `succeeded`: o texto está em `session.text.ended` (`data.text`), que o plugin precisa guardar. O `ctx.client` citado em v1 não existe.

## 3. `comm` e executável (AC 3)

| Programa | `comm` em `/proc/<pid>/comm` | `/proc/<pid>/exe` |
| --- | --- | --- |
| `claude` | `claude` | `…/@anthropic-ai/claude-code/bin/claude.exe` |
| `opencode` | `opencode` | `…/@opencode/cli/bin/opencode.exe` |
| `opencode2` | `opencode2` | o mesmo `opencode.exe` |
| servidor filho (`serve --service`, `serve --stdio`) | `opencode.exe` | o mesmo `opencode.exe` |
| `cursor-agent` | `MainThread` | **ilegível** (`EACCES` para o próprio usuário) |
| `agent` | `MainThread` | **ilegível** |

**O `agent` do Cursor não se distingue de outro programa pelo `exe`.** O Cursor se marca como não inspecionável: `exe` e `environ` dão acesso negado. Com `CURSOR_AGENT_ALLOW_PROCESS_INSPECTION=1` (desligado por padrão) o `exe` passa a ser o `node` da pasta da versão. O `comm` é `MainThread`, o mesmo de outros programas em Node.

O que continua legível: `stat` (`ppid`, `starttime`) e `cmdline`. O `argv` é `…/agent` (ou `…/cursor-agent`), `--disable-sigusr1`, `…/cursor-agent/versions/<versão>/index.js`; o caminho do `index.js` identifica o Cursor. Há um segundo processo, `index.js worker-server`, que não está na cadeia do hook.

Para `claude` e `opencode`, os `comm` do design valem: `claude`; `opencode`, `opencode2`, `opencode.exe`.

## 4. O Cursor evita pedir o que ele já libera? (AC 4)

Fatos, sem decisão. Comandos pedidos pela API falsa, hooks nativos registrando:

| Caso | `preToolUse` e `beforeShellExecution` | TUI |
| --- | --- | --- |
| `echo …` com `Shell(echo)` na lista de liberados | rodam | não pergunta, executa |
| `touch …` fora da lista | rodam, antes da pergunta | `Run this command? Not in allowlist: touch` |
| fora da lista, hook responde `{"permission":"allow"}` | rodam | **pergunta do mesmo jeito** |
| fora da lista, hook responde `{"permission":"deny"}` | rodam | não pergunta, bloqueia |

- O payload de `beforeShellExecution` (`command`, `cwd`, `sandbox`, `tool_use_id` e os campos comuns) **não diz** se o Cursor vai liberar ou perguntar. Os dois primeiros casos têm os mesmos campos.
- Logo, um hook não sabe o que o Cursor já libera, e um `allow` do Sentinel não substitui a pergunta do terminal.

## Não medido

- Cursor com conta e modelo reais (exige rede externa).
- Senha do servidor no modo `acp`; `ctx.permission.list` depois de reconexão.
- MCP e leitura de arquivo no Cursor (só shell).
- Payload de `session.text.ended` (origem do resumo).

## O que faltava e as opções

**1. Identificar o processo do Cursor** (spec, núcleo AC 24; design, `exe_must_contain` e `comms`). Impossível por `exe`.
- a) (recomendada) Trocar o critério para `cmdline`: o processo só vale se um argumento é `…/cursor-agent/versions/<v>/index.js`, com o `starttime` de `stat`. Sem ler `environ`: o hook envia o `ORCA_WORKTREE_ID` no corpo, ou o `Abrir` usa o worktree pelo caminho, que já é o que acontece quando `environ` é negado. Enviar o worktree no corpo do hook cria um campo fora da lista do AC 1 do núcleo (suíte congelada): a spec precisa incluí-lo; a spec `abrir-origem` (AD-048) já cria o campo `origin` e pode ser reusada. O plugin do opencode não deve enviá-lo.
- b) Cursor sem pid: a sessão só expira pelo prazo de inatividade (perde AGE-18 no Cursor).
- c) Pedir `CURSOR_AGENT_ALLOW_PROCESS_INSPECTION=1` ao usuário: enfraquece a proteção do Cursor. Não recomendada.

**2. opencode com servidor compartilhado** (spec, AC 6 e 16 do núcleo, AC 12 do opencode; AD-048).
- a) (recomendada) Para o opencode: `Abrir` pelo diretório da sessão (worktree por caminho), nunca pelo ambiente nem pelo pid; "processo morto" passa a ser o serviço morto, e o resto expira por inatividade. O `Abrir` fora do Orca precisa de regra nova (mostrar o diretório, ou retomar mesmo com o serviço vivo).
- b) Plugin de TUI, que roda no processo do terminal, para informar pid e worktree por sessão: mantém os critérios, custa um segundo plugin e um spike curto (não medido).

As correções que não mudam critério (itens 2 a 6 da seção 2 e `is_foreign_payload`) estão em `design.md`.

## O que o dono aprovou

Nota: dono, 2026-12-20. Aprovadas as duas recomendações (AD-065):

1. **Cursor** (opção 1a): o processo é identificado pela `cmdline` (argumento `…/cursor-agent/versions/<v>/index.js`) com o `starttime` de `stat`, sem ler `environ` e sem pedir `CURSOR_AGENT_ALLOW_PROCESS_INSPECTION`.
2. **opencode** (opção 2a): `Abrir` pelo diretório da sessão (worktree por caminho), nunca pelo ambiente nem pelo pid. "Processo morto" é o serviço morto; o resto expira por inatividade. Fora do Orca, `Abrir` mostra o diretório e o comando `opencode -s <id>`, sem abrir terminal.

Decisão: seguir
