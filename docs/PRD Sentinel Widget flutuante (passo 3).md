# PRD: Sentinel Widget flutuante (passo 3)

Nov 18, 2026 · @will-code

## Resumo

O widget é uma janela pequena e sempre visível que mostra todas as sessões do Claude Code e os pedidos pendentes. Ele é um novo cliente da API do `sentinel daemon`, e não uma segunda forma de decidir permissões.

**Ponto de partida (as-built, branch `feat/notificador-mvp` @ `4104bcc`).** O MVP entregou um binário Rust `sentinel` com os subcomandos `daemon`, `hook`, `install`, `uninstall` e `status`. Ele não tem janela própria. Os pedidos chegam pelo hook `PermissionRequest` e aparecem como notificações freedesktop com Aprovar, Negar e Sempre permitir. A API HTTP escuta só em `127.0.0.1:7777`, com token Bearer.

**Por que o widget agora.** As notificações resolvem um pedido de cada vez, mas não dão uma visão de conjunto. Com várias sessões, não há lugar que mostre qual está esperando você, qual terminou e qual está com um pedido aberto. O risco de o GNOME esconder botões em notificações também continua aberto, porque o spike T2 não foi feito.

**Fonte de verdade.** Este PRD parte do código e das decisões AD-001 a AD-005 em `.specs/STATE.md`, não do PRD original do MVP. Onde os dois divergem, valem o código e as ADs.

**Fora deste PRD:** outras ferramentas (Cursor, Orca, Codex, Gemini; passo 4) e enviar instruções ao agente (passo 5).

## Decisões herdadas

O widget herda AD-001 a AD-005 e o contrato do daemon sem reabri-los; cada linha abaixo diz o que isso obriga no widget.

| Decisão as-built | O que obriga no widget |
| --- | --- |
| **AD-001:** hook `PermissionRequest`; o Claude Code aplica allow/deny antes do Sentinel | A lista de pendentes mostra só o que o Claude Code perguntaria. Chamadas cobertas por regras nunca aparecem. Sem motor de regras local. |
| **AD-001 / RF-19:** Sempre permitir devolve as `permission_suggestions` (`addRules` + `allow`) com destino `userSettings`; o botão some sem sugestão | O widget usa o mesmo contrato e esconde o botão nos mesmos casos. Nunca monta uma regra própria. |
| **AD-002:** MVP sem janela | Este PRD é o passo 3 que AD-002 adiou. |
| **AD-003:** Abrir sessão foca a janela só no X11; no Wayland copia o diretório | Mesmo limite no widget, salvo nova abordagem decidida aqui. |
| **AD-004:** um binário Rust, um crate, CLI com clap, sem frontend | Falta decidir como o widget convive com esse binário (ver Decisões de produto). |
| **AD-005:** build, lint e testes em Docker (`dev/cargo`) | A toolchain da UI precisa caber na imagem de build, e o binário precisa rodar no host. |
| **RNF-01:** nunca `allow` sem clique; qualquer falha vira `decision: null` | Toda ação do widget passa pelo mesmo `State::resolve`. Widget caído nunca trava nem aprova pedido. |
| **RNF-03:** só loopback, token em arquivo `0600` | O widget lê o mesmo token e fala HTTP com o daemon como o hook. |
| **Tipos de `Notification`:** só `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog`, `agent_needs_input`; uma notificação de status por sessão | O estado "esperando você" no widget vem desses tipos. `permission_prompt` continua ignorado. |
| **RF-19 a RF-22:** botão Sempre permitir só com sugestão; hooks malformados; timeout contado da chegada; SIGTERM durante `Notify` lento | Valem também quando a decisão vem do widget. |

**Consequência para o mockup anterior.** O mockup mostrava a atividade ao vivo da sessão (ex.: `Edit · README.md`), contando com o `PreToolUse`. Com AD-001 o daemon não recebe essas chamadas, então essa linha depende de uma decisão nova (D-4).

## Objetivos e métricas

O widget dá certo se, em duas semanas de uso real, a pessoa souber o estado de todas as sessões olhando um só lugar e resolver por ele a maior parte dos pedidos.

**Objetivos**

