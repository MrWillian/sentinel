# Notificador de agentes (MVP) Specification

**Approved**: 2026-11-17 - user: "spec approved, lets do the design step"

## Problem Statement

Quem delega tarefas a sessões do Claude Code volta à janela do agente várias vezes por hora só para aprovar um comando curto, ver se o agente terminou ou ler uma pergunta. Cada troca de janela interrompe o trabalho em andamento e, com várias sessões em paralelo, a pessoa vira o gargalo de aprovação de todas. O Sentinel é um daemon local que recebe os eventos dos hooks do Claude Code e os mostra como notificações nativas do GNOME com botões, devolvendo a decisão ao agente — e, na dúvida, devolvendo o pedido ao fluxo normal do Claude Code.

## Goals

- [ ] Aprovar ou negar um pedido de permissão do Claude Code sem sair da janela atual: ≥ 80% dos pedidos resolvidos pela notificação.
- [ ] Saber, sem olhar o terminal, quando uma sessão terminou o turno ou está esperando resposta.
- [ ] Funcionar com 1 a 4 sessões simultâneas, identificando cada uma na notificação.
- [ ] Nunca travar nem aprovar sozinho: 0 ocorrências de agente travado por falha do Sentinel; nenhuma aprovação sem clique.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Widget ou janela flutuante própria (Tauri) | Passo 3 do roadmap; AD-002 |
| Integração com Cursor, Orca, Codex, Gemini CLI | Passo 4 do roadmap |
| Enviar instruções ou responder perguntas do agente pela notificação | Passo 5; no MVP a resposta é dada no terminal |
| Uso remoto (celular, outra máquina) ou multiusuário | Não-objetivo do PRD; tudo escuta só em localhost |
| macOS e Windows | Não-objetivo do PRD; só Linux GNOME/KDE |
| Socket Unix como transporte | O PRD aceita TCP 127.0.0.1 **ou** socket; o MVP usa só TCP 127.0.0.1 (contrato HTTP do PRD) |
| Telemetria | RNF-04 |
| Avaliar regras allow/deny dentro do Sentinel | O Claude Code já as aplica antes do `PermissionRequest` (AD-001) |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Hook do fluxo de permissão | `PermissionRequest`; regras allow/deny ficam com o Claude Code | Usuário escolheu "PermissionRequest (Recommended)"; AD-001 | y |
| Destino do Sempre permitir | A regra sugerida pelo Claude Code (`permission_suggestions`) é devolvida com destino `userSettings` (`~/.claude/settings.json`) | Usuário escolheu PermissionRequest com essa mecânica; PRD já decidiu configuração do usuário | y |
| Escopo do "desktop app" | MVP do PRD, sem janela | Usuário: "PRD MVP as written (Recommended)"; AD-002 | y |
| RF-17 no Wayland | Foca a janela só no X11; no Wayland entrega o diretório da sessão (clipboard via `wl-copy` se instalado, senão no corpo de uma notificação) | Usuário: "Best-effort RF-17 + RF-18 (Recommended)"; AD-003 | y |
| Idioma | Português em textos de notificação e docs | Usuário: "Portuguese (Recommended)" | y |
| Diálogo do terminal enquanto o hook espera | O Claude Code 2.1.332 mostra o diálogo no terminal em paralelo, com o hook ainda no `sleep`. Responder No encerra o hook com sinal e o comando não roda. O fechamento da notificação do Sentinel nesse caminho não foi visto: o spike trocou o hook do Sentinel por um `sleep` | Observado em 2026-11-28 no spike T2; a versão citada na tarefa era 2.1.326 | y |
| Timeout do hook no settings | `timeout` da entrada do hook = timeout do daemon + 10 s (padrão 130 s) | O padrão documentado do Claude Code para hooks `command` é 600 s; um valor explícito acima do timeout do daemon deixa o daemon decidir primeiro e limita a espera se o daemon travar | n |
| Nome da sessão na notificação | Nome da pasta do `cwd`; se duas sessões ativas têm o mesmo nome, acrescenta os 4 primeiros caracteres do `session_id` | Identifica cada sessão (objetivo 3) sem configuração | n |
| Trecho da última mensagem (RF-11) | Últimos 200 caracteres do campo `last_assistant_message` do evento `Stop`; sem esse campo, do texto da última mensagem `assistant` do JSONL da sessão; sem texto, corpo "Turno encerrado." | Mesmo limite do RF-10; a doc de hooks diz que o JSONL pode estar atrasado no momento do `Stop` e recomenda o campo (descoberto no Design, 2026-11-17) | n |
| Notificações de `Notification` que repetem pedido de permissão | Só notificam os tipos `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog` e `agent_needs_input`; `permission_prompt` e os demais são ignorados. Cada sessão tem uma notificação de status: um novo `Stop`/`Notification` substitui a anterior (`replaces_id`) | Usuário (Design, 2026-11-17): "Replace per session (Recommended)"; `idle_prompt` chega ~60 s após o `Stop` e repetiria o aviso | y |
| Usuário fecha a notificação de permissão sem clicar | Responde `null` na hora (pedido volta ao terminal) | Fechar sem decidir não pode virar allow nem esperar 120 s à toa | n |
| Expiração de sessões | Sessão sem evento há 60 min e sem pedido pendente sai da lista em memória | RF-03 fala em sessões ativas; não há hook de fim de sessão no escopo | n |
| Local de config, token e log | Config e token em `$XDG_CONFIG_HOME/sentinel/` (token `0600`); log em `$XDG_STATE_HOME/sentinel/events.jsonl` | Padrão XDG do desktop Linux | n |
| Rotação do log | Sem rotação no MVP | Uso de um único autor por 2 semanas gera poucos MB | n |
| Versão mínima do Claude Code (RNF-09) | `install` lê `claude --version`; abaixo de 2.1.326 ou formato não reconhecido, avisa e instala mesmo assim | 2.1.326 é a versão testada; bloquear impediria uso em versões compatíveis | n |
| Corte do trecho do Stop | Mostra exatamente os últimos 200 caracteres, sem "…" no início | Lacuna de precisão achada na T7; o corte no início é óbvio pelo contexto | n |
| Formato do sufixo de sessão duplicada | `nome (1234)` com os 4 primeiros caracteres do `session_id` | Lacuna de precisão achada na T10 | n |
| Quebras de linha no assunto | Mantidas como texto; só `&`, `<`, `>` são escapados | Lacuna de precisão achada na T6; "texto puro" = sem markup | n |
| Mensagem de `Notification` longa | Não truncada; sem mensagem, corpo vazio | Lacuna de precisão achada na T7; mensagens do Claude Code são curtas | n |
| Fronteira da expiração | Sessão sai quando ociosa há ≥ 60 min | Lacuna de precisão achada na T10 | n |
| Ações por notificação | Máximo 3 botões (permissão: 3; Stop/Notification: 2) | Mitigação do risco de GNOME do PRD | n |

