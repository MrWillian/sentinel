# Spike T1: Grok Build

**Spec**: `.specs/features/grok-build/spec.md` (P1: Spike do Grok, AC 1 a 7)
**Base**: `main` em `ffdafdb` (v0.5.0 publicada)
**Resultado**: os hooks nativos funcionam e o payload bate com o design. Na TUI padrão e no `grok -p` o hook é descendente do `grok` do terminal. No modo de líder compartilhado (`--leader`), os hooks de todos os terminais rodam sob o líder criado pelo primeiro, com o ambiente dele. Pelo critério do design, isso voltou ao dono, que aprovou uma regra para esse modo. Decisão no fim do arquivo.

## Como foi medido

- Versão: `grok 2.0.31 (6601fc1d2a9d, public 1.0.122) [unified]`, Linux x86_64. A spec citava o guia da 2.0.25; o que segue vem do binário e do guia da 2.0.31.
- Origem do binário: feed público `https://x.ai/cli/unified` (`latest` = `2.0.31`), download anônimo de `agent-host-2.0.31-linux-x86_64`, sha256 `096dcc26c625c745dc045761b5ca3025c2c95b954f049af1de4b4af6ec6287fc` conferido. A troca pelo `cursor-agent update --channel grok` exige login e não foi usada.
- Execução: contêiner `ubuntu:24.04` com `--network none` (só loopback), sem display, `HOME` e `GROK_HOME` em `tmpfs`, binário montado somente para leitura e copiado para `$GROK_HOME/bin/agent-host`, com os links `grok` e `agent`. Nada do host do dono foi montado além do binário baixado e dos scripts descartáveis.
- Conta: nenhuma. `XAI_API_KEY` com um valor inventado e um modelo em `config.toml` com `base_url` em `127.0.0.1`, formato `chat/completions`. O texto do modelo é sintético; processos, payloads e ordem são do programa real.
- TUI: dirigida por um pseudo-terminal em Python dentro do contêiner.
- Hooks: um script que grava o stdin, as variáveis `GROK_*`, `CURSOR_*`, `CLAUDE_*` e `ORCA_*` e, para cada ancestral, `comm`, `cmdline`, `exe`, `starttime` e a leitura de `environ`. Registrado em `$GROK_HOME/hooks/sentinel.json`, `~/.claude/settings.json` e `~/.cursor/hooks.json`.
- Cada terminal recebeu um `ORCA_WORKTREE_ID` de teste diferente.

Comandos, dentro do contêiner:

```sh
docker run --rm --network none -e HOME=/h -e GROK_HOME=/g --tmpfs /h:exec --tmpfs /g:exec,size=1g \
  -v "$BIN":/b:ro -v "$SCRIPTS":/s:ro -v "$OUT":/o grok-spike:tmp bash /s/<cenario>.sh
grok -p "say hi"                       # headless
grok --no-alt-screen                   # TUI, dois terminais
grok --no-alt-screen --leader          # TUI, líder compartilhado, dois terminais
grok inspect --json                    # hooks carregados e erros de carga
```

## 1. Processo e cadeia de pais (AC 1)

Cadeia vista de dentro do hook, do hook para cima:

| Rota | Cadeia (`comm`) | Processo do Grok |
| --- | --- | --- |
| `grok -p` | hook ← `sh` ← `node` ← `sh` (supervisor) ← `grok` | o próprio `grok -p` |
| TUI padrão | hook ← `sh` ← `node` ← `sh` (supervisor) ← `grok` | o `grok` daquele terminal |
| `--leader` | hook ← `sh` ← `node` ← `sh` (supervisor) ← `agent-host` (líder) ← `grok` do **primeiro** terminal | nenhum terminal: o líder é de todos |
| `--leader`, depois que o primeiro terminal saiu | hook ← `sh` ← `node` ← `sh` ← `agent-host` (líder) ← pid 1 | nenhum |

| Processo | `comm` | `/proc/<pid>/exe` | `cmdline` | `environ` |
| --- | --- | --- | --- | --- |
| terminal, iniciado como `grok` | `grok` | `$GROK_HOME/bin/agent-host` | `grok` e os argumentos | legível |
| terminal, iniciado como `agent` | `agent` | o mesmo | `agent --no-alt-screen --leader` | legível (não medido no hook) |
| líder | `agent-host` | o mesmo | `$GROK_HOME/bin/agent-host agent leader` | legível |
| host dos hooks | `node` | `~/.grok/runtime/<hash>/node/bin/node` | `…/host-dist/bin/xai-grok-agent-host.cjs --listen unix://…` | legível |