- Ver em um só lugar, sem trocar de janela, todas as sessões ativas e o estado de cada uma.
- Aprovar, negar ou sempre permitir um pedido pelo widget, com as mesmas garantias da notificação.
- Ler o trecho final da última resposta de uma sessão sem abrir o terminal.
- Ocupar pouco espaço: um modo recolhido que mostra só contagens.
- Nunca piorar o MVP: com o widget fechado ou travado, tudo funciona como hoje.

**Não objetivos**

- Responder ou dar instruções ao agente (passo 5).
- Cursor, Orca, Codex, Gemini (passo 4).
- Histórico completo da conversa da sessão; o widget mostra só um trecho.
- Aprovar por atalho global sem ver o pedido.
- macOS, Windows e uso remoto.

**Métricas** (do `events.jsonl`, com `source = widget` novo)

| Métrica | Meta | Como medir |
| --- | --- | --- |
| Pedidos resolvidos pelo widget ou pela notificação | ≥ 85% | `source` em `widget` ou `notification` |
| Mediana entre o pedido e a decisão | ≤ 8 s | `latency_ms` |
| Pedidos no timeout | ≤ 5% | `source = timeout` |
| Agente travado ou aprovado sem clique por causa do widget | 0 | Log + relato de uso |
| Memória do widget aberto | ≤ 80 MB RSS | Medição manual |

## Decisões de produto (a confirmar)

Oito decisões definem o escopo do widget. Cada uma tem uma recomendação, mas nenhuma está confirmada. Os requisitos abaixo assumem as recomendações e mudam se uma for trocada. As confirmadas viram AD-006 em diante no `.specs/STATE.md`.

| ID | Decisão | Opções | Recomendação |
| --- | --- | --- | --- |
| D-1 | Widget e notificações | (a) widget substitui as notificações; (b) os dois sempre; (c) notificações só quando nenhum widget está conectado | **(c).** Sem pedido duplicado na tela, e as notificações seguem como rede de segurança se o widget cair. |
| D-2 | Stack da UI | (a) Tauri 2 (webview); (b) GTK4 + libadwaita via `gtk4-rs`; (c) egui ou iced | **(b).** Bibliotecas já presentes no GNOME, sem webview, menos memória e visual nativo. O Tauri exige `webkit2gtk-4.1` no host, o que pesa contra o RNF-07. |
| D-3 | Onde mora o código | (a) subcomando `sentinel widget` no mesmo binário; (b) binário `sentinel-widget` num workspace Cargo | **(b).** O `sentinel hook` não carrega GTK, então o RNF-02 (hook ≤ 100 ms) fica protegido. AD-004 passa de um crate para um workspace com dois binários. |
| D-4 | Sempre no topo no GNOME Wayland | (a) rodar via XWayland e pedir `_NET_WM_STATE_ABOVE`; (b) extensão do GNOME Shell; (c) o usuário marca "Sempre no topo" (Alt+Espaço) | **Spike antes de decidir.** Padrão (a), com (c) como alternativa documentada. (b) fica para depois. |
| D-5 | Estado "rodando" e atividade | (a) só os estados que o daemon já conhece; (b) mais o hook não bloqueante `UserPromptSubmit` para marcar "rodando"; (c) mais `PostToolUse` para mostrar a última ferramenta | **(b).** Sabe quando a sessão voltou a trabalhar sem tocar no fluxo de permissão (AD-001). (c) aumenta tráfego e log; fica para depois. |
| D-6 | Atualização da lista | (a) polling de `GET /v1/sessions` a cada 1 s; (b) stream SSE `GET /v1/stream` | **(b).** Atualiza na hora e diz ao daemon se há widget conectado, o que D-1 (c) precisa. |
| D-7 | Teclado | (a) atalho global aprova o primeiro pendente; (b) Enter/Esc só com o widget focado, e o atalho global só mostra/esconde o widget | **(b).** Aprovar sem ver o pedido enfraquece o RNF-01. |
| D-8 | Início do widget | (a) manual; (b) autostart `.desktop` criado por `sentinel install` | **(b)**, com `sentinel uninstall` removendo o arquivo. |

**Mantido de AD-003:** Abrir sessão no Wayland continua copiando o diretório. Focar a janela de outro processo no GNOME 46 exigiria uma extensão do Shell, que fica fora deste PRD.