**Open questions:** none - todas resolvidas ou registradas acima (as linhas `n` são defaults para o usuário corrigir).

---

## User Stories

### P1: Aprovar ou negar pela notificação ⭐ MVP

**User Story**: Como desenvolvedor com sessões do Claude Code rodando, quero aprovar ou negar um pedido de permissão direto na notificação para não trocar de janela.

**Why P1**: É o objetivo central do PRD (cenários 1, 2 e 6).

**Acceptance Criteria**:

1. WHEN o Claude Code dispara o hook `PermissionRequest` THEN o `sentinel hook` SHALL enviar ao daemon `POST /v1/permission` com `session_id`, `cwd`, `hook_event`, `tool` e `input` e esperar a resposta (RF-06).
2. WHEN o daemon recebe um pedido de permissão THEN o daemon SHALL mostrar uma notificação cujo título contém o nome da sessão e cujo corpo contém o nome da ferramenta e o comando (ou caminho do arquivo) truncado em 200 caracteres, com os botões "Aprovar", "Negar" e "Sempre permitir" (RF-10).
3. WHEN o comando tem mais de 200 caracteres THEN a notificação SHALL mostrar os primeiros 199 caracteres seguidos de "…" (RF-10).
4. WHEN o usuário clica "Aprovar" THEN o daemon SHALL responder `{ "decision": "allow" }` e o hook SHALL imprimir a saída de `PermissionRequest` com comportamento `allow` (RF-14).
5. WHEN o usuário clica "Negar" THEN o daemon SHALL responder `{ "decision": "deny", "reason": "Negado pelo usuário na notificação" }` e o hook SHALL imprimir a saída de `PermissionRequest` com comportamento `deny` e essa mensagem (RF-14).
6. IF nenhuma ação chega em 120 s (valor de `timeout_secs` na config) THEN o daemon SHALL responder `{ "decision": null }`, fechar a notificação e o hook SHALL sair com código 0 sem imprimir decisão (RF-16).
7. IF o daemon não está rodando, recusa a conexão, responde erro HTTP ou JSON inválido THEN o hook SHALL sair com código 0 sem imprimir decisão em até 1 s após a falha (RF-08, RNF-01).
8. IF o envio da notificação via D-Bus falha THEN o daemon SHALL responder `{ "decision": null }` imediatamente (RNF-01).
9. IF o usuário fecha a notificação de permissão sem clicar em botão THEN o daemon SHALL responder `{ "decision": null }` imediatamente.
10. The Sentinel SHALL nunca produzir `allow` sem um clique em "Aprovar" ou "Sempre permitir" para aquele pedido (RNF-01).
11. WHEN um pedido de permissão chega ao daemon THEN a notificação SHALL aparecer em até 500 ms (RNF-02).

