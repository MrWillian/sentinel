# Widget flutuante

O `sentinel-widget` é uma janela GTK4 que lista as sessões do Claude Code e os pedidos pendentes. Ele é um segundo binário. O `sentinel hook` continua sem GTK.

Os documentos de origem estão ao lado: [PRD Interface do widget](PRD%20Interface%20do%20widget.md), os mockups em [Sentinel Widget — Redesenho](Sentinel%20Widget%20%E2%80%94%20Redesenho-png/), [PRD Sentinel Widget flutuante (passo 3)](PRD%20Sentinel%20Widget%20flutuante%20(passo%203).md), [PRD Ajustes de uso do widget](PRD%20Ajustes%20de%20uso%20do%20widget.md), [PRD Auditoria de seguranca do widget](PRD%20Auditoria%20de%20seguranca%20do%20widget.md) e [Sentinel — Tutorial de Arquitetura](Sentinel%20%E2%80%94%20Tutorial%20de%20Arquitetura.md).

## Para que serve

Mostra, numa janela de 340 px de largura ou mais, cada sessão com nome, estado e tempo no estado. Um pedido pendente aparece com os botões `Aprovar`, `Negar` e, quando a regra couber, `Sempre`. O tooltip de `Sempre` é `Sempre permitir: <regra>` (AD-019). A linha, o botão e o `can_always` do daemon saem da mesma regra, `render::always_rule`: a primeira sugestão `addRules`/`allow`, com no máximo 120 caracteres visíveis, e nada quando o sandbox está desligado. Regra mais longa não ganha botão nem é aceita como permanente (AD-027). `Recolher` vira a pílula, que só cita contagens diferentes de zero e não conta as terminadas (AD-036, AD-051). A lista vazia diz `Nenhuma sessão ativa`.

## Visual

A janela expandida abre em 340×620 px e o dono pode redimensioná-la a partir daí, com no mínimo 340×360 (AD-042). Recolhida, a janela tem a altura e a largura da própria pílula (AD-036), com teto de 340 px mesmo quando a janela expandida foi alargada: a medida vem do conteúdo, e o GTK aplica o tamanho com `set_default_size` e `queue_resize`, nunca por `ConfigureWindow` direto, porque uma janela redimensionada por baixo do toolkit desenha num buffer maior que a janela e o compositor mostra listras. O tema claro ou escuro é o do sistema e a troca vale na hora, sem reiniciar. As cores vêm de uma paleta própria, derivada do ícone: violeta escuro, ciano e âmbar (AD-049, que substitui a parte de cores da AD-040; a fonte continua a do sistema). A paleta mora em `widget/src/palette.rs`, que gera os `@define-color` de cada tema; o CSS usa só esses nomes, sem hex. O fundo escuro é `#1b1035` → `#241653` → `#2e0f3f` e o claro `#f6f4ff` → `#ebe7ff`. O âmbar `#ffb648` preenche faixa, contador e pílula nos dois temas; onde o âmbar é texto ou borda no tema claro, usa `#9a5700`. O ciano é `#5ad1ff` no escuro e `#0b6690` no claro, e o verde-água `#2fd7c4` e `#0c6f63`. A linha divisória é `#7b75b5` no escuro e `#7b75a8` no claro (AD-055). Cada par de texto e fundo tem contraste de pelo menos 4,5:1, e cada elemento gráfico de pelo menos 3:1, nos dois temas; os testes de `palette.rs` provam isso. O cabeçalho traz o ícone do app (34 px), o título Sentinel, o ponto de conexão, o alfinete, o botão de recolher e o `×` que fecha o widget.

Abaixo do cabeçalho há três contadores no lugar do antigo selo `N sessões` (AD-052): o âmbar soma as sessões em `Pede permissão` e em `Esperando você`, cada sessão uma vez, com o rótulo `precisam de você` (`precisa de você` com 1); `rodando`; e `terminaram` (`terminou` com 1), as sessões em `Terminou` que ainda estão na lista. Com o âmbar em 0, ele fica no estilo neutro dos outros e mostra `0`.

Os grupos saem nesta ordem, e um grupo vazio não aparece: Pede permissão, Esperando você, Rodando, Terminou. O nome longo da sessão e o subtítulo cabem numa linha e terminam em `…`. O corpo do pedido sai inteiro no bloco mono, uma linha do corpo por linha do bloco, com a ferramenta em destaque e `⚠ fora do sandbox` na cor de aviso. Uma linha que não cabe quebra, não some atrás de reticências (AD-020). Até 4000 caracteres o card mostra o texto inteiro do pedido; acima disso mostra um trecho, diz que a aprovação é no terminal e não oferece `Aprovar` nem `Sempre permitir` (AD-072). `Negar` está sempre disponível. `Write` e `Edit` do Claude Code mostram o trecho do conteúdo novo e mantêm os botões. Acima de 200 caracteres a notificação é cortada e perde `Aprovar` e `Sempre permitir`.