## Requisitos funcionais

São 24 requisitos: os RW são do widget, e os RD são mudanças no daemon que o widget exige. A coluna Depende mostra qual decisão de produto muda o requisito.

| ID | Requisito | Prioridade | Depende |
| --- | --- | --- | --- |
| **Lista de sessões** |  |  |  |
| RW-01 | O widget lista todas as sessões ativas do daemon com nome (mesma regra de `display_name`, inclusive o sufixo `nome (1234)`), estado e tempo no estado. | Alta |  |
| RW-02 | Estados: Pede permissão (há pedido pendente), Esperando você (último evento é um dos 4 tipos de `Notification` aceitos), Rodando (último evento é `UserPromptSubmit` ou uma decisão), Terminou (último evento é `Stop`). | Alta | D-5 |
| RW-03 | Ordem: Pede permissão, Esperando você, Rodando, Terminou; dentro de cada grupo, o mais antigo primeiro. | Média |  |
| RW-04 | A lista se atualiza em até 500 ms após o evento chegar ao daemon. | Alta | D-6 |
| RW-05 | Sessões expiradas pelo daemon (TTL de 60 min) somem do widget. | Baixa |  |
| **Pedidos de permissão** |  |  |  |
| RW-06 | Cada pedido pendente mostra ferramenta e assunto com a mesma regra do `render::subject` (comando, caminho, url ou padrão), truncado em 200 caracteres. | Alta |  |
| RW-07 | Botões Aprovar, Negar e Sempre permitir. Sempre permitir só aparece quando o pedido tem sugestão `addRules` com `allow` (RF-19). | Alta |  |
| RW-08 | Um clique envia a decisão ao daemon, que resolve o pedido pelo mesmo caminho da notificação. O hook recebe a mesma saída que receberia pela notificação. | Alta |  |
| RW-09 | Quando o pedido é resolvido por qualquer caminho (notificação, timeout, terminal, desconexão), ele sai do widget em até 500 ms. | Alta |  |
| RW-10 | Clique num pedido já resolvido não tem efeito; o widget mostra "Já resolvido" por 2 s. | Média |  |
| RW-11 | O pedido mostra um contador regressivo até o timeout (`timeout_secs`, contado da chegada; RF-21). | Baixa |  |
| **Detalhe da sessão** |  |  |  |
| RW-12 | Clicar numa sessão expande o trecho final da última resposta (mesma regra do RF-11: 200 caracteres de `last_assistant_message`, JSONL como fallback, senão "Turno encerrado.") ou a mensagem do evento `Notification`. | Alta |  |
| RW-13 | Botão Abrir sessão com o comportamento do AD-003. | Média |  |
| RW-14 | Botão Dispensar tira a sessão do estado Terminou ou Esperando você e fecha a notificação de status dela, se houver. | Baixa |  |
| **Janela** |  |  |  |
| RW-15 | Janela sem decoração, cerca de 310 px de largura, arrastável, sempre no topo quando o ambiente permitir. | Alta | D-4 |
| RW-16 | Modo recolhido: uma pílula com "N pendentes · M rodando", que expande com um clique. | Média |  |
| RW-17 | Posição e modo (aberto ou recolhido) persistem entre execuções. | Baixa |  |
| RW-18 | Com o widget focado, Enter aprova e Esc nega o pedido selecionado; setas mudam a seleção. Nenhum atalho global decide pedidos. | Média | D-7 |
| RW-19 | Daemon parado ou token inválido: o widget mostra "Daemon parado" e tenta reconectar a cada 2 s. | Alta |  |
| **Daemon (mudanças)** |  |  |  |
| RD-01 | `GET /v1/sessions` ganha, por pedido: `id`, `created_at`, `can_always`; por sessão: `state`, `state_since`, `snippet`. Os campos atuais seguem iguais (`sentinel status` não muda). | Alta |  |
| RD-02 | `POST /v1/requests/{id}/decision` com `approve`, `deny` ou `always`. Resolve via `State::resolve` e registra `source = widget` no log. Pedido inexistente ou já resolvido: `409`. | Alta |  |
| RD-03 | `GET /v1/stream` (SSE) envia o snapshot inicial e depois cada mudança de sessão ou pedido. | Alta | D-6 |
| RD-04 | Com pelo menos um cliente no stream, pedidos novos não geram notificação. Se o último cliente cair, o daemon mostra notificação para os pedidos ainda pendentes. | Alta | D-1 |
| RD-05 | `sentinel install` passa a registrar o hook `UserPromptSubmit` (não bloqueante, via `POST /v1/event`), e `uninstall` o remove. | Média | D-5 |