**Independent Test**: Com daemon rodando e um notificador falso, enviar um JSON de `PermissionRequest` ao `sentinel hook`, acionar "Negar" e ver no stdout a decisão `deny` com o motivo; repetir sem daemon e ver saída vazia com código 0.

---

### P1: Saber quando o agente terminou ou está esperando ⭐ MVP

**User Story**: Como desenvolvedor em outra janela, quero ser avisado quando uma sessão termina o turno ou faz uma pergunta, para não ficar olhando o terminal.

**Why P1**: Objetivo 2 do PRD (cenários 4 e 5).

**Acceptance Criteria**:

1. WHEN o Claude Code dispara o hook `Stop` ou `Notification` THEN o `sentinel hook` SHALL enviar `POST /v1/event` e sair com código 0 em até 100 ms, sem esperar a notificação (RF-07, RNF-02).
2. WHEN o daemon recebe `POST /v1/event` THEN o daemon SHALL responder `202` antes de montar a notificação (RF-07).
3. WHEN o daemon recebe um evento `Stop` THEN o daemon SHALL mostrar uma notificação com o nome da sessão, os últimos 200 caracteres de `last_assistant_message` (ou, sem esse campo, da última mensagem `assistant` do JSONL da sessão) e os botões "Abrir sessão" e "Dispensar" (RF-11).
4. IF o evento não traz `last_assistant_message` e o JSONL da sessão não existe, não é legível ou não tem mensagem `assistant` com texto THEN a notificação de `Stop` SHALL usar o corpo "Turno encerrado." (RF-11).
5. WHEN o daemon recebe um evento `Notification` com `notification_type` `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog` ou `agent_needs_input` THEN o daemon SHALL mostrar uma notificação com o nome da sessão, a mensagem do evento e os botões "Abrir sessão" e "Dispensar" (RF-12).
6. WHEN o daemon recebe um evento `Notification` de qualquer outro `notification_type` (incluindo `permission_prompt`) THEN o daemon SHALL não mostrar notificação para ele.
7. WHEN uma sessão já tem uma notificação de status (`Stop`/`Notification`) visível e chega outro evento de status da mesma sessão THEN o daemon SHALL substituir essa notificação em vez de criar uma nova.
8. WHEN o usuário clica "Dispensar" THEN o daemon SHALL fechar a notificação sem outro efeito.
9. IF o daemon não está rodando THEN o hook de `Stop`/`Notification` SHALL sair com código 0 sem saída em até 100 ms (RF-08).