- O `comm` é o nome do link usado para iniciar (`grok` ou `agent`). O destino do `exe` não muda. Ao contrário do `cursor-agent`, `exe` e `environ` são legíveis.
- O nome do arquivo do `exe` neste spike é o que o spike deu à cópia (`agent-host`). O pacote público do Cursor CLI, que faz a troca, grava os binários como `agent-host-…` em `$GROK_HOME/downloads/`. A instalação real pela troca **não foi medida** (exige login).
- **Ambiente no `--leader`**: os hooks do segundo terminal (diretório `/tmp/q`, worktree de teste `term-two`) receberam `ORCA_WORKTREE_ID=term-one`, o do primeiro, e a cadeia passa pelo pid do primeiro. Depois que o primeiro saiu, continuaram com `term-one`. `sessionId` e `cwd` do payload seguem certos.
- **TUI padrão e `-p`**: cada terminal tem o próprio host; o segundo terminal recebeu o próprio worktree de teste.
- `SIGKILL` no terminal: o host ainda roda `SessionEnd` e `Stop` com `reason: "shutdown"`, já sem `grok` entre os pais.
- `features.shared_daemon = true` no `config.toml`: com `XAI_API_KEY` cada janela continuou com o próprio host, como o guia diz. Para uma conta logada o guia diz que as janelas passam a dividir o líder: **não medido**.
- `grok host-server`: é um subcomando experimental, descrito como o serviço de hooks do host por stdio. O host recebe `--grok-host-server`; nenhum processo `host-server` apareceu entre os pais dos hooks. Quem os executa é o `node`.

## 2. Payload e ordem dos relatos (AC 2)

Fixtures em `tests/fixtures/agents/grok/2.0.31/`, com os caminhos do contêiner trocados por `/tmp/…`.

- Todo evento traz `hookEventName` (`snake_case`), `hook_event_name` (`PascalCase`), `sessionId` e `session_id`, `cwd`, `workspaceRoot`, `timestamp`, `permissionMode`.
- `UserPromptSubmit`: `promptId` e `prompt`.
- `Stop` de fim de turno: `promptId`, `reason: "end_turn"`, `lastAssistantMessage`, `stopHookActive`, `backgroundTasks`, `sessionCrons`.
- `Stop` de fim de sessão: `reason: "shutdown"`, **sem** `promptId` e sem texto. Acompanha um `SessionEnd`. A ordem entre os dois varia.
- `StopFailure`: `promptId`, `error`, `errorDetails`, `lastAssistantMessage` (`Turn failed: API error …`). Vem precedido de um `Notification` `agent_error`.
- `StopCancelled` (Ctrl+C): `promptId`, `reason: "user_interrupt"`, `cancelledBy: "user"`, sem `lastAssistantMessage` neste caso. Não há `Stop` para o mesmo turno.
- `transcriptPath` e `transcript_path` aparecem nos eventos de turno (menos no primeiro prompt da sessão). O hook do Claude continua reconhecendo o payload pelas chaves `hookEventName`, `sessionId` e `workspaceRoot`; o comentário de `src/agents/claude.rs` e as fixtures `2.0.25`, que não trazem o campo, ficam desatualizados.
- `sessionId` é um UUID **v4**, não v7. O sufixo pelo fim do id (Sessão AC 20) segue válido; a justificativa do horário no começo não se aplica.

**Subagente** (ordem vista): `SubagentStart` (id da sessão pai, com `subagentType`) → `UserPromptSubmit` do filho (id próprio, com `subagentType`) → `SubagentStop` → `SessionEnd` do filho (com `subagentType`) → `Stop` `end_turn` do pai, sem `subagentType`. O filho não emite `Stop`. Ignorar todo evento com `subagentType` basta; sem o filtro, o `UserPromptSubmit` do filho criaria um cartão que nunca termina.

**Turnos em sequência**:

| Caso | Relatos |
| --- | --- |
| Ctrl+C e outro prompt em seguida | `UserPromptSubmit` A → `StopCancelled` A → `UserPromptSubmit` B → `Stop` B (`sequence-cancel-then-next.json`) |
| Enter durante o turno (fila) | o `UserPromptSubmit` do enfileirado só sai depois do `Stop` do anterior |
| "send now" (Enter duas vezes) durante o turno | `UserPromptSubmit` A → `UserPromptSubmit` B → `Stop` B; **nenhum relato de fim de A**, nem até o fim da sessão (`sequence-send-now.json`) |