## Requisitos não funcionais

O RNF-01 do MVP continua mandando: o widget pode cair, travar ou ser fechado, mas isso nunca vira `allow` nem deixa um agente esperando.

| ID | Categoria | Requisito |
| --- | --- | --- |
| RNW-01 | Segurança da decisão | O widget não decide nada sozinho: só envia a ação de um clique ou tecla do usuário sobre um pedido visível. Timeout, fechamento e queda do widget não geram `allow`. |
| RNW-02 | Independência | Com o widget fechado ou travado, hook e daemon funcionam exatamente como no MVP. Os testes de integração atuais continuam passando sem mudança. |
| RNW-03 | Latência | Do evento no daemon até a tela do widget: ≤ 500 ms. Do clique até a resposta ao hook: ≤ 200 ms. |
| RNW-04 | Hook | O `sentinel hook` segue ≤ 100 ms para eventos não bloqueantes e não carrega bibliotecas de UI. |
| RNW-05 | Auth | O widget lê o token em `$XDG_CONFIG_HOME/sentinel/` e manda `Authorization: Bearer` em toda chamada, inclusive no stream. Nada escuta fora de `127.0.0.1`. |
| RNW-06 | Consumo | Widget aberto: ≤ 80 MB de RSS e CPU perto de 0% sem eventos. Daemon ocioso continua ≤ 30 MB. |
| RNW-07 | Plataforma | GNOME 46 Wayland é o alvo testado. KDE e X11 seguem a spec freedesktop e ficam como teste manual não executado, como no MVP. |
| RNW-08 | Build | O widget compila no container de `dev/cargo` (AD-005), com as bibliotecas de UI na imagem. O binário roda no host sem instalar nada além do que um desktop GNOME tem. |
| RNW-09 | Testabilidade | O que o widget mostra (estado, ordem, textos, botões) sai de funções puras testadas sem display, como o `render.rs` do MVP. A UI real fica em teste manual. |
| RNW-10 | Idioma | Textos em português, com os mesmos rótulos do MVP: Aprovar, Negar, Sempre permitir, Abrir sessão, Dispensar. |
| RNW-11 | Privacidade | Sem telemetria. O widget não grava trechos de mensagens em disco; só posição e modo da janela. |

## Arquitetura e API

O widget recebe o estado do daemon por um stream e devolve cliques por um endpoint novo. Hook, timeout e `State::resolve` continuam como no MVP.

```mermaid
flowchart LR
  CC[Claude Code] --> H[sentinel hook]
  H --> D[daemon]
  D --> W[widget]
  D -. sem cliente no stream .-> N[notificação]
```

A linha tracejada é o caminho do MVP, que só entra quando nenhum widget está conectado (D-1, RD-04). O primeiro clique, venha da notificação ou do widget, decide o pedido.

**Endpoints** (todos com `Authorization: Bearer <token>`)

| Rota | Situação | Uso |
| --- | --- | --- |
| `GET /v1/health` | Existe | Widget checa o daemon antes de conectar |
| `GET /v1/sessions` | Existe, ganha campos (RD-01) | Snapshot para `status` e para o widget reconectar |
| `GET /v1/stream` | Novo (RD-03) | SSE: `snapshot` ao conectar, depois `session` e `request` a cada mudança |
| `POST /v1/requests/{id}/decision` | Novo (RD-02) | `{"action": "approve" \| "deny" \| "always"}`; `200` ou `409` |
| `POST /v1/permission`, `POST /v1/event` | Existem, sem mudança | Hook; `/v1/event` passa a aceitar `UserPromptSubmit` (RD-05) |

Exemplo de `request` no stream:

```json
{
  "type": "request",
  "id": "r-41",
  "session_id": "abc123",
  "tool": "Bash",
  "subject": "rm -rf build/",
  "created_at": "2026-11-18T14:02:11Z",
  "can_always": true,
  "status": "pending"
}
```