**Independent Test**: Enviar um evento `Stop` com `transcript_path` apontando para um JSONL de fixture e conferir no notificador falso o corpo com o fim da última mensagem e os dois botões.

---

### P1: Instalação reversível ⭐ MVP

**User Story**: Como desenvolvedor que já tem outros hooks no `~/.claude/settings.json`, quero instalar e remover o Sentinel com um comando sem perder minha configuração.

**Why P1**: Sem instalação o MVP não é usado; o settings do autor já tem hooks de terceiros (rtk, Orca).

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel install` THEN o instalador SHALL gravar uma cópia do `~/.claude/settings.json` atual em `~/.claude/settings.json.sentinel-bak-<AAAAMMDD-HHMMSS>` antes de alterá-lo (RF-05).
2. WHEN o usuário roda `sentinel install` THEN o instalador SHALL adicionar entradas de hook para `PermissionRequest`, `Notification` e `Stop` que chamam `sentinel hook`, mantendo todas as outras chaves e entradas de hook existentes com o mesmo conteúdo (RF-05).
3. WHEN o instalador grava a entrada de `PermissionRequest` THEN ela SHALL ter `timeout` igual a `timeout_secs` + 10 (RF-16).
4. WHEN o usuário roda `sentinel install` duas vezes THEN o settings SHALL conter exatamente uma entrada do Sentinel por evento.
5. WHEN o usuário roda `sentinel install` THEN o instalador SHALL gerar um token aleatório de 32 bytes num arquivo com permissão `0600` se ele ainda não existe (RNF-03).
6. IF o `~/.claude/settings.json` existente não é JSON válido THEN o instalador SHALL sair com código diferente de 0, mensagem de erro e sem alterar o arquivo.
7. IF o `~/.claude/settings.json` não existe THEN o instalador SHALL criá-lo contendo só as entradas do Sentinel.
8. WHEN o usuário roda `sentinel uninstall` THEN o instalador SHALL remover só as entradas de hook cujo comando é o `sentinel hook` (RF-09).
9. WHEN `sentinel uninstall` roda após `sentinel install` THEN o settings SHALL ficar igual (comparação de JSON) ao de antes do install, exceto regras adicionadas por "Sempre permitir" (RNF-08).
10. WHEN o usuário roda `sentinel install` THEN o instalador SHALL ler `claude --version` e, IF a versão é menor que 2.1.326 ou não reconhecida THEN SHALL imprimir um aviso de compatibilidade e continuar (RNF-09).
11. The Sentinel SHALL ser distribuído como um único binário sem dependência de runtime além das bibliotecas do sistema presentes num desktop GNOME/KDE (RNF-07).

**Independent Test**: Rodar `install` e `uninstall` com `HOME` apontando para uma pasta temporária com cópia do settings real; comparar o JSON final com o original.

---

### P1: Daemon local seguro com várias sessões ⭐ MVP

**User Story**: Como único usuário da máquina, quero que só os meus hooks consigam falar com o daemon e que cada sessão tenha sua notificação.

**Why P1**: Risco Alto do PRD (outro processo aprovando comandos) e objetivo 3.

**Acceptance Criteria**:

1. The daemon SHALL escutar apenas em `127.0.0.1` na porta da config (padrão `7777`) (RF-01, RNF-03).
2. IF uma requisição chega sem `Authorization: Bearer <token>` válido THEN o daemon SHALL responder `401` sem alterar estado nem mostrar notificação (RNF-03).
3. IF a porta está ocupada ao iniciar THEN o daemon SHALL sair com código diferente de 0 e mensagem que nomeia a porta (RNF-01).
4. WHEN chegam eventos de sessões diferentes THEN o daemon SHALL manter cada sessão em memória com `session_id`, `cwd`, nome do projeto, último evento e pedidos pendentes (RF-03).
5. WHEN há pedidos pendentes de sessões diferentes ao mesmo tempo THEN o daemon SHALL mostrar uma notificação separada por pedido e entregar cada decisão só ao hook do seu pedido (RF-13).
6. WHEN um pedido é resolvido por qualquer caminho (clique, timeout, hook desconectado, erro) THEN o daemon SHALL fechar a notificação daquele pedido (RF-13).
7. IF o hook que espera um pedido desconecta antes da decisão THEN o daemon SHALL remover o pedido da fila e fechar a notificação.
8. IF uma segunda ação chega para um pedido já resolvido THEN o daemon SHALL ignorá-la.
9. The daemon SHALL não enviar nenhum dado para fora da máquina (RNF-04).
10. WHILE o daemon está ocioso sem pedidos pendentes the daemon SHALL usar no máximo 30 MB de RSS (RNF-06).
11. WHEN `GET /v1/health` é chamado com token válido THEN o daemon SHALL responder `200`.

**Independent Test**: Duas chamadas simultâneas a `/v1/permission` com `session_id` diferentes; acionar "Aprovar" numa e "Negar" na outra no notificador falso; cada hook recebe a sua.

---

### P2: Sempre permitir

**User Story**: Como desenvolvedor que aprova `npm run test` todo dia, quero aprovar uma vez e não ser mais perguntado.

**Why P2**: Reduz ruído (risco Médio do PRD), mas o fluxo aprovar/negar funciona sem ele.

**Acceptance Criteria**:

1. WHEN o usuário clica "Sempre permitir" e o pedido trouxe `permission_suggestions` THEN o hook SHALL imprimir a saída de `PermissionRequest` com comportamento `allow` e as regras sugeridas com destino `userSettings` (RF-15).
2. WHEN o usuário clica "Sempre permitir" THEN o daemon SHALL responder `{ "decision": "allow", "remember": "<regra>" }` com a regra devolvida (RF-15).
3. IF o pedido não trouxe `permission_suggestions` THEN a notificação SHALL mostrar só os botões "Aprovar" e "Negar".
4. IF as `permission_suggestions` não têm nenhuma entrada `type: "addRules"` com `behavior: "allow"` THEN a notificação SHALL mostrar só os botões "Aprovar" e "Negar" (RF-19; achado do Verifier, 2026-11-17).

**Independent Test**: Fixture de `PermissionRequest` com sugestão `Bash(npm run test:*)`; acionar "Sempre permitir" e conferir a saída do hook.

---

### P2: Log de eventos

**User Story**: Como autor medindo o MVP, quero um log local de eventos e decisões para calcular as métricas do PRD.

**Why P2**: As métricas de sucesso vêm do log, mas o uso não depende dele.

**Acceptance Criteria**:

1. WHEN o daemon recebe um evento ou resolve um pedido THEN o daemon SHALL acrescentar uma linha JSON em `events.jsonl` com `ts`, `session_id`, `event`, `tool`, `decision`, `source` (`notification`, `timeout`, `closed`, `disconnect`, `error`) e `latency_ms` (RF-04).
2. The log SHALL não conter conteúdo de arquivos: para ferramentas de escrita/edição só o caminho do arquivo é gravado (RF-04).
3. IF a escrita no log falha THEN o daemon SHALL seguir atendendo pedidos normalmente.

**Independent Test**: Resolver um pedido de `Write` com conteúdo e conferir que a linha do log tem o caminho e não tem o conteúdo.

---

### P2: Daemon como serviço do usuário

**User Story**: Como usuário, quero que o daemon suba com a minha sessão sem eu lembrar de iniciá-lo.

**Why P2**: Conveniência; o hook já cai no fluxo normal quando o daemon não roda.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel install` THEN o instalador SHALL criar `~/.config/systemd/user/sentinel.service` executando `sentinel daemon` e habilitá-lo (RF-02).
2. WHEN o usuário roda `sentinel daemon` THEN o daemon SHALL iniciar em primeiro plano e parar com SIGINT/SIGTERM respondendo `{ "decision": null }` aos pedidos pendentes (RF-02).
3. WHEN o usuário roda `sentinel uninstall` THEN o instalador SHALL desabilitar e remover a unit `sentinel.service`.

