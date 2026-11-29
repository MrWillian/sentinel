# Widget flutuante

O `sentinel-widget` é uma janela GTK4 que lista as sessões do Claude Code e os pedidos pendentes. Ele é um segundo binário. O `sentinel hook` continua sem GTK.

Os documentos de origem estão ao lado: [PRD Sentinel Widget flutuante (passo 3)](PRD%20Sentinel%20Widget%20flutuante%20(passo%203).md) e [Sentinel — Tutorial de Arquitetura](Sentinel%20%E2%80%94%20Tutorial%20de%20Arquitetura.md).

## Para que serve

Mostra, numa janela de cerca de 310 px, cada sessão com nome, estado e tempo no estado. Um pedido pendente aparece com os botões `Aprovar`, `Negar` e, quando o daemon manda `can_always`, `Sempre permitir`. `Recolher` vira a pílula `N pendentes · M rodando`. A lista vazia diz `Nenhuma sessão ativa`.

## Como instalar e iniciar

`sentinel install` grava os hooks e, quando `sentinel-widget` está ao lado do binário `sentinel`, cria `~/.config/autostart/sentinel-widget.desktop`. `sentinel uninstall` remove esse arquivo. Sem o binário do widget, o install não cria o atalho e apaga um `.desktop` que tenha ficado.

O daemon segue o serviço de usuário (`sentinel daemon` em `127.0.0.1:7777`). O widget lê o mesmo token e conecta sozinho.

## Estados

O daemon guarda a fase. O widget deriva o que mostra.

| O que chega | Fase |
| --- | --- |
| `UserPromptSubmit` | `rodando` |
| `Stop` | `terminou` |
| `Notification` de `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog` ou `agent_needs_input` | `esperando` |
| Decisão `approve`, `deny` ou `always` | `rodando` |
| Timeout, fechar, queda do hook ou erro ao notificar | `esperando` |
| `permission_prompt` | a fase não muda |

Se a sessão tem um pedido `pending`, a linha mostra `Pede permissão`. Os outros rótulos são `Esperando você`, `Rodando` e `Terminou`. `dispensada` some da lista. A ordem é pedido pendente, esperando, rodando, terminou, e dentro de cada grupo a mais antiga primeiro. O tempo é `agora`, `N min`, `H h` ou `H h M min`.

O trecho da sessão é o `snippet` que o daemon já manda (o texto do `Stop` ou da `Notification`).

```mermaid
flowchart LR
  CC[Claude Code] --> H[hook]
  H --> D[daemon]
  D -->|GET /v1/stream| W[widget]
  W -->|POST decisão| D
  D -. zero clientes no stream .-> N[notificação]
```

```mermaid
sequenceDiagram
  participant C as Claude Code
  participant D as daemon
  participant W as widget
  C->>D: pedido pendente
  D->>W: event request
  W->>D: POST /v1/requests/{id}/decision
  D->>C: a mesma decisão do clique na notificação
```

## Decisão e notificação

O widget só manda `approve`, `deny` ou `always` no clique ou na tecla. Não aprova sozinho. Enquanto houver cliente em `GET /v1/stream`, o daemon não mostra a notificação do pedido. O último cliente saindo faz a notificação de cada pedido ainda pendente. Quem decide primeiro, widget ou notificação, ganha. O outro recebe `409`.

Um `409` mostra `Já resolvido` por 2 segundos, sem botões, e Enter e Esc não agem nesse pedido. Depois a linha sai.

`Daemon parado` aparece quando a porta não é nossa, o token falta ou é recusado (`401`), ou o stream cai. A nova tentativa é em 2 segundos. 45 segundos sem dado e sem `: ping` também contam como queda.

## Teclado

Com o widget focado e um pedido visível selecionado: Enter aprova, Esc nega, seta para cima e para baixo trocam o pedido. Sem essa seleção, as teclas não fazem nada.

## Abrir sessão e Dispensar

`Abrir sessão` chama `POST /v1/sessions/{id}/open`. O daemon faz o mesmo que a notificação de status: no X11 foca a janela, no Wayland copia o diretório (AD-003). A rota responde `202`, ou `404` se a sessão não existe.