**Organização do código (D-3):** workspace Cargo com o crate atual (`sentinel`) e um novo `sentinel-widget`. O widget reaproveita `protocol.rs` e `config.rs` (token e porta) do crate atual, como biblioteca.

## Riscos e questões em aberto

O maior risco é investir no visual antes de saber se a janela consegue ficar no topo no GNOME Wayland. Por isso o spike de D-4 vem antes de qualquer tela.

**Riscos**

| Risco | Impacto | Mitigação |
| --- | --- | --- |
| Mutter não mantém a janela no topo, nem via XWayland | Alto | Spike de D-4 na primeira tarefa. Alternativa: o usuário marca "Sempre no topo". Depois, extensão do Shell. |
| Validação do MVP incompleta: spike T2 e walk C64 não feitos; o critério de 2 semanas de uso não rodou | Alto | Fazer T2 e C64 antes de começar o widget. O comportamento do diálogo do terminal em paralelo afeta RW-09. |
| Widget e notificação decidem o mesmo pedido ao mesmo tempo | Médio | `State::resolve` já aceita só a primeira decisão. RD-02 devolve `409` para a segunda. |
| Widget cai com pedidos abertos e ninguém é avisado | Médio | RD-04: o daemon volta a notificar quando o último cliente sai do stream. |
| Mudar `GET /v1/sessions` quebra o `sentinel status` | Baixo | RD-01 só acrescenta campos; teste de contrato cobre o formato antigo. |
| GTK4 na imagem Docker aumenta o tempo de build | Baixo | Camada da imagem com cache; o binário do widget só é compilado quando muda. |
| Hook `UserPromptSubmit` muda de formato entre versões do Claude Code | Baixo | Mesmo tratamento do RF-20: entrada malformada é ignorada, sem afetar o agente. |

**Questões em aberto**

- [ ] Confirmar as decisões D-1 a D-8.
- [ ] Rodar o spike T2 e o walk C64 do MVP antes do widget, ou aceitar começar sem eles?
- [ ] Dispensar no widget deve também fechar a notificação de status da sessão (RW-14) ou só limpar o estado no widget?
- [ ] O contador regressivo (RW-11) ajuda ou só gera ansiedade? Pode ficar fora da primeira versão.

## Critérios de aceite e validação

O widget está pronto quando os testes automáticos cobrem o daemon e a camada de render do widget, e os walks no GNOME do autor foram feitos e registrados.

**Ordem de trabalho**

1. Fechar a validação do MVP: spike T2 e walk C64.
2. Spike de D-4 (sempre no topo no GNOME 46 Wayland) com uma janela GTK4 vazia; registrar em `spike.md`.
3. Mudanças no daemon (RD-01 a RD-05), com testes de integração usando `FakeNotifier` e um cliente SSE de teste.
4. Camada pura do widget (estado, ordem, textos, botões), com testes unitários.
5. UI GTK4 e walks manuais.

**Critérios automáticos**

- [ ] Todos os testes atuais do MVP passam sem alteração (RNW-02).
- [ ] Decisão via RD-02 produz no stdout do hook a mesma saída da notificação, para Aprovar, Negar e Sempre permitir.
- [ ] Segunda decisão no mesmo pedido recebe `409` e não muda a saída do hook.
- [ ] Com um cliente no stream, um pedido novo não chama `Notifier::show`. Quando o cliente desconecta, o pedido pendente gera notificação (RD-04).
- [ ] Chamada sem token ao stream ou ao RD-02 recebe `401`.
- [ ] Log registra `source = widget` e `latency_ms` para decisões do widget.
- [ ] `sentinel status` mostra o mesmo texto de antes com o novo formato de `/v1/sessions`.

**Walks manuais (GNOME 46 Wayland)**

- [ ] Pedido real `rm -rf build/`: aparece no widget e não como notificação; Negar no widget chega ao Claude Code.
- [ ] Fechar o widget com um pedido aberto: a notificação aparece em até 1 s.
- [ ] Responder o pedido no terminal: ele some do widget.
- [ ] Widget fica visível sobre um navegador em tela cheia (resultado do spike D-4).
- [ ] Três sessões em paralelo aparecem com os estados certos e na ordem do RW-03.