**Independent Test**: Com um pedido pendente, enviar SIGTERM ao daemon e ver o hook sair sem decisão.

---

### P3: Comando status

**User Story**: Como usuário, quero ver no terminal as sessões ativas e os pedidos pendentes.

**Why P3**: Diagnóstico; não é necessário para o fluxo principal.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel status` THEN o comando SHALL listar cada sessão ativa com nome, diretório, último evento e número de pedidos pendentes, e cada pedido pendente com ferramenta e comando truncado em 200 caracteres (RF-18).
2. IF o daemon não está rodando THEN `sentinel status` SHALL imprimir "daemon parado" e sair com código 1.

**Independent Test**: Com um pedido pendente, `sentinel status` mostra a sessão e o pedido.

---

### P3: Abrir sessão

**User Story**: Como usuário que recebeu "agente terminou", quero ir direto à janela da sessão.

**Why P3**: Prioridade Baixa no PRD; best-effort (AD-003).

**Acceptance Criteria**:

1. WHERE a sessão de desktop é X11 e a janela do terminal/IDE da sessão é identificável pela árvore de processos WHEN o usuário clica "Abrir sessão" THEN o daemon SHALL ativar essa janela (RF-17).
2. IF a janela não é identificável ou a sessão é Wayland WHEN o usuário clica "Abrir sessão" THEN o daemon SHALL copiar o diretório da sessão para o clipboard quando `wl-copy`/`xclip` existe e mostrar uma notificação "Diretório copiado: <dir>", senão mostrar uma notificação com o texto "Sessão em <dir>" (RF-17, AD-003).

**Independent Test**: Sem `DISPLAY` X11, clicar "Abrir sessão" no notificador falso gera a notificação com o diretório.

---

## Edge Cases

- IF o JSON recebido pelo `sentinel hook` no stdin é inválido THEN o hook SHALL sair com código 0 sem decisão.
- IF o arquivo de token não existe ou não é legível THEN o hook SHALL sair com código 0 sem decisão.
- IF o daemon reinicia com pedidos pendentes THEN os hooks em espera SHALL sair com código 0 sem decisão.
- WHEN duas sessões ativas têm o mesmo nome de pasta THEN as notificações SHALL acrescentar os 4 primeiros caracteres do `session_id` ao nome.
- WHEN o comando contém quebras de linha ou marcação THEN a notificação SHALL mostrá-lo como texto puro, sem interpretar markup.

### Edge cases added after verification (2026-11-17)

**Acceptance Criteria**:

1. IF o `~/.claude/settings.json` tem `hooks` que não é objeto (ex.: `null`) ou um evento cujo valor não é lista THEN `sentinel install` SHALL sair com código diferente de 0, mensagem de erro e sem alterar o `settings.json` (RF-20).
2. WHEN o servidor de notificações demora ou não responde ao `Notify` THEN o daemon SHALL responder `{ "decision": null }` em até `timeout_secs` + 1 s contados da chegada do pedido (RF-21).
3. WHEN o daemon recebe SIGTERM enquanto um `Notify` está pendente THEN o daemon SHALL responder `{ "decision": null }` a esse pedido e sair em até 1 s (RF-22).

### Implicit-requirement dimensions

| Dimension | Cobertura |
| --------- | --------- |
| Input validation & bounds | Truncamento 200 caracteres; JSON inválido no hook → sem decisão; markup escapado |
| Failure / partial-failure states | Daemon parado, porta ocupada, D-Bus falha, timeout, notificação fechada → `null` |
| Idempotency / retry / duplicate handling | `install` repetido não duplica; ação duplicada ignorada |
| Auth boundaries & rate limits | Token Bearer obrigatório, arquivo `0600`; rate limit N/A because só escuta em localhost para um usuário com token |
| Concurrency / ordering | Pedidos simultâneos de várias sessões, cada decisão vai ao seu hook |
| Data lifecycle / expiry | Sessões expiram após 60 min sem evento; log sem rotação (assumption) |
| Observability | Log JSONL com fonte da decisão e latência (P2) |
| External-dependency failure | D-Bus/servidor de notificação ausente → `null`; JSONL da sessão ilegível → corpo padrão |
| State-transition integrity | Pedido: pendente → resolvido (uma vez só); notificação fecha ao resolver |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| RF-01 | P1: Daemon local seguro | - | Pending |
| RF-02 | P2: Daemon como serviço | - | Pending |
| RF-03 | P1: Daemon local seguro | - | Pending |
| RF-04 | P2: Log de eventos | - | Pending |
| RF-05 | P1: Instalação reversível | - | Pending |
| RF-06 | P1: Aprovar ou negar | - | Pending |
| RF-07 | P1: Agente terminou/esperando | - | Pending |
| RF-08 | P1: Aprovar ou negar | - | Pending |
| RF-09 | P1: Instalação reversível | - | Pending |
| RF-10 | P1: Aprovar ou negar | - | Pending |
| RF-11 | P1: Agente terminou/esperando | - | Pending |
| RF-12 | P1: Agente terminou/esperando | - | Pending |
| RF-13 | P1: Daemon local seguro | - | Pending |
| RF-14 | P1: Aprovar ou negar | - | Pending |
| RF-15 | P2: Sempre permitir | - | Pending |
| RF-16 | P1: Aprovar ou negar | - | Pending |
| RF-17 | P3: Abrir sessão | - | Pending |
| RF-18 | P3: Comando status | - | Pending |
| RNF-01 | P1: Aprovar ou negar | - | Pending |
| RNF-02 | P1: Aprovar ou negar / Agente terminou | - | Pending |
| RNF-03 | P1: Daemon local seguro | - | Pending |
| RNF-04 | P1: Daemon local seguro | - | Pending |
| RNF-05 | Todas (notificações freedesktop com ações; GNOME e KDE, X11 e Wayland) | - | Pending |
| RNF-06 | P1: Daemon local seguro | - | Pending |
| RNF-07 | P1: Instalação reversível | - | Pending |
| RNF-08 | P1: Instalação reversível | - | Pending |
| RNF-09 | P1: Instalação reversível | - | Pending |
| RF-19 | P2: Sempre permitir | - | Pending |
| RF-20 | Edge cases (pós-verificação) | - | Pending |
| RF-21 | Edge cases (pós-verificação) | - | Pending |
| RF-22 | Edge cases (pós-verificação) | - | Pending |

**Coverage:** 31 total, 0 mapped to tasks (Tasks ainda não criadas).

---

## Differences from the source

O PRD é texto (sem capturas). Desvios aprovados:

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| Hook `PreToolUse` recebe toda chamada; o app pula as cobertas por regras (RF-06) | Hook `PermissionRequest`; o Claude Code aplica as regras antes | y - AD-001 |
| O app grava a regra do Sempre permitir no settings (RF-15) | O app devolve a regra sugerida pelo Claude Code com destino `userSettings`, e o Claude Code a grava | y - AD-001 |
| "Abrir sessão traz para frente a janela" (RF-17) | No Wayland, entrega o diretório da sessão (clipboard ou notificação) | y - AD-003 |
| Daemon em 127.0.0.1 **ou** socket Unix (RF-01) | Só 127.0.0.1 | n - default técnico (Out of Scope) |

## Sources

- `docs/PRD Notificador de agentes (MVP).pdf` (2026-11-16) - requisitos RF-01…RF-18, RNF-01…RNF-09, cenários, contratos de endpoint e métricas.
- Ambiente do autor verificado em 2026-11-16 - Claude Code 2.1.326 com hook `PermissionRequest`; GNOME 46 Wayland com capability `actions`.

---

## Success Criteria

- [ ] ≥ 80% dos pedidos de permissão resolvidos pela notificação (log: `source = notification`).
- [ ] Mediana do tempo entre pedido e decisão ≤ 10 s (log: `latency_ms`).
- [ ] ≤ 10% dos pedidos caem no timeout (log: `source = timeout`).
- [ ] 0 ocorrências de agente travado por falha do Sentinel (log + relato de uso).
- [ ] Redução clara de trocas de janela após 2 semanas (diário de uso do autor).