O cartão de `Esperando você` mostra o `Abrir` numa linha própria embaixo, na largura do cartão, sem `×` (AD-040 e AD-019). A saída aparece em **duas linhas sempre**, mesmo quando o texto caberia em uma (AD-045), para que um cartão curto não fique mais baixo que os vizinhos; quando não cabe, mostra o final, com `…` no começo (AD-041). As aspas ficam por fora do corte e contam na largura. Sem saída, o cartão mostra `<Estado> · <tempo>` em uma linha. A saída é texto puro, com os escapes que o daemon entrega, sem interpretar marcação (AJU-08).

O cartão de `Terminou` ocupa **uma linha só**: o estado, o nome da sessão, `Abrir` e `×`, sem o trecho da saída (AD-050). Um nome que não cabe termina em `…` e `Abrir` e `×` ficam inteiros. Isso substitui, só para `Terminou`, a AJU-01, a AJU-02, a AD-041 e a AD-045; a AD-040 vale só em parte (as cores saíram na AD-049, e o `×` de `Esperando você` e a fonte continuam). `Rodando` e `Pede permissão` não ganham `Abrir` nem `×`.

O cartão do pedido pendente tem a faixa âmbar com `Pede permissão` e o tempo desde a chegada à direita, o nome da sessão, o bloco mono e borda âmbar de 2 px com brilho. Os botões mostram as dicas de tecla, `Aprovar ⏎` e `Negar Esc`; o nome acessível e o tooltip seguem completos, sem o glifo (AD-054, que refina a AD-019).

O brilho do pedido que chega pulsa 3 vezes, de 0,8 s cada, e depois fica parado; a pílula âmbar faz o mesmo quando o pedido chega com o widget recolhido (AD-053). Não há animação contínua. Com `gtk-enable-animations` falso, o pedido aparece com o brilho parado, sem pulso. O estado do pulso fica no `Model`, não no widget, porque o `paint` reconstrói a janela a cada evento: outro evento, reconexão, redimensionar ou recolher e expandir não recomeçam um pulso que já aconteceu. A meta de memória da AD-032 continua (veja Performance).

A pílula mostra o ícone do app e o texto `1 pendente` ou `N pendentes`, `N rodando` e `N esperando`, só as partes diferentes de zero, na ordem da lista; só `pendente` flexiona. Ela **não conta** as sessões em `Terminou` (AD-051, que substitui a parte `terminou` da AD-036). Só um pedido pendente a pinta de âmbar; nos demais casos ela é neutra. Com só terminadas visíveis, a pílula mostra só o ícone, sem texto; `Nenhuma sessão` só quando não há sessão visível. Quando o texto completo não cabe em 340 px, a pílula tira a parte `rodando` inteira e põe o texto completo no tooltip; `pendente` e `esperando` nunca saem, e o `…` só aparece se esses dois sozinhos ainda não couberem (AD-036). O clique na pílula expande.

O alfinete faz três coisas: trava a posição da janela expandida, a mantém por cima das outras e trava o tamanho, para que a janela não redimensione por borda, canto, cabeçalho nem Alt+F8 (AD-029, AD-042). Travada, a região arrastável do cabeçalho não tem `GtkWindowHandle`, então o mouse não move a janela expandida; o resto do cabeçalho continua igual (foco, botões). A pílula recolhida arrasta sempre (AD-075): o arraste não a expande nem muda o alfinete, e um clique continua expandindo. Ao expandir, a janela é movida o quanto for preciso para ficar inteira na área útil; recolher depois devolve a pílula ao ponto de onde saiu, a não ser que a janela tenha sido movida ou redimensionada enquanto expandida. No Mutter, uma pílula que estava parcialmente fora da tela volta inteira, encostada no mesmo canto (AD-075). Ligado, o ícone usa a cor de destaque e a janela ganha `_NET_WM_STATE_ABOVE`; desligado, o ícone volta ao normal, a janela expandida volta a arrastar e o estado é removido. O tooltip é `Fixar: trava a posição e mantém no topo`, que nomeia as duas primeiras; a trava do tamanho não está nele. O valor gravado em `widget.json` e o `xprop -id <xid> _NET_WM_STATE` têm de concordar sempre: todo caminho que manda o estado (map, foco, `is-active` e o clique) parte do mesmo `pinned` vivo, e manda o modo REMOVE quando ele está desligado. Sem valor gravado, começa ligado (AD-021). A trava de posição é a AD-029, que estende a AD-021, e a do tamanho é a AD-042; como o alfinete começa ligado, numa instalação nova a janela começa travada, de posição e de tamanho. O `×` à direita da seta, com tooltip e nome acessível `Fechar o widget`, grava posição, `collapsed` e `pinned` e encerra o processo do widget; o daemon continua rodando (AD-030). Ele não é o `×` do card de sessão, que só dispensa aquela sessão (`Dispensar`). O ponto é azul com o daemon conectado e cinza com `Daemon parado` quando o stream cai (AD-022).