O `StopCancelled` chegando depois do próximo `UserPromptSubmit`, que o guia descreve, **não foi reproduzido**. O "send now" mostra que o turno substituído pode não ter fim nenhum: a regra de um `UserPromptSubmit` novo encerrar o anterior é necessária.

## 3. Hooks importados e confiança (AC 3)

| Arquivo | O que rodou |
| --- | --- |
| `~/.claude/settings.json` | `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `Stop`, `StopFailure`, `StopCancelled`, `SubagentStart`, `SubagentStop`, `Notification`, `PreToolUse`, com o payload nativo do Grok. `PermissionRequest` foi registrado e não houve pedido de permissão: não medido |
| `~/.cursor/hooks.json`, `cursor_hook_entries` desligado (padrão) | nada. O Grok mostra `Hooks loaded with 3 errors` na TUI e no `-p`, um erro por entrada do arquivo |
| o mesmo, com `[features] cursor_hook_entries = true` | `sessionStart`, `beforeSubmitPrompt`, `stop`, no formato do Cursor (`cursor_version`, `conversation_id`, `generation_id`, sem `promptId`), com `GROK_HOOK_EVENT` e `GROK_HOOK_NAME` no ambiente |
| `$GROK_HOME/hooks/sentinel.json` | os eventos registrados, com `GROK_HOME` fora de `~/.grok` |

- `GROK_HOOK_EVENT` está presente em todo hook, dos três arquivos. A regra do hook do Cursor (Sessão AC 19) se sustenta.
- **Pasta sem confiança, TUI**: o Grok pergunta antes de tudo. Antes da resposta, nenhum hook rodou; respondendo `n`, o Grok sai e nenhum hook rodou. Os hooks globais também esperam a confiança.
- **Pasta sem confiança, `grok -p`**: os hooks do usuário (os três arquivos) rodaram, com `grok inspect` mostrando `Project trusted: no`.
- O aviso de erros com o Cursor desligado vale para quem tem o `hooks.json` do Cursor antigo que o Sentinel grava: o Grok vai citá-lo em toda sessão. Fica para a T7.

## O que não foi medido

Entram no teste do dono antes da tag:

- **Conta logada**: `features.shared_daemon`, e se alguma configuração remota liga o líder compartilhado sem `--leader`.
- **Instalação real pela troca do Cursor CLI**, com os nomes que ela cria em `$GROK_HOME/bin` e `downloads/`. Até lá, o nome `agent-host` do `exe` é hipótese.
- **`StopCancelled` atrasado**, depois do próximo `UserPromptSubmit`.

Ficam sem medição:

- `grok agent stdio` e `grok agent serve` (chat de um cliente ACP).
- Trabalho em segundo plano que acorda a sessão depois do `Stop`: `backgroundTasks` veio sempre vazio.
- `PermissionRequest` importado do Claude.

## Riscos e pendências registrados

- **Queda do líder**: sem `agent_pid`, o cartão só termina por relato do Grok. O `SIGKILL` no terminal ainda gerou `Stop` e `SessionEnd`; a queda do próprio líder não foi medida. Risco aceito: a sessão pode ficar `Rodando` até o prazo de inatividade.
- O comentário de `src/agents/claude.rs` e as fixtures `2.0.25` dizem que o payload não traz `transcript_path`; o da `2.0.31` traz. Ficam desatualizados até a task de código.

## Decisão

A pergunta 1 do design tem duas respostas. Na rota padrão, o pid e o ambiente são do terminal. Com `--leader` (e, pelo guia, com `features.shared_daemon` numa conta logada), são do primeiro terminal. Por isso o spike voltou ao dono.

Em 01/01/2027 o dono respondeu "Sim, pode seguir" à pergunta "Posso seguir com o Grok na 0.6.0, com essa regra para o modo compartilhado?". A regra:

- rota padrão e `-p`: `agent_pid`, `agent_starttime` e origem normalmente;
- líder compartilhado: sem `agent_pid` e sem origem. O `Abrir` segue a regra do opencode em `src/focus.rs`: procura o worktree do Orca que contém o `cwd` da sessão (o payload o traz certo) e, se não achar, mostra a pasta e o comando para retomar. Nunca usa o pid nem o ambiente do líder.

Marcador: se os argumentos de qualquer ancestral do hook tiverem `agent leader`, há líder compartilhado (sem `agent_pid` e sem origem), qualquer que seja o nome do executável; senão, o processo é o primeiro ancestral cujo `exe` se chama `agent-host` ou começa com `agent-host-` (nome a confirmar numa instalação real)
Decisão: seguir