`Dispensar` chama `POST /v1/sessions/{id}/dismiss`. Em `esperando` e `terminou` a sessão passa a `dispensada` e a notificação de status fecha. Em `rodando` a rota responde `200` e não muda a fase. Sessão desconhecida: `404`. O botão não aparece em `rodando` nem em `Pede permissão`.

## Contrato

Todas as rotas do widget levam `Authorization: Bearer` e `Accept` no stream. A escuta é só `127.0.0.1`.

`GET /v1/sessions` devolve `{"sessions":[...]}`. Cada sessão tem `id`, `name`, `cwd`, `last_event`, `pending`, `state`, `state_since` e `snippet`. Cada pendente tem `id`, `tool`, `subject`, `title`, `body`, `created_at` e `can_always`.

`GET /v1/stream` é `text/event-stream`. O primeiro evento é `snapshot` com o mesmo corpo de `/v1/sessions`. Depois:

```
event: session
data: {"id":"...","name":"...","state":"rodando","pending":[],...}

event: session
data: {"id":"...","status":"gone"}

event: request
data: {"id":"...","session_id":"...","status":"pending","title":"...","body":"...","can_always":false}

event: request
data: {"id":"...","session_id":"...","status":"resolved",...}
```

`POST /v1/requests/{id}/decision` com `{"action":"approve"}`, `"deny"` ou `"always"`. `200` e `{"ok":true}` quando resolve. `400` se a ação é outra. `409` se o pedido já saiu, se alguém já decidiu, ou se `always` vem sem regra.

`POST /v1/sessions/{id}/open` responde `202` ou `404`. `POST /v1/sessions/{id}/dismiss` responde `200` ou `404`.

## Segurança

O token fica em `~/.config/sentinel/token`, modo `0600`. O widget só manda o token depois de `portcheck` confirmar que o LISTEN em `127.0.0.1` é do mesmo uid. Porta de outro usuário ou porta livre: não conecta e mostra `Daemon parado`.

## Arquivos

| Caminho | Conteúdo |
| --- | --- |
| `~/.config/sentinel/token` | Bearer, já usado pelo hook |
| `~/.config/sentinel/config.json` | Opcional: `port` (7777), `timeout_secs` (120), `session_ttl_mins` (60) |
| `~/.config/autostart/sentinel-widget.desktop` | Abre o widget no login |
| `~/.local/state/sentinel/events.jsonl` | Log do daemon, inclusive `source` e `latency_ms` |
| `~/.local/state/sentinel/widget.json` | Só `x`, `y` e `collapsed` |

O widget não grava trecho de mensagem.

## Limites

Sempre no topo segue o AD-012. O processo pede `GDK_BACKEND=x11` e manda `_NET_WM_STATE_ABOVE` depois do map. O Mutter regrava esse estado ao focar a janela, então o pedido se repete. Em 2026-11-29, nesta máquina, `xprop` mostrou `_NET_WM_STATE_ABOVE` e `_NET_WM_STATE_FOCUSED`. O spike segurou a janela sobre um navegador que também era XWayland. Um app em Wayland nativo não foi medido. Nesse caso o caminho é manual: Alt+Espaço, "Sempre no topo".

`Abrir sessão` no Wayland não foca a janela. Copia o diretório, como o AD-003.

O binário `sentinel` de release não liga `libgtk` nem `libadwaita`. O widget de release, com a janela aberta e sem sessão, mediu 158 MB de RSS em 2026-11-29. A meta é 80 MB. O daemon ocioso mediu 7.0 MB, dentro dos 30 MB. O detalhe está em `.specs/features/widget-flutuante/verification.md`.

## Depurar

Pare o serviço (`systemctl --user stop sentinel`) e rode `sentinel daemon` para ver o stderr. O widget é o binário `sentinel-widget` no mesmo ambiente gráfico. `sentinel status` lista as sessões. O log é `~/.local/state/sentinel/events.jsonl`. Uma porta ocupada por outro uid deixa o widget em `Daemon parado` sem enviar o token.