`sentinel-widget --capture <estado> <arquivo.png>` grava um PNG em escala 2, com dados fixos e sem daemon, com o pulso sempre parado. Os estados são `v3-expandido-claro`, `v3-expandido-escuro`, `v3-pilula-pendente-claro`, `v3-pilula-pendente-escuro`, `v3-pilula-tranquila-claro` e `v3-pilula-tranquila-escuro`. A janela expandida vira um canvas de 776×1230 e as pílulas de 477×132 (pendente) e 308×132 (tranquila), cada um com margem branca de 20 px (AD-025). Os estados anteriores à v3 (`expandido-claro`, `recolhido-pendente` etc.) continuam aceitos.

O ícone do app é o desenho "Central" (AD-066): `docs/assets/icone-sentinel.svg` para 48 px ou mais, `icone-sentinel-pequeno.svg` para 32 px ou menos e `icone-sentinel-mono.svg` em uma cor. `dev/icons.sh` gera o PNG de 128 px e as cópias de `widget/assets/`. O cabeçalho, a janela e a página vazia usam o desenho principal; a pílula recolhida usa o pequeno.

![Widget expandido, tema escuro](../.specs/features/widget-redesign-v3/captures/expandido-escuro.png)

![Widget expandido, tema claro](../.specs/features/widget-redesign-v3/captures/expandido-claro.png)

## Como instalar e iniciar

O jeito normal é o comando do [README](../README.md#install), que baixa o release e roda `sentinel install`. O release traz `sentinel` e `sentinel-widget`; o install copia os dois para `~/.local/bin`.

Quando `sentinel-widget` está ao lado do binário `sentinel`, `sentinel install` o copia, cria `~/.config/autostart/sentinel-widget.desktop` com `Icon=sentinel` e copia os ícones para o hicolor, sob `$XDG_DATA_HOME` ou `~/.local/share` (tabela abaixo). Depois de gravar ou remover ícones, atualiza o horário do diretório `hicolor` e, se já houver um `icon-theme.cache` ali, roda `gtk-update-icon-cache` quando ele existe; o Sentinel não cria cache onde não há. O GNOME Shell pode precisar de um novo login para trocar o ícone que já tinha carregado. Com sessão gráfica (`DISPLAY` ou `WAYLAND_DISPLAY`), abre o widget na hora; ao colocar um widget novo, encerra antes qualquer `sentinel-widget` do usuário, porque o widget é de instância única. Sem sessão gráfica, ele abre no próximo login. O widget precisa de GTK 4.8 e libadwaita 1.2: se o host não o carrega, o install segue sem ele e diz o que falta.

`sentinel uninstall` encerra o widget instalado e remove o binário, o atalho e os ícones. Sem o binário do widget ao lado, o install mantém o que já estava instalado e avisa que ele não foi atualizado; se não há widget algum, avisa e não cria o atalho.

O daemon segue o serviço de usuário (`sentinel daemon` em `127.0.0.1:7777`). O widget lê o mesmo token e conecta sozinho.

## Estados

O daemon guarda a fase. O widget deriva o que mostra.

| O que chega | Fase |
| --- | --- |
| `UserPromptSubmit` | `rodando` |
| `Stop` ou `StopFailure` | `terminou` |
| `Notification` de `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog` ou `agent_needs_input` | `esperando` |
| Decisão `approve`, `deny` ou `always` | `rodando` |
| Timeout, fechar, queda do hook ou erro ao notificar | `esperando` |
| `permission_prompt` | a fase não muda |

Se a sessão tem um pedido `pending`, a linha mostra `Pede permissão`. Os outros rótulos são `Esperando você`, `Rodando` e `Terminou`. `dispensada` some da lista. A ordem é pedido pendente, esperando, rodando, terminou, e dentro de cada grupo a mais antiga primeiro. O tempo é `agora`, `N min`, `H h` ou `H h M min`.

O trecho da sessão é o `snippet` que o daemon já manda (o texto do `Stop`, do `StopFailure` ou da `Notification`). Quando a resposta final do `Stop`, sem os espaços das pontas, é exatamente `NO_REPLY` (também se vier do transcript), a sessão fica sem `snippet`, não há notificação de status nova e a anterior da sessão, se ainda estiver na tela, é fechada (AD-047).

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

O widget só manda `approve`, `deny` ou `always` no clique ou na tecla. Não aprova sozinho. Sem cliente em `GET /v1/stream`, a notificação sai na hora. Com cliente, o daemon espera `POST /v1/requests/{id}/seen` por 3 segundos, contados da chegada do pedido. Se o `seen` chega nesse prazo, a notificação não sai. Se não chega, ou se o último cliente sai, o daemon mostra a notificação no prazo original do pedido. Um `seen` depois da janela não esconde uma notificação que já saiu. Quem decide primeiro, widget ou notificação, ganha. O outro recebe `409`.

Um `409` mostra `Já resolvido` por 2 segundos, sem botões, e Enter e Esc não agem nesse pedido. Depois a linha sai.

`Daemon parado` aparece quando a porta não é nossa, o token falta ou é recusado (`401`), ou o stream cai. A nova tentativa é em 2 segundos. 45 segundos sem dado e sem `: ping` também contam como queda.

## Expiração de sessões terminadas

Uma sessão em `Terminou` sai da lista depois de **120 segundos com o widget expandido** (AD-043). Só o widget conta, e só em memória: nada é enviado ao daemon, e `sentinel status` continua listando a sessão. Recolher pausa a contagem; expandir continua de onde parou. Um `state_since` novo zera a contagem, e a reconexão do stream com o mesmo `state_since` a mantém. `Esperando você`, `Pede permissão` e `Rodando` nunca expiram. O relógio é monotônico, então o tempo com o PC suspenso não conta. A sessão expirada sai também do selo do cabeçalho e da pílula; quando a última expira, a lista mostra `Nenhuma sessão ativa`.

Existe no máximo um timeout, armado para o prazo mais próximo e desarmado enquanto o widget está recolhido, de modo que um widget recolhido e ocioso não acorda por causa disto.

## Redimensionar a janela

Com o alfinete **desligado** e o widget expandido, arrastar uma borda ou um canto redimensiona a janela; a área do gesto são os 8 px de margem em volta do conteúdo, e um clique que começa nela pertence ao redimensionamento, não a um botão (AJU-06). Com o alfinete **ligado** a janela não redimensiona por borda, canto, cabeçalho nem Alt+F8: o widget publica tamanho mínimo igual ao máximo, o que trava o gerenciador de janelas (AD-029).

O mínimo é **340 × 360 px**, que mantém `Aprovar`, `Negar`, `Sempre`, `Abrir` e `×` sem corte (AD-042). Sem tamanho salvo a janela abre em 340 × 620; um tamanho fora dos limites é cortado pela área útil do monitor do ponto salvo, ou do primário se nenhum monitor o contém. Recolhida, a janela volta a ter o tamanho da pílula, e expandir retorna ao tamanho escolhido.

O tamanho escolhido é gravado até 1 segundo depois da última mudança, num arquivo próprio, e não no `widget.json` (AD-042). Recolhido ele não é gravado, porque aí o tamanho é o da pílula. Se o widget fecha ou recolhe antes de a gravação acontecer, o valor pendente é escrito na hora.

## Teclado

Com o widget focado e um pedido visível selecionado: Enter aprova quando o card oferece `Aprovar`, Esc nega quando oferece `Negar`, seta para cima e para baixo trocam o pedido. Sem essa seleção ou sem a ação oferecida, as teclas não fazem nada.

## Abrir sessão e Dispensar

`Abrir` chama `POST /v1/sessions/{id}/open`. O tooltip e o nome acessível são `Abrir sessão`. A rota responde `202`, ou `404` se a sessão não existe. O botão aparece em Esperando você e em Terminou.

O `Abrir` segue duas regras, nesta ordem: primeiro a origem guardada da sessão (AD-048); sem origem, a AD-028 como hoje. A origem fica só na memória do daemon, é gravada pelo hook a cada evento e não aparece em `GET /v1/sessions`, no stream, em `events.jsonl` nem em `sentinel status`.

**Com origem (AD-048).** Quando a origem guardada tem `kind` `orca`, o daemon não foca janela X11, não abre `gnome-terminal` e não roda `claude --resume`, com o processo do Claude vivo ou morto. Ele valida o `id` do worktree e o resolve pela origem; sem `id`, usa `worktree ps --json` e pega o worktree mais profundo cujo `path` contém o diretório da sessão. Confere a existência com `<CLI do Orca> worktree show --worktree id:<id> --json` e ativa com `<CLI do Orca> worktree activate --worktree id:<id> --json`, sempre com o id como um argumento depois de `id:`, nunca dentro de script. Com origem, o resultado do CLI vale pelo JSON: `ok: true` conta como sucesso mesmo com saída diferente de 0; `ok: false`, saída vazia ou não-JSON seguem os motivos abaixo. O CLI é resolvido por `ORCA_CLI_COMMAND`, `ORCA_CLI_BIN_DIR/orca` e `~/.config/orca/linux-orca-cli-shim/orca`, nessa ordem; um `orca` do `PATH` que seja binário ELF é o leitor de tela do GNOME e é recusado; o timeout é de 5 s e o daemon mata só o PID do CLI, nunca o grupo.

Se o Claude está vivo, a origem tem `target` e o worktree abriu, o daemon procura em `<CLI do Orca> terminal list --worktree id:<id> --json` o terminal cujo `tabId:leafId` é igual ao `target` e roda `<CLI do Orca> terminal switch --terminal <handle> --json` (ABR-20). Sem terminal com esse par, não faz mais nada e não avisa (ABR-21); com o Claude morto, não roda `terminal switch` (ABR-22). Só a aba é focada; o painel exato dentro de um split não foi verificado.

**Sem origem (AD-028).** Sessão sem origem guardada segue a ordem de hoje:

1. **X11**: foca a janela cujo `_NET_WM_PID` é o processo do Claude ou um ancestral. Só vale quando a janela é X11; Claude Desktop e Orca são Wayland nativos e não aparecem na árvore X11.
2. **Sessão dentro do Orca**: com o `claude_pid` guardado na sessão, lê `ORCA_WORKTREE_ID` em `/proc/<pid>/environ` (e nos pais); sem PID, casa o diretório da sessão com os caminhos de `<CLI do Orca> worktree ps --json` (o mais profundo que contém o diretório). Achando o worktree, roda `<CLI do Orca> worktree activate --worktree id:<worktreeId> --json` com timeout de 5 s e considera sucesso quando a resposta tem `ok: true`; qualquer saída diferente de 0 é falha, mesmo com JSON. O CLI é resolvido pelas mesmas variáveis acima.
3. **Terminal com `claude --resume`**: abre o `gnome-terminal` (o `x-terminal-emulator` não entende as opções) no diretório da sessão rodando `bash -lc 'cd "$1" && claude --resume "$2"'`, com o diretório e o id como argumentos separados (nunca colados no script). O id só entra se tiver apenas letras, dígitos, `.`, `_` e `-`; o processo é desanexado com `setsid` e sem stdio, para não morrer nem segurar o daemon. O resume só vale quando o processo do Claude é conhecido e não existe mais, para não abrir um segundo `claude` na mesma conversa. O hook, descendente do `claude`, sobe a própria cadeia (no máximo 16 processos, o processo e até 15 ancestrais) até o primeiro processo com `comm == "claude"` e manda esse PID e o `starttime`; o daemon relê `/proc/<pid>/stat`, confere os dois e guarda na sessão. O processo conta como vivo apenas se `/proc/<pid>` existe, `comm` é `claude` e o `starttime` é o guardado; um PID reusado por outro processo conta como terminado, e o resume é permitido. Sem PID conhecido, não há resume.
4. **Aviso**: quando não abre, copia o diretório para a área de transferência (`wl-copy`/`xclip`) quando a ferramenta existe e mostra o motivo seguido do diretório.

O opencode não manda origem (AD-065): o `Abrir` dele é pelo diretório, sem terminal, e mostra o diretório com `opencode -s <id>`.

**Variáveis do Orca lidas pelo hook.** São elas: `ORCA_WORKTREE_ID` (vira o `id` da origem), `ORCA_PANE_KEY` (vira o `target`, `tabId:leafId`), `ORCA_TERMINAL_HANDLE` e `ORCA_AGENT_SESSION_ID`. O hook lê o ambiente do processo do agente (Claude ou Cursor) e de até 15 ancestrais (16 processos no total); para cada variável vale o primeiro valor não vazio, e basta uma das quatro existir para a origem ser `orca`. Essas variáveis são internas do Orca, não um contrato documentado, e foram lidas na versão 1.4.311; se o Orca as mudar ou renomear, a origem some e a sessão cai sozinha na AD-028, com o aviso dizendo o motivo. Sessão aberta antes desta versão e que ainda não mandou outro evento segue a AD-028 até o próximo evento do hook; depois ganha a origem.

**Motivos do aviso.** Todo aviso diz o motivo e o diretório da sessão; a cópia do diretório para a área de transferência continua como hoje (ABR-46):

- `O worktree desta sessão não existe mais no Orca.` (worktree sumiu ou está arquivado; ABR-40)
- `Não achei o CLI do Orca.` (ABR-41)
- `O Orca não respondeu.` (CLI sem resposta em 5 s, saída vazia, não-JSON ou `worktree show`/`worktree ps` com falha que não é worktree ausente; ABR-42)
- `O Orca recusou abrir o worktree.` (`worktree activate` respondeu `ok: false`; ABR-43)
- `Não achei o worktree desta sessão no Orca.` (nenhum worktree contém o diretório ou o `id` da origem não vale para o CLI; ABR-44)
- Sem origem, Claude ou Cursor que não abriu: `O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela.`; `Não sei se o Claude ainda está rodando, então não retomo a sessão.`; `Não achei o gnome-terminal para retomar a sessão.`; `O terminal para retomar a sessão não abriu.` (ABR-45)

A ordem inteira, e por que o deep link `claude://` não serve, está na AD-028.

`×` chama `POST /v1/sessions/{id}/dismiss`. O tooltip e o nome acessível são `Dispensar`. O botão só aparece em Terminou (AD-019). Em `esperando` e `terminou` a rota passa a sessão a `dispensada` e a notificação de status fecha. Em `rodando` a rota responde `200` e não muda a fase. Sessão desconhecida: `404`.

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

`POST /v1/requests/{id}/decision` com `{"action":"approve"}`, `"deny"` ou `"always"`. `200` e `{"ok":true}` quando resolve. `400` se a ação é outra. `409` se o pedido já saiu, se alguém já decidiu, ou se `always` vem sem regra ou com o sandbox desligado.

`POST /v1/requests/{id}/seen` não tem corpo. `200` e `{"ok":true}` quando o pedido ainda está pendente. `409` se o id não existe ou o pedido já foi resolvido. A rota não resolve o pedido.

`POST /v1/sessions/{id}/open` responde `202` ou `404`. `POST /v1/sessions/{id}/dismiss` responde `200` ou `404`.

## Segurança

O token fica em `~/.config/sentinel/token`, modo `0600`. Antes de cada chamada que manda o token — o stream e os POST de decisão, abrir, dispensar e `seen` — o widget lê o dono do LISTEN em `127.0.0.1`. Porta de outro usuário ou porta livre: nada é enviado e a janela mostra `Daemon parado` (AD-013). A mesma checagem vale em cada reconexão do stream.

A thread da UI manda `POST /v1/requests/{id}/seen` depois de desenhar o pedido. `seen` não resolve o pedido. Com um cliente no stream, 3 segundos sem `seen` fazem o daemon mostrar a notificação mesmo assim, no prazo de chegada. Sem cliente, a notificação sai na hora (AD-014).

O `name` da sessão e o `snippet` saem com os escapes de AD-006: controle e invisível viram texto visível, e um nome só com ASCII fica igual. No `name`, quebra de linha e tab também viram texto visível. No `snippet`, cada sequência de espaços, quebras de linha e tabs vira um espaço, e nenhum sobra nas pontas, antes do corte de 200 caracteres (AD-047). O escape de markup (`&`, `<`, `>`) fica no corpo da notificação de status, não no `snippet` (AD-015).

`widget.json` guarda `x`, `y`, `collapsed` e `pinned`. A posição é gravada também quando a janela para de se mover (200 ms), então vale depois de um encerramento sem fechar a janela, como no fim da sessão; uma janela no canto `(0, 0)` é gravada 1 px abaixo, porque `(0, 0)` quer dizer sem posição salva (AD-075). Sem `pinned` no arquivo, o alfinete começa ligado e a janela começa travada (AD-021, AD-029). JSON inválido, tipo errado, chave a mais ou número fora de `i32` abre o widget na posição padrão, sem pânico (AD-016).

O stream sem token responde `401` e não entrega o pedido. `always` com o sandbox desligado responde `409` e o pedido continua pendente. Duas decisões no mesmo pedido: uma ganha com `200`, a outra recebe `409`. Widget fechado ou morto não gera `allow` (AD-017).

O `sentinel` de release não liga `libgtk-4` nem `libadwaita`. O `sentinel-widget` de release liga só as bibliotecas listadas em `.specs/features/endurecimento-widget/verification.md` (AD-018). A checklist desta revisão é o [PRD Auditoria de seguranca do widget](PRD%20Auditoria%20de%20seguranca%20do%20widget.md).

## Arquivos

| Caminho | Conteúdo |
| --- | --- |
| `~/.config/sentinel/token` | Bearer, já usado pelo hook |
| `~/.config/sentinel/config.json` | Opcional: `port` (7777), `timeout_secs` (120), `session_ttl_mins` (60), `widget_renderer` (`leve`; veja [Performance](#performance)) |
| `~/.config/autostart/sentinel-widget.desktop` | Abre o widget no login |
| `~/.local/state/sentinel/events.jsonl` | Log do daemon, inclusive `source` e `latency_ms` |
| `~/.local/state/sentinel/widget.json` | `x`, `y`, `collapsed` e `pinned` |
| `~/.local/state/sentinel/widget-size.json` | `width` e `height` da janela expandida; arquivo próprio para o `widget.json` continuar legível por versões anteriores (AD-042) |
| `~/.local/state/sentinel/widget.log` | Falhas do X11 e cada pedido de `_NET_WM_STATE_ABOVE`; rotaciona em 256 KiB para `widget.log.1` (AD-037) |
| `$XDG_DATA_HOME/icons/hicolor/scalable/apps/sentinel.svg` | Ícone do app, nome `sentinel` no `.desktop` |
| `$XDG_DATA_HOME/icons/hicolor/128x128/apps/sentinel.png` | O mesmo ícone em 128 px |
| `$XDG_DATA_HOME/icons/hicolor/{16x16,24x24,32x32}/apps/sentinel.svg` | Desenho pequeno |
| `$XDG_DATA_HOME/icons/hicolor/symbolic/apps/sentinel-symbolic.svg` | Uma cor, recolorido pelo tema |

O widget não grava trecho de mensagem.

## Limites

Sempre no topo segue o AD-012 e vem do alfinete junto com a trava de posição (AD-021, AD-029). O processo pede `GDK_BACKEND=x11` e manda `_NET_WM_STATE_ABOVE` depois do map com o valor lido do `pinned` vivo, ADD quando ligado e REMOVE quando desligado. Com o alfinete ligado, a região arrastável do cabeçalho é um `gtk4::Box` comum em vez de um `GtkWindowHandle`, então o arraste não acontece na janela expandida; a pílula recolhida tem a alça nos dois estados (AD-075). Uma **conexão X11 só**, guardada no processo, envia os pedidos e observa `PropertyNotify` de `_NET_WM_STATE` **e** do ICCCM `WM_STATE` na própria janela (AD-037): o pin só é enviado quando o WM já tomou a janela — antes disso a EWMH manda o WM ignorar o pedido, e no autostart a janela abre sem foco, então nada viria corrigir; depois, ele é reenviado quando a propriedade chega sem o que o pin pede, e não por timers, porque o Mutter regrava o estado ao focar e adivinhar o instante do reenvio falhava em silêncio. Toda falha desse caminho vai para `~/.local/state/sentinel/widget.log` (rotação em 256 KiB), e não para stderr: o widget aberto pelo `sentinel install` tem o stdio em `/dev/null`, e o destino do stderr no autostart depende do desktop. Em 2026-11-29, nesta máquina, `xprop` mostrou `_NET_WM_STATE_ABOVE` e `_NET_WM_STATE_FOCUSED`. O spike segurou a janela sobre um navegador que também era XWayland. Um app em Wayland nativo não foi medido. Nesse caso o caminho é manual: Alt+Espaço, "Sempre no topo".

O widget é instância única (AD-031): uma segunda execução só traz a janela existente para a frente (`active_window().present()`, sem reconstruir). Sem isso, a segunda execução criava uma segunda janela em cima da primeira, com o seu próprio `pinned`, e uma delas ficava sempre no topo enquanto o arquivo dizia outra coisa. O `×` do cabeçalho chama `window.close()`, que passa pelo `close_request`: grava `x`, `y`, `collapsed` e `pinned` e deixa o GTK destruir a janela; como o app é instância única, a última janela fechada encerra o processo, e o daemon, que é outro processo, continua (AD-030).

`Abrir sessão` no Wayland não foca a janela de outra aplicação pelo compositor. Em vez disso, ativa o worktree quando a sessão roda dentro do Orca e, fora do Orca, abre um terminal com `claude --resume <id>` só quando o processo do Claude é conhecido e já não existe; senão avisa que a sessão não abriu e copia o diretório (AD-028). A regra depende de o hook mandar o PID do `claude` e de o daemon conferi-lo na chegada; o código de d027951 ainda não faz isso.

O binário `sentinel` de release não liga `libgtk` nem `libadwaita`. O consumo de memória do widget está em [Performance](#performance).

O clique no alfinete chega ao botão porque só o ponto, o título e a contagem ficam dentro de um `GtkWindowHandle` (que arrasta a janela); os dois botões ficam fora dele. O pedido de `_NET_WM_STATE_ABOVE` se repete logo depois do clique, porque o foco regrava o estado. Recolhida, a janela fica com a largura e a altura da pílula, não com 340 px; expandir volta ao tamanho escolhido, na mesma origem e com o alfinete igual (AD-042). O corpo grande de um pedido usa a largura útil do card e quebra, sem reticências.

A verificação do recolhido tem de ser feita pelo que o compositor mostra, não por `import -window`: a captura do X11 lê o buffer do GTK, que sempre esteve certo mesmo quando a tela mostrava listras. O caminho que funciona nesta sessão Wayland é o portal `org.freedesktop.portal.Screenshot`; `grim`, `import -root` e `org.gnome.Shell.Screenshot` não servem.

No Wayland o `Abrir` não consegue focar a janela de outra aplicação. Se a sessão roda dentro do Orca, ele ativa o worktree pelo CLI; fora do Orca, abre um terminal com `claude --resume <id>` só quando o processo do Claude é conhecido e já não existe; senão avisa que a sessão não abriu e copia o diretório (AD-028). Isso depende de o hook mandar o PID do `claude` e de o daemon conferi-lo na chegada; o código de d027951 ainda decide pelo PID cru.

O clique num pedido decide no primeiro clique: selecionar o card não repinta mais a lista. O `pinned` acende o alfinete (`.flat.accent`) e o `_NET_WM_STATE_ABOVE` se reaplica quando a janela fica ativa.

## Performance

Medido de 5 a 6 de dezembro de 2026 no widget de release (`28077a3`), num desktop com GPU NVIDIA, GNOME/Wayland (XWayland) e GTK 4.14.5. A métrica é a **Anonymous** de `/proc/<pid>/smaps_rollup` (a memória que o processo aloca); o Rss, que o monitor do sistema mostra, vai ao lado e é em cerca de 80% biblioteca compartilhada. Os números, a decomposição e as ressalvas estão em `.specs/features/widget-performance/measurements.md`; o pedido original está em `PRD Performance do widget.md`.

| Ocioso, 340×620 | Anonymous | Rss |
| --- | --- | --- |
| app GTK4 + libadwaita mínimo, renderer padrão | 30,9 MB | 157 MB |
| widget, renderer padrão | 35,5 MB | 179 MB |
| app mínimo, versão leve | 11,4 MB | 50 MB |
| widget, versão leve | 14,0 MB | 62 MB |

**Causa.** O peso está no caminho GL (o GL que o GDK abre, a Mesa e o driver), não no código do Sentinel, que acrescenta cerca de 4,6 MB ao app mínimo. `strip` e LTO não mudam a Anonymous. Em 2 h de soak com o renderer padrão a memória ficou estável (+3,3%), em dois degraus e sem crescimento contínuo.

**Modo leve (padrão).** O widget desenha com o renderer cairo e com o GL do GDK desligado (AD-032). Ele mesmo define isso antes de iniciar o GTK: `GSK_RENDERER=cairo`, mais `GDK_DEBUG=gl-disable` até o GTK 4.15 ou `GDK_DISABLE=gl` no 4.16 ou mais novo (esse último caminho não foi medido). Itens que você já tenha em `GDK_DEBUG` ou `GDK_DISABLE` são mantidos.

**Voltar ao modo normal.** Em `~/.config/sentinel/config.json`:

```json
{
  "widget_renderer": "padrao"
}
```

Os valores são `leve` (padrão) e `padrao`; arquivo ausente, JSON inválido ou outro valor dão `leve`. A chave convive com `port`, `timeout_secs` e `session_ttl_mins` no mesmo objeto. Vale na próxima abertura do widget: feche-o pelo `×` e abra de novo. Um `GSK_RENDERER` diferente de `cairo` no ambiente também deixa o widget no modo normal. A variável `SENTINEL_WIDGET_RENDERER=leve|padrao` passa por cima da chave e existe só para teste.

**Linha do renderer no log.** Quando a janela aparece, o widget escreve uma linha no stderr:

```
sentinel-widget: renderer=GskCairoRenderer modo=leve
```

`renderer=` é o que o GTK escolheu e `modo=` é o que o widget aplicou (`leve` ou `padrao`). Se o modo é `leve` e o renderer não é o cairo, a linha termina com ` aviso=renderer-ignorado`: o GTK ignorou as variáveis e o consumo de memória é o do modo normal. No GNOME, a linha do widget aberto pelo autostart vai para o journal do usuário:

```sh
journalctl --user -g sentinel-widget
```

```
sentinel-widget.desktop[7147]: sentinel-widget: renderer=GskCairoRenderer modo=leve
```

Em outros desktops o destino pode ser outro. O widget que o `sentinel install` abre na hora (é o que o `install.sh` e o `install-release.sh` chamam no fim) tem stdin, stdout e stderr em `/dev/null`; nesse caso, feche-o e rode `sentinel-widget` num terminal (com um widget já aberto, a segunda execução só o traz para a frente e não escreve nada).

**Meta (AD-032, mantida pelo dono na AD-039).** Anonymous mais swap ≤ 25 MB e Rss ≤ 80 MB no uso real. Numa noite de uso leve no desktop (12 de dezembro de 2026), o widget instalado ficou em 14,6 MB de Anonymous e 44,8 MB de Rss, sem crescer. A memória cresce com a variedade do texto desenhado (cache de glifos): com texto sintético muito variado, em contêiner, chegou a cerca de 37 MB de Anonymous. O critério desse teste sintético e a regra para reabrir o assunto estão na AD-032, em `.specs/STATE.md`; os números, em `.specs/features/widget-leve/measurements.md`.

**Como medir.** Os scripts ficam em `dev/perf/` e usam só binários de release (`dev/cargo build --release`; o app mínimo é `dev/cargo build --release -p sentinel-widget --example minimal`).

```sh
# memória ociosa, 5 execuções (abre uma janela de verdade no $DISPLAY)
dev/perf/measure.sh target/release/sentinel-widget --runs 5
# o mesmo no modo normal, para comparar
dev/perf/measure.sh target/release/sentinel-widget --env SENTINEL_WIDGET_RENDERER=padrao
# o mesmo num contêiner sem GPU, 2 CPUs e 4 GB
dev/perf/container.sh target/release/sentinel-widget
# soak de 2 h, com daemon e sessões falsas em diretórios temporários; nunca aprova pedidos
dev/perf/soak.sh target/release/sentinel-widget --sentinel target/release/sentinel --minutes 120 --interval 5
```

## Depurar

Pare o serviço (`systemctl --user stop sentinel`) e rode `sentinel daemon` para ver o stderr. O widget é o binário `sentinel-widget` no mesmo ambiente gráfico. `sentinel status` lista as sessões. O log é `~/.local/state/sentinel/events.jsonl`. Uma porta ocupada por outro uid deixa o widget em `Daemon parado` sem enviar o token.
