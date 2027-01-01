# STATE

## Decisions

### AD-001
- **Decision**: O fluxo de permissão usa o hook `PermissionRequest` do Claude Code, não o `PreToolUse` que o PRD decidiu; o "Sempre permitir" devolve ao Claude Code a regra que ele mesmo sugere (`permission_suggestions`) com destino `userSettings`.
- **Reason**: O `PermissionRequest` só dispara quando o Claude Code iria perguntar, então as regras allow/deny já são aplicadas por ele (o que o RF-06 pede) sem o app reimplementar o casamento de regras. Pergunta feita ao usuário em 2026-11-16: "Which hook should the permission flow use?" — opção escolhida: "PermissionRequest (Recommended)".
- **Trade-off**: Depende de um hook mais novo (Claude Code 2.1.326 testado); chamadas já cobertas por regras nem chegam ao daemon, então o log não as conta. A regra salva é a sugerida pelo Claude, não uma gerada pelo app.
- **Scope**: notificador-mvp — RF-06, RF-15, instalador, contrato do hook.
- **Date**: 2026-11-16
- **Status**: active

### AD-002
- **Decision**: O "desktop app" deste ciclo é o MVP do PRD como escrito: daemon + hook + notificações freedesktop + CLI, sem janela própria.
- **Reason**: Pergunta: "What should this spec cover?" — opção escolhida: "PRD MVP as written (Recommended)". O widget Tauri continua no passo 3 do roadmap.
- **Trade-off**: Se o GNOME não mostrar os botões direito, o caminho é antecipar o widget num ciclo próprio.
- **Scope**: notificador-mvp.
- **Date**: 2026-11-16
- **Status**: partially superseded by AD-011 ("widget Tauri")

### AD-003
- **Decision**: "Abrir sessão" (RF-17) é best-effort: foca a janela do terminal/IDE quando a sessão de desktop é X11 e a janela é identificável; caso contrário entrega o diretório da sessão ao usuário (clipboard quando disponível, senão no texto de uma notificação).
- **Reason**: Pergunta: "How should the low-priority navigation requirements be handled?" — opção escolhida: "Best-effort RF-17 + RF-18 (Recommended)". GNOME 46 no Wayland não expõe API para focar janela de outro processo.
- **Trade-off**: No desktop do autor (GNOME Wayland) o botão não traz a janela para frente.
- **Scope**: notificador-mvp — RF-17.
- **Date**: 2026-11-16
- **Status**: partially superseded by AD-028 ("Abrir" pelo worktree do Orca e por `claude --resume`)

### AD-004
- **Decision**: Um único binário Rust `sentinel` com subcomandos `daemon`, `hook`, `install`, `uninstall`, `status`; D-Bus por implementação Rust pura (sem libdbus).
- **Reason**: O PRD decidiu Rust (base para Tauri no passo 3) e RNF-07 pede um binário sem dependências de runtime além do desktop; o hook no mesmo binário inicia rápido o bastante para RNF-02.
- **Trade-off**: Toolchain Rust (rustup/cargo) precisa ser instalada na máquina do autor antes do Execute.
- **Scope**: projeto inteiro.
- **Date**: 2026-11-16
- **Status**: partially superseded by AD-011 ("um crate"). Os subcomandos e o D-Bus em Rust puro continuam.

### AD-005
- **Decision**: Build, lint e testes rodam num container Docker (`dev/Dockerfile`, wrapper `dev/cargo`); nenhuma toolchain Rust é instalada no home do usuário. O binário gerado roda no host.
- **Reason**: Usuário: "Can we use the docker to avoid install dependencies in my home directory?". A imagem bookworm tem glibc 2.36, compatível com o host (2.39).
- **Trade-off**: Cada comando paga a partida do container; testes que precisam de D-Bus/GNOME/Claude Code reais rodam no host com o binário construído no container.
- **Scope**: projeto inteiro.
- **Date**: 2026-11-17
- **Status**: active

### AD-006
- **Decision**: Na notificação de permissão, quebras de linha, caracteres de controle e caracteres invisíveis/bidi viram escapes visíveis; texto com mais de 200 caracteres (depois dos escapes) mostra os 120 primeiros, "…" e os 79 últimos. Os botões continuam.
- **Reason**: Pergunta (2026-11-20): "Audit item #3: the approval notification shows only the first 199 characters of a command (MVP criterion RF-10). What should it show when the command doesn't fit or spans several lines?" — opção escolhida: "Start + end, keep buttons (Recommended)".
- **Trade-off**: O meio de um comando longo continua oculto; o usuário vê onde o corte está e o fim do comando.
- **Scope**: endurecimento-aprovacao — substitui o critério 3 de RF-10 da notificador-mvp.
- **Date**: 2026-11-20
- **Status**: active

### AD-007
- **Decision**: "Sempre permitir" mostra no corpo da notificação a regra que vai gravar e grava só ela (a primeira regra da primeira sugestão `addRules`/`allow`); o destino continua `userSettings`.
- **Reason**: Pergunta (2026-11-20): "Audit item #4: \"Sempre permitir\" saves every suggested rule to ~/.claude/settings.json (all projects, decided in AD-001), and the button doesn't say which rule it saves. What should change?" — opção escolhida: "Show rule, keep global (Recommended)".
- **Trade-off**: Sugestões além da primeira não são gravadas; a regra vale para todos os projetos.
- **Scope**: endurecimento-aprovacao — refina AD-001 e o critério 1 de RF-15.
- **Date**: 2026-11-20
- **Status**: active

### AD-008
- **Decision**: Antes de enviar o token, o hook e o `sentinel status` checam em `/proc/net/tcp` que o socket em LISTEN em `127.0.0.1:<porta>` pertence ao uid do usuário. O transporte continua TCP + HTTP.
- **Reason**: Pergunta (2026-11-20): "Audit item #2: the hook sends its token and the command to whatever program is listening on 127.0.0.1:7777. How should the hook make sure it's talking to your own daemon?" — opção escolhida: "Check port owner (Recommended)".
- **Trade-off**: Só Linux (já é o único alvo); resta uma janela entre a checagem e a conexão se o daemon morrer nesse intervalo.
- **Scope**: endurecimento-aprovacao — hook e status; RF-01 sem mudança de contrato.
- **Date**: 2026-11-20
- **Status**: active

### AD-009
- **Decision**: A notificação de permissão de Edit e Write ganha uma linha com o novo conteúdo (`new_string` do Edit, `content` do Write), com os escapes e o corte de AD-006. Os botões continuam.
- **Reason**: Pergunta (2026-11-22): "Today an Edit or Write approval shows only the file path, so you approve the content blind. What should the notification do?" — opção escolhida: "Show content excerpt (Recommended)".
- **Trade-off**: Conteúdo longo mostra só início e fim; o meio continua oculto, como no comando Bash. O `old_string` do Edit não aparece.
- **Scope**: aprovacao-sem-ocultos — refina o assunto de Edit/Write da notificador-mvp (RF-10).
- **Date**: 2026-11-22
- **Status**: active

### AD-010
- **Decision**: Pedido Bash com `dangerouslyDisableSandbox` ligado mostra a linha "⚠ fora do sandbox"; "Aprovar" e "Negar" continuam e "Sempre permitir" some nesse pedido.
- **Reason**: Pergunta (2026-11-22): "A Bash request can carry `dangerouslyDisableSandbox: true`, which the notification never shows. How should it be handled?" — opção escolhida: "Warning line, keep buttons (Recommended)".
- **Trade-off**: O usuário ainda aprova pela notificação um comando fora do sandbox; a regra global não é gravada a partir dele.
- **Scope**: aprovacao-sem-ocultos — refina SEC-15 e SEC-17 da endurecimento-aprovacao.
- **Date**: 2026-11-22
- **Status**: active

### AD-011
- **Decision**: A interface é um segundo binário, `sentinel-widget`, num workspace Cargo (`sentinel` e `widget`), com GTK4 e libadwaita. Não é Tauri. O binário `sentinel` continua com os subcomandos atuais e D-Bus em Rust puro, sem GTK.
- **Reason**: Dono (2026-11-28): "GTK4, binário separado (Recommended)". O hook não pode carregar GTK (WID-34).
- **Trade-off**: Dois binários para compilar e instalar. O widget liga GTK; o daemon não.
- **Scope**: projeto inteiro. Substitui o "um crate" de AD-004 e o "widget Tauri" de AD-002. O D-Bus em Rust puro e os subcomandos de `sentinel` continuam.
- **Date**: 2026-11-28
- **Status**: active

### AD-012
- **Decision**: O widget usa XWayland (`GDK_BACKEND=x11`) e pede `_NET_WM_STATE_ABOVE`. Foi o que manteve a janela acima de um navegador em tela cheia quando os dois são clientes XWayland. Quando o navegador abre em Wayland nativo, o caminho é manual: Alt+Espaço, "Sempre no topo". O walk C43, na T24, usa o navegador que o dono usa, em tela cheia, do jeito que ele abre.
- **Reason**: Spike D-4 (2026-11-28), GNOME Shell 46.0 em Wayland. Com o widget e o Chrome os dois em XWayland (`--ozone-platform=x11`), o átomo segurou a janela de 310×48 por cima do Chrome em `_NET_WM_STATE_FULLSCREEN`, mesmo depois de ativar o navegador. Sem o átomo, ativar o Chrome colocou o navegador na frente.
- **Trade-off**: O Chrome recente no GNOME Wayland abre em Wayland nativo, e esse par não foi medido: a janela não entrou em `_NET_CLIENT_LIST_STACKING` e a captura de tela foi recusada. Nesse caso fica o caminho manual. Alt+Espaço não foi acionado neste spike.
- **Scope**: widget flutuante (WID-43). O critério continua `WHERE` o ambiente permite.
- **Date**: 2026-11-28
- **Status**: active

### AD-013
- **Decision**: O widget checa o dono da porta (AD-008) antes de toda chamada que manda o token: o stream e cada POST de `api.rs` (decisão, abrir, dispensar). Porta de outro uid ou sem LISTEN: nada é enviado e o widget mostra `Daemon parado`.
- **Reason**: Auditoria AUD-01 (2026-11-29): `widget/src/api.rs:31-52` mandava o token sem a checagem. Pergunta: "AUD-01 (furo real) ... O que fazer?" — opção escolhida: "Checar dono em todo POST (Recommended)".
- **Trade-off**: Uma leitura de `/proc/net/tcp` por clique; mesma janela entre checagem e conexão de AD-008.
- **Scope**: endurecimento-widget — WSEC-01 a WSEC-04; refina WID-36.
- **Date**: 2026-11-29
- **Status**: active

### AD-014
- **Decision**: Ack de exibição. A thread da UI do widget manda `POST /v1/requests/{id}/seen` quando põe o pedido na tela. Com cliente no stream, se nenhum `seen` chegar em 3 s contados da chegada, o daemon mostra a notificação mesmo assim. `seen` nunca resolve pedido.
- **Reason**: Auditoria AUD-08 (2026-11-29): a thread do stream mantém a conexão com a UI travada, e o pedido ficava invisível até o timeout. Pergunta: "AUD-08 ... O que fazer?" — opção escolhida: "Ack de exibição (Recommended)".
- **Trade-off**: Um widget lento demais (> 3 s) vê o pedido também como notificação; o primeiro clique decide.
- **Scope**: endurecimento-widget — WSEC-05 a WSEC-10, WSEC-25; refina D-1/WID-19 da widget-flutuante.
- **Date**: 2026-11-29
- **Status**: active

### AD-015
- **Decision**: O nome da sessão (`display_name`) e o trecho da última resposta (`snippet`) saem do daemon com os escapes de AD-006. O trecho (WID-39, RF-11), que nunca foi preenchido, é implementado nesta feature.
- **Reason**: Auditoria AUD-03 (2026-11-29). Perguntas: "o nome da sessão ... aparece cru no widget" — "Escapar o nome no daemon (Recommended)"; "o trecho da última resposta (WID-39) nunca é preenchido" — "Incluir nesta spec, escapado (Recommended)".
- **Trade-off**: `sentinel status` passa a mostrar o nome escapado; nomes só com ASCII ficam iguais.
- **Scope**: endurecimento-widget — WSEC-11 a WSEC-16; refina WID-01 e WID-39.
- **Date**: 2026-11-29
- **Status**: active; a parte do `snippet` sobre quebra de linha e tab foi substituída pela AD-047

### AD-016
- **Decision**: `widget.json` não muda: só `{x, y, collapsed}`, lido com tipos fixos (inválido → padrão), gravado com a umask do usuário. Um teste garante que arquivo corrompido ou com valores extremos não trava o widget.
- **Reason**: Auditoria AUD-06 (2026-11-29). Pergunta: "AUD-06 ... O que registrar?" — opção escolhida: "Não é risco, só AD (Recommended)".
- **Trade-off**: O arquivo fica legível por outros usuários; não contém nada além da posição da janela.
- **Scope**: endurecimento-widget — WSEC-21.
- **Date**: 2026-11-29
- **Status**: active

### AD-017
- **Decision**: AUD-02 (stream exige token antes de qualquer evento), AUD-04 (`always` bloqueado com sandbox desligado), AUD-05 (uma decisão por pedido) e AUD-07 (widget fechado ou morto nunca gera `allow`) estão corretos e não mudam; cada um ganha um teste adversarial.
- **Reason**: Auditoria de 2026-11-29 por leitura de `server.rs` (`auth`), `decision.rs`, `state.rs` (`resolve_from` sob o mutex) e `stream.rs` (`ClientGuard`). Pergunta: "AUD-02, 04, 05 e 07 estão corretos ... Como a spec deve tratar?" — opção escolhida: "AD + teste adversarial (Recommended)".
- **Trade-off**: Nenhum código muda; só testes.
- **Scope**: endurecimento-widget — WSEC-17 a WSEC-20.
- **Date**: 2026-11-29
- **Status**: active

### AD-018
- **Decision**: A auditoria do widget é a revisão focada da checklist AUD-01 a AUD-09, sem o modo completo da skill `security-audit` e sem fuzz. AUD-09 é re-checado com `ldd` dos binários de release depois das correções. Limite de clientes no stream fica de fora (só o próprio uid tem o token).
- **Reason**: Perguntas (2026-11-29): "incluir fuzz/testes adversariais automatizados?" — "Não; testes direcionados bastam (Recommended)"; "Quer o modo completo antes de fechar a spec?" — "Não, checklist basta (Recommended)".
- **Trade-off**: Cobertura igual à das auditorias anteriores; achados fora da checklist podem ficar para um ciclo próprio.
- **Scope**: endurecimento-widget — WSEC-22 e Out of Scope.
- **Date**: 2026-11-29
- **Status**: active

### AD-019
- **Decision**: Botões do widget com rótulos curtos do mockup: `Aprovar`, `Negar`, `Sempre`, `Abrir` e `×`; tooltip e nome acessível completos (`Sempre permitir: <regra>`, `Abrir sessão`, `Dispensar`). `×` só em Terminou.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Mockup + tooltip completo (Recommended)"; e "Como o mockup (Recommended)" para o `×` em Esperando você.
- **Trade-off**: O texto completo só aparece no tooltip; Esperando você deixa de ter Dispensar.
- **Scope**: widget-interface — UIW-09, UIW-10, UIW-25, UIW-26; substitui os rótulos de WID-49 e o Dispensar em Esperando você de WID-41.
- **Date**: 2026-12-02
- **Status**: active (AD-019)

### AD-020
- **Decision**: O card do pedido mostra todas as linhas do corpo atual (escapes e cortes de AD-006, `Novo conteúdo:`, `⚠ fora do sandbox`) num bloco monoespaçado.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Bloco mono com o corpo inteiro (Recommended)".
- **Trade-off**: Edit/Write ocupam mais altura que o mockup.
- **Scope**: widget-interface — UIW-07, UIW-08.
- **Date**: 2026-12-02
- **Status**: active (AD-020)

### AD-021
- **Decision**: O alfinete do cabeçalho liga e desliga o sempre no topo de AD-012; o estado fica no `widget.json` e começa ligado.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Liga/desliga sempre no topo (Recommended)".
- **Trade-off**: Um campo a mais no `widget.json`.
- **Scope**: widget-interface — UIW-21, UIW-22.
- **Date**: 2026-12-02
- **Status**: active (AD-021)

### AD-022
- **Decision**: O ponto do cabeçalho mostra a conexão com o daemon: azul conectado; cinza com `Daemon parado` quando cai.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Conexão com o daemon (Recommended)".
- **Trade-off**: Nenhum.
- **Scope**: widget-interface — UIW-20.
- **Date**: 2026-12-02
- **Status**: active (AD-022)

### AD-023
- **Decision**: A pílula mostra só as contagens diferentes de zero, com singular/plural, e `Nenhuma sessão` quando não há pendente nem rodando.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Regra do mockup (Recommended)".
- **Trade-off**: Muda o texto de WID-44.
- **Scope**: widget-interface — UIW-14, UIW-15; substitui o texto de WID-44.
- **Date**: 2026-12-02
- **Status**: superseded by AD-036 (a pílula passou a contar também esperando e terminou)

### AD-024
- **Decision**: A janela expandida tem 340 px de largura.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "340 px como o mockup (Recommended)".
- **Trade-off**: 30 px a mais na tela.
- **Scope**: widget-interface — Substitui os ~310 px de WID-42.
- **Date**: 2026-12-02
- **Status**: superseded by AD-042

### AD-025
- **Decision**: `sentinel-widget --capture <estado> <arquivo.png>` renderiza a janela com dados fixos num PNG em escala 2, sem daemon, para comparar com o mockup.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Modo de captura no widget (Recommended)". A captura de tela do Wayland foi recusada no spike de AD-012.
- **Trade-off**: Código de teste dentro do binário do widget.
- **Scope**: widget-interface — UIW-30.
- **Date**: 2026-12-02
- **Status**: active (AD-025)

### AD-026
- **Decision**: O widget e o `.desktop` do autostart usam o ícone desenhado pelo dono (`docs/assets/icone-sentinel.svg` e `icone-sentinel-128.png`), sem redesenho. Não há ícone de bandeja.
- **Reason**: Pergunta (2026-11-30/12-02) sobre o mockup do redesenho do widget: "Incluir ícone do app"; o dono enviou o desenho em 2026-12-02.
- **Trade-off**: Ícone colorido, não simbólico.
- **Scope**: widget-interface — UIW-27 a UIW-29.
- **Date**: 2026-12-02
- **Status**: superseded by AD-066

### AD-027
- **Decision**: O "Sempre permitir" (linha na notificação, botão e `can_always` do daemon) usa uma única regra, `render::always_rule`, que exige a primeira sugestão `addRules`/`allow` e no máximo 120 caracteres visíveis. O daemon não aceita `always` para uma regra que a notificação não mostrou inteira.
- **Reason**: Code review do Tech Lead no PR #24 (2026-12-06): a regra estava em três cópias e `can_always` não aplicava o limite de 120, então o botão o daemon podiam aceitar o que a linha não mostrava (SEC-15/17/18).
- **Trade-off**: "Sempre permitir" deixa de existir para regras longas; o dono decide caso a caso com Aprovar.
- **Scope**: widget-interface — SEC-15, SEC-17, SEC-18, PR #24.
- **Date**: 2026-12-06
- **Status**: active (AD-027)

### AD-028
- **Decision**: "Abrir" (RF-17, `POST /v1/sessions/{id}/open`) tenta, nesta ordem: (1) no X11, foca a janela do processo pelo `_NET_WM_PID`; (2) quando a sessão roda dentro do Orca, ativa o worktree, lendo `ORCA_WORKTREE_ID` em `/proc/<pid>/environ` ou casando o diretório da sessão com os caminhos de `worktree ps --json`; (3) abre um terminal com `claude --resume <id>`, **apenas quando o processo original do Claude é conhecido e não existe mais**; (4) nos demais casos, avisa que a sessão não abriu e copia o diretório. Estende AD-003.
- **Reason**: Pedido do dono em 2026-12-06 (`b26021c`, `5df4004`): o botão tinha que abrir de verdade, não só entregar o diretório. No Wayland o compositor não deixa um app focar janela de outro; o deep link `claude://` não serve porque o Claude Desktop só resolve ids `local_*`/`cse_*` e as sessões chegam como UUID.
- **Como o processo do Claude é conhecido (passo 3)**: o hook é descendente do `claude`, então a cadeia de ancestrais existe com certeza enquanto ele roda. O hook sobe a própria cadeia, no máximo 16 níveis, até o primeiro processo com `comm == "claude"` (critério positivo: `env`, `timeout` e `mise` também não são shell, então "primeiro não-shell" erra) e manda esse PID e o `starttime` (campo 22 de `/proc/<pid>/stat`). O daemon não confia no que recebe: na chegada relê `/proc/<pid>/stat`, confere `comm == "claude"` e o `starttime`, e só então guarda os dois na sessão. Divergência ou PID ausente deixa a sessão sem PID. Um hook antigo, que manda o PID do shell, falha na conferência e cai em sem PID, o lado seguro. A busca roda na chegada porque, no clique, o shell do hook já morreu; o `Abrir` usa o valor guardado. Conferido no host pelo Dev II em 2026-12-06: o Claude Code é um binário ELF nativo (o `claude.exe` do pacote npm), os processos aparecem com `comm == "claude"` e o `starttime` é legível no campo 22 de `/proc/<pid>/stat`. Para uma instalação via `node`, em que o `comm` seria `node`, o fallback documentado é o basename de `/proc/<pid>/exe` ou `argv[0] == claude`; ele só entra no código com uma emenda desta AD.
- **Quando o processo conta como vivo**: apenas se `/proc/<pid>` existe, `comm` é `claude` e o `starttime` é o guardado. O `starttime` cobre o reuso de PID: mesmo número com outro processo não é a sessão. Fora disso, o processo conta como terminado, e o resume é permitido. Sem PID guardado, não há resume: cai no aviso com o diretório copiado. O PID do shell não prova nada e nunca é guardado.
- **Estado do código (d027951)**: o hook ainda manda `parent_id()` (`src/hook.rs`), e o `src/focus.rs` decide por `claude_pid.is_none_or(pid_is_gone)` sobre esse PID cru; o teste `a_gone_claude_process_may_be_resumed` prova esse comportamento antigo. O PR de acompanhamento implementa a regra acima (subida no hook, conferência no daemon) com os testes da seção do Abrir em `design.md`.
- **Decisão do Tech Lead (2026-12-06) — regra do resume, forma b**: o hook sobe a cadeia e manda o PID do `claude` com o `starttime`; o daemon confere e só então guarda. Escolhida sobre a forma a (o daemon sobe a cadeia do PID do hook) porque na forma a o daemon dependeria de o hook ainda estar vivo; o hook, descendente do `claude`, sempre tem a cadeia. Sem PID ou sem certeza não há resume.
- **Limites do passo 3**: o terminal é só o `gnome-terminal`; o `x-terminal-emulator` não entende as opções usadas (dívida 2 do `tasks.md`). O id só entra com `[A-Za-z0-9._-]` e o diretório e o id vão como argumentos separados.
- **Decisão do Tech Lead (2026-12-06) — processos do CLI do Orca**: quando o CLI sai, o daemon não mata nada: para de ler depois de 200 ms e solta a thread leitora. No timeout de 5 s, mata só o filho direto (o PID do CLI), não o grupo; o `process_group(0)` sai de `src/focus.rs`. Motivo: o CLI pode abrir o app do Orca, e o `kill` do grupo arriscava derrubá-lo ou nunca o alcançava. Efeito aceito: um neto que segure o stdout (o `sleep 60` do teste) pode sobreviver. O teste do neto continua: o `Abrir` volta no prazo.
- **Trade-off**: Uma sessão viva fora do Orca não abre por clique; ela cai no aviso. O caminho do terminal precisa do `gnome-terminal`.
- **Scope**: widget-interface — UIW-42; estende AD-003 (RF-17).
- **Date**: 2026-12-06
- **Status**: active (AD-028); aprovada pelo Tech Lead em 2026-12-06; refinada pela AD-048 para sessões do Orca

### AD-029
- **Decision**: Com o alfinete ligado, o widget também trava a posição da janela: a região arrastável do cabeçalho e a pílula recolhida não têm `GtkWindowHandle` e não respondem ao arraste. O sempre no topo de AD-021 continua.
- **Reason**: Pedido do dono em 2026-12-06 (`e17328b`, `1447b9f`): o alfinete devia fixar a janela onde ela está, não só mantê-la por cima. Estende AD-021.
- **Trade-off**: Com o alfinete ligado a janela não se move; a pílula recolhida arrasta só com ele desligado. Como o alfinete começa ligado (AD-021), numa instalação nova a janela começa travada. Efeito: numa instalação nova o widget não arrasta até o dono desligar o alfinete, e o WID-42 do `widget-flutuante` (arrastar a pílula) passa a valer só com o alfinete desligado.
- **Scope**: widget-interface — UIW-21; estende AD-021.
- **Date**: 2026-12-06
- **Status**: active (AD-029); aprovada pelo Tech Lead em 2026-12-06

### AD-030
- **Decision**: O `×` do cabeçalho encerra o processo do widget e, antes de sair, grava `x`, `y`, `collapsed` e `pinned` no `widget.json`. Ele não derruba o daemon nem o serviço, que são outro processo. Fica distinto do `×` do card, que só dispensa a sessão (Dispensar, WID-41).
- **Reason**: Pedido do dono em 2026-12-06 (`e17328b`): faltava um jeito de fechar o widget sem matar o daemon.
- **Trade-off**: Duas janelas com um `×` cada exigem tooltip e nome acessível distintos: `Fechar o widget` no cabeçalho e `Dispensar` no card.
- **Scope**: widget-interface — UIW-43; AD-019 continua valendo para o `×` do card.
- **Date**: 2026-12-06
- **Status**: active (AD-030); aprovada pelo Tech Lead em 2026-12-06

### AD-031
- **Decision**: O widget é instância única: uma janela por processo. Relançar o binário apresenta a janela existente (`active_window().present()`) em vez de abrir uma segunda.
- **Reason**: Pedido do dono em 2026-12-06 (`e17328b`): a segunda instância trazia handlers duplicados de `_NET_WM_STATE`, e o alfinete de uma janela passava a divergir do `widget.json` por causa da outra.
- **Trade-off**: Não há duas janelas na mesma sessão gráfica; quem quiser ver duas sessões usa uma janela só.
- **Scope**: widget-interface — a janela e o ciclo de vida em `widget/src/ui.rs`; AD-021 e AD-029 passam a ter um único dono do estado.
- **Date**: 2026-12-06
- **Status**: active (AD-031); aprovada pelo Tech Lead em 2026-12-06

### AD-032
- **Decision**: Meta de memória do widget: a versão leve (`GSK_RENDERER=cairo` com o GL do GDK desligado) passa a ser o padrão do widget, numa spec de correção nova, com opção para voltar ao modo normal. Meta da versão leve: memória própria (Anonymous) ≤ 25 MB e RSS ≤ 80 MB, medidas com `dev/perf/` no desktop, ociosa ou com até 3 sessões. A meta é provisória e será revista depois do soak de 2 h da versão leve, que é critério de entrega da correção. A meta anterior de 80 MB de RSS (`widget-flutuante`) fica substituída por esta.
- **Reason**: Decisão do dono sobre a proposta da conclusão do spike (T11: qual a meta de memória do widget e se a versão leve vira o padrão), recomendada pelo Tech Lead.
- **Trade-off**: Desenho por software; nada medido no GTK 4.16+ nem em GPU integrada.
- **Scope**: widget-performance (T12) e a próxima spec de correção.
- **Date**: 2026-12-06
- **Status**: active (AD-032); decisão do dono, passada pelo Tech Lead em 2026-12-06
- **Atualização (2026-12-13, Tech Lead): LEVE-12 fechado**
  - **Meta de uso real mantida**: Anonymous ≤ 25 MB e Rss ≤ 80 MB (deixa de ser provisória quanto ao LEVE-12).
  - **Noite de uso real** (widget instalado, PID 6111, aberto em 12/12 às 12:08): Anonymous de 14924 para 14940 KiB, swap de 1496 KiB constante, Rss de 45876 para 45792 KiB, +0,00 MB/h. Ressalvas: só 6 leituras entre 16:46 e 20:31 (3h45), com lacuna de 17:16 a 19:01 porque a coleta caiu; o PC parou depois das 20:55; uso leve (39 eventos no log do daemon entre 16:46 e 20:55). Números em `measurements.md` (`widget-leve`).
  - **Critério do contêiner sintético** (teste de regressão, não meta de uso): com texto variado, platô com inclinação abaixo de 0,2 MB/h na última hora de uma corrida de 3 h e Anonymous ≤ 40 MB, as duas medidas em Anonymous + Swap (MB = 1024 KiB). Carga de referência (a corrida (A) da rodada 3, por 3 h): `PERF_IMAGE=noble-ht dev/perf/container.sh --growth <widget> --mode real --text varied --round 6 --speed 5 --notifier --pause-every 2400 --pause-secs 240 --smaps --minutes 180 --interval 5`. Linha de base (13/12, v0.1.1): +0,04 MB/h na última hora, fim em 38416 KiB (37,5 MB), pico de 38852 KiB (37,9 MB). Com 9 MB em swap nessa corrida, a Anonymous sozinha marca +0,28 MB/h na última hora (pico de 31,8 MB); ver `measurements.md` (`widget-leve`).
  - **Reabertura**: o LEVE-12 reabre se o uso real passar de 25 MB em Anonymous + Swap (confirmado pelo Tech Lead em 13/12; só a Anonymous cai quando há swap).

### AD-033
- **Decision**: O repositório `MrWillian/sentinel` vai ficar público e o código é licenciado sob Apache-2.0 (`LICENSE`, `license` nos dois `Cargo.toml`, uma linha no README), sem cabeçalho de licença em cada arquivo. O instalador baixa o release anonimamente. Tornar o repositório público é ação do dono.
- **Reason**: Dono (2026-12-07), passado pelo Tech Lead: distribuição do instalador de produção, opção "repositório público", e licença Apache-2.0.
- **Trade-off**: Todo o histórico, as PRs, as issues e os comentários ficam públicos; a varredura de `dev/audit-publicacao.sh` vem antes.
- **Dados expostos**: Dono (2026-12-07), sobre o relatório da varredura: o e-mail dos commits e o caminho do home que aparece em `.specs/` podem ficar públicos, sem reescrever o histórico; os documentos de negócio que estão fora do git continuam fora e não entram em nenhum commit; `docs/PRD Instalador de producao.md` entra no repositório, sem mudança, no PR da fase 5.
- **Scope**: projeto inteiro; instalador-producao — PROD-41 a PROD-47.
- **Date**: 2026-12-07
- **Status**: active (AD-033)

### AD-034
- **Decision**: O `sentinel` de release é um binário estático (`x86_64-unknown-linux-musl`) e o `sentinel-widget` é dinâmico (glibc 2.34 no máximo, GTK 4.8 e libadwaita 1.2 no mínimo). O instalador testa o widget com `ldd -r` e, se o host não o carrega, instala só o `sentinel` e diz o que falta.
- **Reason**: O `sentinel` precisa rodar em qualquer Linux x86_64; o widget depende de GTK, que não se liga estaticamente. A carga real em ubuntu:22.04 (GTK 4.6, libadwaita 1.1) funcionou, então o teste de carga decide, não a versão.
- **Trade-off**: Em hosts onde a carga falha, o instalador não instala o widget e diz o que falta. Abaixo de GTK 4.8 e libadwaita 1.2 o widget pode carregar, mas não é suportado.
- **Scope**: instalador-producao — PROD-03, PROD-04, PROD-26
- **Date**: 2026-12-09
- **Status**: active (AD-034)

### AD-035
- **Decision**: Cada release tem dois arquivos: `sentinel-vX.Y.Z-x86_64-linux.tar.gz` (os dois binários) e `SHA256SUMS`. A tag `vX.Y.Z` precisa ser igual à `version` dos dois `Cargo.toml`. O workflow `release.yml` confere a versão, empacota, roda a aceitação em contêineres limpos e só então publica; só o job `publish` escreve. O script `install-release.sh` baixa só por https e confere o SHA-256 antes de extrair.
- **Reason**: Pedidos do dono e do Tech Lead (2026-12-07 a 2026-12-09): instalação por um comando, verificável, sem Docker.
- **Trade-off**: A primeira tag e o release são ação do dono; nada publica sem ela.
- **Scope**: instalador-producao — PROD-01, PROD-02, PROD-05, PROD-06, PROD-07
- **Date**: 2026-12-09
- **Status**: active (AD-035)

### AD-036
- **Decision**: A pílula recolhida conta `pendente · rodando · esperando · terminou`, só as partes diferentes de zero, nessa ordem (a mesma da lista). Só `pendente(s)` flexiona; `rodando`, `esperando` e `terminou` são nomes de estado e ficam invariáveis (`2 terminou`). `Nenhuma sessão` aparece só quando não há sessão visível; `dispensada` não conta. Tom: aviso com pendente, sucesso com rodando sem pendente, destaque (`Accent`, o mesmo do rótulo "Esperando você") quando só há esperando, e neutro quando só há terminou. **A pílula nunca corta dentro de uma parte.** Quando o texto completo não cabe, ela tira partes inteiras, da menos importante para a mais importante: primeiro `terminou`, depois `rodando`; `pendente` e `esperando` nunca saem, porque são as que pedem ação. O texto completo vai para o tooltip da pílula, e o `…` só aparece se `pendente` e `esperando` sozinhos ainda passarem do limite. Decisão do Tech Lead em 2026-12-09, que substitui a ideia anterior de reticências no fim do texto completo.
- **Reason**: Bug relatado pelo dono e decisão dele ("Contar esperando e terminou", ex.: `1 esperando · 2 terminou`), aprovada pelo Tech Lead em 2026-12-09. A regra anterior (AD-023) só olhava pendente e rodando, então uma sessão aberta em Esperando você ou Terminou fazia a pílula dizer `Nenhuma sessão`. As reticências no fim, sozinhas, escondiam justamente a contagem de terminadas sempre que as quatro partes apareciam.
- **Limite medido**: o Tech Lead fixou 340 px, a largura da janela expandida, e falou em 40 caracteres. Medido no host **com o `style.css` carregado** (o padding `8px 12px` e a borda de 1 px da `.pill` contam): 39 caracteres dão 362 px, 38 → 354, 37 → 346, e **36 cabe em 340**. O código usa 36 (`model::PILL_BUDGET_CHARS`), não 40, para respeitar de fato os 340 px; reportado ao Tech Lead. Sem o `style.css`, a mesma pílula subestima a largura em ~26 px, e é por isso que o teste de host carrega o arquivo. O teto de caracteres é o que garante os 340 px mesmo sem a escada (o view corta o resto com `…`); a escada existe porque a regra proíbe cortar dentro de uma parte, e sem ela o corte por caractere cairia no meio de `terminou` ou de `esperando`.
- **Trade-off**: A pílula fica mais larga do que a versão de duas contagens, e com as quatro partes em números de um dígito (`1 pendente · 2 rodando · 1 esperando · 3 terminou`, 49 caracteres) a de terminadas já sai da pílula e fica só no tooltip. Uma sessão com pedido pendente conta como pendente e não como esperando, porque o modelo já a move para `pede_permissao`.
- **Scope**: widget-interface — UIW-14, UIW-15; substitui o texto da AD-023.
- **Date**: 2026-12-09
- **Status**: active (AD-036); a parte `terminou` (contagem, escada de corte e tom) substituída pela AD-051

### AD-037
- **Decision**: O widget usa **uma conexão X11 só**, aberta na primeira necessidade e guardada no processo (`widget/src/x11.rs`), no lugar de abrir e fechar uma a cada `set_above`, `place` e `current_origin`. Essa mesma conexão serve para enviar (`place`, `set_above`) e para observar `PropertyNotify` de `_NET_WM_STATE` na própria janela, por um `unix_fd_add_local` do glib. **Os timers foram removidos**: o pedido ao pin sai quando o pin muda, no map, no foco e no `is-active`, e é reenviado só quando a propriedade chega sem o `ABOVE` que o pin pede. A decisão reenviar-ou-não é a função pura `x11::pin_action(has_above, pinned)`.
- **Reason**: Bug do dono (2026-12-10): com o alfinete ligado a janela travava a posição mas não ficava por cima. Diagnóstico em 2026-12-11 na sessão dele (GNOME Wayland, widget via XWayland, PID 6371): o Mutter aceita o `_NET_WM_STATE_ABOVE` para aquela janela (a mesma mensagem, vinda de um cliente C ou do `wmctrl`, aplica na hora), mas nenhuma mensagem do widget chegava à raiz. O processo aberto pelo autostart às 21:08 já tinha começado sem o `ABOVE` com `pinned:true`, e processos abertos depois aplicavam o `ABOVE`. A causa era invisível porque todos os erros daquele caminho eram descartados (`let Ok(..) else { return; }` e `let _ =`). As escadas de timers (50/400/1200 ms no map, 0/120/500 ms no clique, 0/60/300 ms no `is-active`) já eram uma tentativa de adivinhar o mesmo problema.
- **O pin espera a janela estar gerenciada**: pela EWMH, um `_NET_WM_STATE` enviado antes de o WM tomar a janela é ignorado em silêncio, e no autostart a janela abre sem foco, então nenhuma regravação viria corrigir. A seleção de `PROPERTY_CHANGE` vai no `realize` (um `PropertyNotify` de uma propriedade não selecionada não chega), e o pin só sai quando o ICCCM `WM_STATE` existe — a notificação dele é o gatilho do próximo passo, não um atraso.
- **Log**: os erros e os reenvios vão para `~/.local/state/sentinel/widget.log`, com rotação em 256 KiB (`widget.log` → `widget.log.1`), e **não** para stderr: o autostart abre o widget com o stdio em `/dev/null`, e foi por isso que o caso do dono nunca apareceu em log nenhum. Registram-se a falta de xid, a falha de `connect`, o erro de `send_event` e cada pedido de `ABOVE` (e de remoção) enviado — além de a janela ainda não gerenciada, uma vez por janela. Falha de leitura de estado deixa tudo como está, em vez de mandar às cegas. Se a conexão cair, ela é reaberta com espera dobrando de 1 s até 30 s, e cada falha fica no log.
- **Drenar a fila**: um pedido com resposta faz o x11rb ler o socket e enfileirar qualquer evento que tenha chegado antes da resposta. O fd então não fica mais legível, o watch do glib não dispara, e o evento ficaria parado até outro tráfego — exatamente o instante em que o Mutter regrava `_NET_WM_STATE` ao focar. Por isso cada chamada agenda uma drenagem no laço principal (`idle_add_local_once` → `dispatch_events`), e o teste de host prova que um evento enfileirado durante a resposta chega ao handler.
- **Reconectar restaura a seleção**: a seleção de `PROPERTY_CHANGE` é por conexão, então a conexão nova não observa nada. O xid observado é guardado, e toda reconexão (no caminho preguiçoso e no retry) refaz a seleção e reaplica o pin. Uma conexão só é derrubada por `ConnectionError`; um erro de protocolo (`BadWindow`, `BadMatch`) é daquele pedido e a conexão continua saudável, com a seleção que o watch depende.
- **Restore da posição pelo mesmo gatilho**: `place` no map pode rodar antes de o WM gerenciar a janela, e o restore se perde. A reposição usa a mesma notificação do `WM_STATE`, uma vez, lendo antes de mover, com `x11::position_needs_restore` (tolerância de 2 px para a moldura do WM). Depois disso o widget não mexe mais na posição, para não brigar com o dono que mover a janela.
- **Trade-off**: o widget passa a manter um fd do X11 aberto e uma seleção de `PROPERTY_CHANGE` na própria janela (a seleção de eventos do X11 é por cliente, então a do GDK não é afetada). Um `PropertyNotify` que chegue entre a leitura do estado e o envio pode gerar um segundo pedido idempotente; o modo `ADD`/`REMOVE` do EWMH foi feito para isso.
- **Scope**: widget-interface — UIW-14; estende AD-021 e AD-029.
- **Date**: 2026-12-11
- **Status**: active (AD-037); aprovada pelo Tech Lead em 2026-12-11
- **Nota (2026-12-13, Tech Lead)**: o autostart **não** abre o widget com o stderr em `/dev/null`, ao contrário do que o item "Log" diz. No GNOME ele chega ao journal do usuário (`journalctl --user -g sentinel-widget`). Quem usa `/dev/null` é o widget aberto pelo `sentinel install`. O `widget.log` continua sendo o destino das falhas; nenhum código mudou.

### AD-038
- **Decision**: O widget lê a chave `widget_renderer` do `~/.config/sentinel/config.json`, com os valores `leve` (padrão) e `padrao`, e escreve no stderr, uma vez, quando a janela é mapeada, `sentinel-widget: renderer=<tipo do renderer do GTK> modo=<leve|padrao>`, com ` aviso=renderer-ignorado` no fim quando o modo é `leve` e o renderer não é `GskCairoRenderer`.
- **Reason**: AD-032 pede a versão leve como padrão "com opção para voltar ao modo normal". A linha do log mostra um GTK que ignore as variáveis antes de isso aparecer só no consumo de memória (Tech Lead, revisão da spec `widget-leve`).
- **A chave**: arquivo ausente, JSON inválido, tipo errado ou outro valor dão `leve`. A chave é lida à parte do `Config` do daemon e não muda as chaves dele. `SENTINEL_WIDGET_RENDERER` (`leve` ou `padrao`) vence a chave e existe para teste; um `GSK_RENDERER` diferente de `cairo` vence os dois e dá `padrao`, porque desligar o GL desfaria a escolha do usuário.
- **Trade-off**: A chave só vale na próxima abertura do widget. A linha vai só para o stderr: no autostart do GNOME ela chega ao journal do usuário (`journalctl --user -g sentinel-widget`), em outros desktops o destino pode ser outro, e o widget aberto pelo install usa `/dev/null`.
- **Scope**: widget-leve — LEVE-01, 06 a 09, 22 e 23; `src/config.rs` (`WidgetRenderer`) e `widget/src/env.rs`. A meta de memória é a da AD-032.
- **Date**: 2026-12-13
- **Status**: active (AD-038)

### AD-039
- **Decision**: O dono mantém a meta de memória do widget leve depois do soak: **25 MB de Anonymous (mais swap) e 80 MB de Rss**, no uso real.
- **Reason**: Dono (2026-12-13), em resposta à proposta do LEVE-15, passada pelo coordenador.
- **Trade-off**: A meta vale para o uso real; o texto sintético muito variado, em contêiner, fica acima dela.
- **Scope**: widget-leve — LEVE-15. Confirma a meta da AD-032 e diz que os 25 MB contam a Anonymous mais o swap.
- **Date**: 2026-12-13
- **Status**: active (AD-039); decisão do dono

### AD-040
- **Decision**: O cartão de sessão segue o mockup dos botões embaixo, mas `Esperando você` continua sem `×`, e cores e fonte seguem o tema do sistema.
- **Reason**: Pergunta do Dev III (2026-12-13), decidida pelo dono e passada pelo PM: "O mockup desenha o × também no cartão de Esperando você ... Recomendo continuar sem. Junto: as cores e a fonte do mockup não entram" — resposta: "\"Esperando você\" continua sem × ; cores e fonte seguem o tema do sistema".
- **Trade-off**: O cartão do produto difere do mockup nesses dois pontos.
- **Scope**: widget-ajustes — AJU-01; mantém AD-019.
- **Date**: 2026-12-13
- **Status**: active (AD-040); a parte de cores do tema substituída pela AD-049; o `×` de Esperando você e a fonte continuam; os botões embaixo não valem para `Terminou` (AD-050)

### AD-041
- **Decision**: O cartão mostra o final da saída da sessão em até 2 linhas, com `…` no começo. O corte e os escapes do daemon não mudam.
- **Reason**: Pergunta do Dev III (2026-12-13), decidida pelo dono e passada pelo PM: "Qual pedaço da saída aparece nas 2 linhas?" — resposta: "As 2 linhas mostram o final da resposta, com … no começo".
- **Trade-off**: O começo do trecho fica oculto. Difere do "cortada com …" no fim que o PRD sugeria.
- **Scope**: widget-ajustes — AJU-02.
- **Date**: 2026-12-13
- **Status**: active (AD-041); não vale para `Terminou` (AD-050)

### AD-042
- **Decision**: Com o Pin desligado a janela é redimensionável. 340 × 620 é o tamanho inicial e o mínimo é 340 × 360. O tamanho é salvo num arquivo próprio, `widget-size.json` (`width`, `height`); o `widget.json` não muda. A entrega depende de um teste técnico de redimensionamento.
- **Reason**: PRD Ajustes de uso do widget (AJU-06, AJU-07), aprovado pelo dono. Pergunta do Dev III (2026-12-13), decidida pelo dono e passada pelo PM: "Tamanho mínimo da janela" — resposta: "340 de largura por 360 de altura".
- **Trade-off**: Um arquivo a mais no diretório de estado; a largura não encolhe abaixo de 340 px. O arquivo separado existe porque o `widget.json` usa `deny_unknown_fields`: campos novos nele fariam um widget 0.1.1, num downgrade, perder posição, modo e Pin (revisão do Tech Lead, 2026-12-13).
- **Scope**: widget-ajustes — AJU-06, AJU-07, AJU-10; substitui AD-024; AD-016 continua valendo para o `widget.json`.
- **Date**: 2026-12-13
- **Status**: active (AD-042)

### AD-043
- **Decision**: A expiração de `Terminou` (2 minutos com o widget expandido) fica só no widget e só em memória. O daemon, o `sentinel status` e a notificação não mudam. Reaberto o widget, a sessão terminada volta por mais 2 minutos.
- **Reason**: Design delegado pelo PRD: só o widget sabe se está recolhido (AJU-04). Pergunta do Dev III (2026-12-13), decidida pelo dono e passada pelo PM: reabertura — resposta: "A sessão terminada pode voltar por mais 2 minutos ao reabrir; nada de sessões em disco".
- **Trade-off**: `sentinel status` continua listando sessões que o widget já tirou.
- **Scope**: widget-ajustes — AJU-03 a AJU-05.
- **Date**: 2026-12-13
- **Status**: active (AD-043)

### AD-044
- **Decision**: A meta de memória de AD-032 (25 MB própria, 80 MB residente) vale no tamanho inicial 340 × 620. O teste de redimensionamento mede a janela maximizada e mostra o número antes de seguir.
- **Reason**: Pergunta do Dev III (2026-12-13), decidida pelo dono e passada pelo PM: "A meta de memória ... vale só no tamanho inicial?" — resposta: "vale só no tamanho inicial; o teste de redimensionamento mede maximizado e mostra o número antes de seguir".
- **Trade-off**: Sem teto para janelas grandes.
- **Scope**: widget-ajustes — AJU-09; refina AD-032.
- **Date**: 2026-12-13
- **Status**: active (AD-044)

### AD-045
- **Decision**: O cartão reserva **sempre duas linhas** para o trecho da saída, mesmo quando o texto cabe em uma. A altura do `TailText` é `2 × altura de linha` em qualquer largura; um texto curto deixa a segunda linha vazia. O `<Estado> · <tempo>` continua em uma linha, mas só aparece quando a sessão **não tem saída nenhuma**, como antes.
- **Reason**: Decisão do dono em 2026-12-13, no item dos ajustes de uso: "Reserva 2 linhas sempre (novo AD)". O cartão com uma linha ficava 19 px mais baixo que os vizinhos de duas (98 contra 117 px medidos), o que deixa a lista irregular. O AC 8 da spec dizia o contrário, e por isso a mudança entrou como AD em vez de ajuste silencioso.
- **Trade-off**: Um cartão com saída de uma linha mostra espaço vazio na segunda. O cartão fica mais alto do que precisaria nesse caso. A memória com saídas longas foi medida na T14 (11,9 MB anônima, 57,3 MB RSS, dentro da meta de AD-032); a memória com saída curta não foi medida.
- **Scope**: widget-ajustes — AJU-02; substitui o AC 8 da P1 (o texto passa a exigir duas linhas sempre) e refina o "1 ou 2 linhas" do `design.md`.
- **Date**: 2026-12-13
- **Status**: active (AD-045); não vale para `Terminou` (AD-050)

### AD-046
- **Decision**: Enquanto o projeto estiver em pré-1.0, um comportamento novo visível ao dono sobe o **minor** (`0.x.0`) e só uma correção sobe o **patch** (`0.x.y`). A versão vive nos dois `Cargo.toml` (`sentinel` e `sentinel-widget`) e no `Cargo.lock`; a tag `vX.Y.Z` precisa ser igual a ela, como a AD-035 já exige.
- **Reason**: Decisão do dono em 2026-12-13, passada pelo Tech Lead: a entrega dos ajustes de uso do widget (expiração de `Terminou`, janela redimensionável com tamanho gravado, cartão com `Abrir` embaixo e saída em duas linhas) mudou o que o dono vê, e a `main` estava publicada como `0.1.1`. A regra evita decidir o número caso a caso.
- **Trade-off**: Entre a `v0.1.1` e a `v0.2.0` vão 72 commits, então uma versão pré-1.0 pode acumular bastante mudança. Também não há `1.0.0` previsto: enquanto a regra valer, o major fica parado em 0.
- **Scope**: projeto inteiro; refina a AD-035 (que trata do empacotamento e da tag) e define como escolher o número.
- **Date**: 2026-12-13
- **Status**: active (AD-046)

### AD-047
- **Decision**: No resumo da sessão (`snippet`), cada sequência de espaços, quebras de linha e tabs vira um espaço, sem espaço sobrando nas pontas, antes do corte de 200 caracteres; os demais escapes de AD-006 continuam. Um `Stop` cuja resposta final, sem os espaços das pontas, é exatamente `NO_REPLY` (também quando vem do transcript) deixa a sessão sem `snippet`, não gera notificação de status e fecha a notificação de status anterior da sessão, se ainda estiver na tela. Nome, comandos, pedidos de permissão e o corpo das outras notificações não mudam.
- **Reason**: Decisões do dono em 2026-12-17, registradas no PRD "Resumo da sessão limpo" (RES-01 a RES-03): o resumo mostrava `\n` literal e respostas que eram só `NO_REPLY`.
- **Trade-off**: Os parágrafos se perdem no resumo, e o Sentinel passa a conhecer uma convenção do Orca. Fechar a notificação anterior (decisão do dono em 2026-12-18) tira da tela um aviso que o dono ainda não leu, por exemplo um aviso de espera.
- **Scope**: resumo da sessão — substitui a AD-015 só para o `snippet` (quebra de linha e tab); o nome da sessão segue a AD-015.
- **Date**: 2026-12-17
- **Status**: active (AD-047)

### AD-048
- **Decision**: O hook grava a origem da sessão a cada evento e o daemon a guarda na sessão como `{kind, id, target}`; só `kind = "orca"` existe hoje, com `id` igual a `ORCA_WORKTREE_ID` e `target` igual a `ORCA_PANE_KEY`. Sessão com origem Orca abre sempre no Orca: sem foco de janela X11, sem `gnome-terminal` e sem `claude --resume`, com o processo do Claude vivo ou morto. O daemon confere que o worktree existe (`worktree show`), ativa-o (`worktree activate`) e, com o Claude vivo e o `target` conhecido, mostra o terminal exato (`terminal switch`, só se a T12 de `abrir-origem` provar que funciona). Com o Claude morto abre só o worktree. Worktree que não existe mais ou arquivado: aviso com o motivo, sem terminal. Um evento em que o hook não achou o claude não apaga a origem guardada (só apaga quando o claude foi achado e nenhuma marca do Orca existe). Sessão sem origem (de fora do Orca, ou aberta antes desta versão e que ainda não mandou outro evento) segue a AD-028. O aviso só com o caminho é o último recurso e sempre diz o motivo. O id do worktree vai ao CLI do Orca só como argumento depois de `id:`, nunca dentro de script.
- **Reason**: Decisão do dono em 2026-12-18, pedida pelo PM. A AD-028 lia `ORCA_WORKTREE_ID` em `/proc/<pid>/environ` no clique; com o Claude morto a leitura falha e o `Abrir` caía num terminal avulso com `claude --resume`, que o dono não quer para sessão do Orca.
- **Trade-off**: A origem só existe depois do primeiro evento do hook depois da atualização; até lá a sessão segue a AD-028. Chats de bots do Orca não trazem `ORCA_WORKTREE_ID`, então o worktree sai do diretório no clique (o mais profundo que o contém). Retomar com `claude --resume` deixa de existir para sessão do Orca e fica como ação separada, sem botão agora. O terminal exato só entra se o CLI do Orca fizer o que a documentação diz.
- **Scope**: abrir-origem (`.specs/features/abrir-origem/`) — refina a AD-028 (passos 1 a 3 não valem para sessão do Orca); estende AD-003 (RF-17).
- **Date**: 2026-12-18
- **Status**: active (AD-048); aprovada pelo dono em 2026-12-21; mudanças confirmadas pelo dono em 22/12 (AD-067)

### AD-049
- **Decision**: O widget usa uma paleta própria, derivada do ícone (violeta escuro, ciano e âmbar), em tema claro e escuro, escolhidos pelo tema do sistema. Os valores são os do mockup `docs/assets/redesign-widget-v3.html`: fundo escuro `#1b1035` → `#241653` → `#2e0f3f`, fundo claro `#f6f4ff` → `#ebe7ff`, âmbar `#ffb648`, ciano `#5ad1ff` (escuro) e `#0b6690` (claro), verde-água `#2fd7c4` (escuro) e `#0c6f63` (claro). A fonte continua a do sistema e o ícone do app não muda (AD-026). [O trecho sobre o ícone foi substituído pela AD-066; a paleta continua valendo.]
- **Reason**: PRD "Redesign do widget (v3)", V3-01, aprovado pelo dono em 2026-12-17 e repassado pelo PD. O PRD diz que vale sobre o UI-05 do PRD Interface do widget ("segue o tema do sistema, sem cores fixas") e sobre a parte de cores da AD-040 ("cores e fonte seguem o tema do sistema"), que o PRD v3 troca por paleta própria.
- **Trade-off**: As cores deixam de vir do tema Adwaita, então o contraste AA passa a ser responsabilidade do widget e é conferido no spike (V3NF-02). Um tema do sistema com acento diferente não muda mais as cores do widget.
- **Scope**: widget-redesign-v3 — V3-01; substitui UI-05 (UIW-17 de widget-interface) e a parte de cores da AD-040.
- **Date**: 2026-12-18
- **Status**: partially superseded by AD-066 (o ícone do app muda; a paleta continua); do PRD aprovado pelo dono em 2026-12-17; spec aprovada em 2026-12-18

### AD-050
- **Decision**: O cartão de uma sessão em `Terminou` ocupa uma linha só: estado, nome, `Abrir` e `×`, sem o trecho da saída. `Esperando você` não muda: `Abrir` embaixo, sem `×`, com a saída em duas linhas.
- **Reason**: PRD "Redesign do widget (v3)", V3-02, aprovado pelo dono em 2026-12-17. O PRD diz que o `Abrir` na linha do nome em `Terminou` substitui a AJU-01 (`Abrir` em linha própria) e que `Terminou` sem saída substitui a AJU-02 e a AD-045 (saída sempre em 2 linhas), que continuam nos demais cartões.
- **Trade-off**: O dono deixa de ler o final da resposta no cartão de `Terminou`; para lê-la, abre a sessão. A AD-041 e a AD-045 deixam de valer só para `Terminou`.
- **Scope**: widget-redesign-v3 — V3-02; substitui a AJU-01 e a AJU-02 (widget-ajustes) para `Terminou`, e refina as AD-040, AD-041 e AD-045; a AD-019 e a AD-043 continuam.
- **Date**: 2026-12-18
- **Status**: active (AD-050); do PRD aprovado pelo dono em 2026-12-17; spec aprovada em 2026-12-18

### AD-051
- **Decision**: A pílula recolhida não conta as sessões em `Terminou`. O texto leva `pendente`, `rodando` e `esperando`, só as partes diferentes de zero, na ordem da AD-036; a escada de corte para 340 px tira só `rodando` e nunca `pendente` nem `esperando`. A pílula mostra o ícone do app e fica âmbar com pedido pendente; sem pedido pendente fica neutra. Com só terminadas visíveis a pílula mostra só o ícone, sem texto.
- **Reason**: PRD "Redesign do widget (v3)", V3-05, aprovado pelo dono em 2026-12-17: "AD-036: a pílula conta `N terminou` → a pílula não conta as terminadas". A AD-036 foi decisão do dono em 2026-12-09 ("Contar esperando e terminou").
- **Trade-off**: Uma pílula só com terminadas não tem texto: o dono decidiu em 2026-12-18 que ela mostra só o ícone. As terminadas continuam no contador `terminaram` da janela expandida.
- **Scope**: widget-redesign-v3 — V3-05; substitui a AD-036 na parte `terminou` (contagem, escada de corte e tom neutro de "só terminou"); o resto da AD-036 continua.
- **Date**: 2026-12-18
- **Status**: active (AD-051); do PRD aprovado pelo dono em 2026-12-17; pílula só com o ícone decidida pelo dono em 2026-12-18; spec aprovada em 2026-12-18

### AD-052
- **Decision**: O topo da janela expandida tem três contadores no lugar do selo `N sessões` do cabeçalho: o âmbar, que soma as sessões em `Pede permissão` e em `Esperando você`; `rodando`; e `terminaram` (`terminou` com 1), as sessões em `Terminou` que ainda estão na lista. O âmbar tem o rótulo `precisam de você` (`precisa de você` com 1). O contador e o grupo usam o mesmo nome, `Terminou`, escrito como os outros contadores e a pílula. Cada sessão conta uma vez.
- **Reason**: Decisão do dono, repassada pelo PM no PRD "Redesign do widget (v3)" (V3-03, 2026-12-17): o contador âmbar soma as duas. O selo `N sessões` (UIW-19) não aparece no mockup aprovado, então os contadores o substituem.
- **Trade-off**: O mockup diz `pede permissão` e o contador soma também `Esperando você`; o rótulo `precisam de você` foi decidido pelo dono em 2026-12-18. O número total de sessões deixa de aparecer.
- **Scope**: widget-redesign-v3 — V3-03; substitui o selo `N sessões` de UIW-19 (widget-interface).
- **Date**: 2026-12-18
- **Status**: active (AD-052); decisão do dono (contador âmbar, rótulo e nome `Terminou`, 2026-12-18); spec aprovada em 2026-12-18

### AD-053
- **Decision**: O pedido de permissão pulsa o brilho 3 vezes, de 0,8 s cada, ao chegar, e depois fica parado; o mesmo vale para a pílula âmbar quando o pedido chega com o widget recolhido. O widget não tem animação contínua, e com `gtk-enable-animations` falso o pedido aparece sem pulso. A meta de memória da AD-032 continua: Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB, no modo leve (`GSK_RENDERER=cairo`), no tamanho inicial (AD-044). A feature só segue depois do spike (tarefa T1) decidir `seguir`.
- **Reason**: Decisões do dono, repassadas pelo PM (2026-12-17 e 2026-12-18): "o pulso acontece só 3 vezes, sem animação contínua, e não acontece quando o sistema está com animações desligadas"; "a meta de memória da AD-032 continua"; o spike vem primeiro. O PRD V3-NF-01 manda voltar ao dono se a medição estourar a meta.
- **Trade-off**: Quem tem as animações desligadas no sistema não recebe o destaque do pulso, só o brilho parado. O spike pode mostrar que o brilho ou o pulso não cabem na meta; aí a feature volta ao dono com as opções.
- **Scope**: widget-redesign-v3 — V3-04, V3NF-01, V3NF-03; refina a AD-032 e a AD-044.
- **Date**: 2026-12-18
- **Status**: active (AD-053); decisão do dono; spec aprovada em 2026-12-18

### AD-054
- **Decision**: Os botões do pedido de permissão mostram as dicas de tecla do mockup: `Aprovar ⏎` e `Negar Esc`. O nome acessível e o tooltip continuam os completos da AD-019 (`Aprovar`, `Negar`, `Sempre permitir: <regra>`), sem o glifo da tecla.
- **Reason**: Decisão do dono em 2026-12-18 (passada pelo PM), ao aprovar a spec do redesign v3: valem a captura aprovada e a recomendação da spec. A AD-019 fixava o rótulo curto sem dizer das dicas.
- **Trade-off**: O botão fica mais largo que o rótulo curto da AD-019, e o glifo da tecla aparece só na tela, não no nome acessível.
- **Scope**: widget-redesign-v3 — V3-04; refina a AD-019 (rótulos de `Aprovar` e `Negar`); `Sempre`, `Abrir` e `×` não mudam.
- **Date**: 2026-12-18
- **Status**: active (AD-054)

### AD-055
- **Decision**: Cores do spike T1 aprovadas: `#ffb648` continua como preenchimento (faixa, contador, pílula) nos dois temas; `#9a5700` onde o âmbar é texto ou borda no tema claro; `--line` fica `#7b75b5` no escuro e `#7b75a8` no claro.
- **Reason**: Decisão do dono em 2026-12-19, ao aprovar o spike T1 (`.specs/features/widget-redesign-v3/spike.md`): com essas cores todos os pares medidos passam nos dois temas, sem mudar o tema escuro nem o preenchimento do mockup.
- **Trade-off**: O claro usa dois âmbares (`#ffb648` de preenchimento e `#9a5700` de texto e borda), e `--line` se afasta do valor do mockup.
- **Scope**: widget-redesign-v3 — `palette.rs` e o contraste (AD-049).
- **Date**: 2026-12-19
- **Status**: active (AD-055)

### AD-056
- **Decision**: O Sentinel tem o comando `sentinel update` (`--version vX.Y.Z` para uma versão específica, inclusive mais antiga; `--check` só informa). Só roda quando o usuário o digita: **não há atualização automática, nem checagem de versão em segundo plano, nem aviso periódico**; o único código do Sentinel que fala com a rede é `sentinel version` e `sentinel update` (estende PROD-34). O comando baixa em Rust (`SHA256SUMS`, pacote, SHA-256 conferido antes de gravar qualquer coisa), extrai só `sentinel` e `sentinel-widget` e roda o `sentinel install` do pacote, que troca os binários por `rename`; depois reinicia o daemon e o widget só se estavam rodando. Não baixa nem executa o `install-release.sh`.
- **Reason**: Decisão do Tech Lead em 2026-12-19: privacidade e rede ficam sob controle do dono. Rust em vez do script porque o script não separa falta de rede de versão inexistente, religa tudo no `install`, e executaria código que o `SHA256SUMS` não cobre (design.md de `sentinel-update`).
- **Trade-off**: Dois leitores do `SHA256SUMS` (o script e o Rust) para manter alinhados, e três dependências novas (`sha2`, `flate2`, `tar`). O daemon parado pode subir por um instante durante a atualização antes de ser parado de novo, porque o `install` das tags antigas liga sempre; o `enable` que o `install` faz também é desfeito (`disable`) quando a unit existia desabilitada. SIGKILL ou queda de energia podem deixar a pasta temporária e pular essa reconciliação; SIGINT, SIGTERM e SIGHUP passam por um handler com `libc` (sem dependência nova). Quem tem uma versão sem `update` continua usando o `wget` uma vez.
- **Scope**: sentinel-update (UPD-01 a UPD-36); complementa a AD-035 (formato da release) e a AD-046 (a entrega sobe o minor, `0.4.0`).
- **Date**: 2026-12-19
- **Status**: active (AD-056)

### AD-057
- **Decision**: A feature "sessões de outros agentes" (0.5.0) entrega nesta ordem: spike da etapa 0, núcleo agnóstico, opencode (observar e aprovar), Cursor CLI (só observar). O Cursor é lançado só observando, com a frase `Só observação neste agente` sempre visível. O fim de turno do Cursor aparece sempre como `Terminou`, qualquer que seja o `status` do `stop`; o Sentinel não infere `Esperando você`. A implementação começa depois de 24/12.
- **Reason**: As quatro perguntas do PRD `docs/PRD Sessoes de outros agentes (0.5.0).md` foram respondidas pelo dono em 2026-12-20 conforme as propostas: ordem ("opencode antes do Cursor"), Cursor sem aprovar ("só observando"), `Esperando você` no Cursor ("tudo como `Terminou`") e janela de início ("depois de 24/12").
- **Trade-off**: O Sentinel não protege as ações do Cursor, e o usuário pode achar que protege; a frase fixa e a ausência de estado de permissão são a mitigação. Quem espera resposta no Cursor vê `Terminou`.
- **Scope**: multiagente (`.specs/features/multiagente/`) — todas as fases; o PRD e o roadmap.
- **Date**: 2026-12-20
- **Status**: partially superseded by AD-064 ("A implementação começa depois de 24/12"); o resto active; decisão do dono

### AD-058
- **Decision**: O núcleo agnóstico só acrescenta; o Claude não muda. Cada agente tem um adaptador de borda que traduz o payload dele para os corpos de hoje (`PermissionBody`, `EventBody`) com o vocabulário de eventos do Claude (`Stop`, `UserPromptSubmit`, `Notification`, `PermissionRequest`) e um campo novo `agent` (`#[serde(default)]`, ausente vale `claude`). `Phase::after_event`, `claude_pid`, `claude_starttime` e `Session.claude` não são renomeados; o pid de qualquer agente entra em `agent_pid`/`agent_starttime` e é lido como `agent_pid.or(claude_pid)`. A chave da sessão é o id puro para o Claude e `<agente>:<id>` para os outros. A suíte de `f5a276e` passa ao fim de cada task, e nenhum teste existente muda além de acrescentar o campo novo aos literais de struct que ele monta (`PermissionBody`, `EventBody`, `SessionInfo`, `PendingInfo`, `Target`) e da exceção estreita caminho:fn de cinco testes de `tests/install.rs` aceita somente com o corpo igual ao de referência em `ebe9101`; `dev/frozen-suite.sh` compara o corpo de cada teste e helper de teste por nome em `tests/`, `src/**` e `widget/src/**` e só aceita essas edições.
- **Reason**: O discovery propôs trocar as strings de evento por um enum e renomear os campos de pid com alias; renomear exige editar linhas de teste que não são só um campo acrescentado, e o dono pediu que a suíte atual passe sem alterações (pedido de 2026-12-20). A revisão do Dev Sênior (2026-12-20) mostrou que acrescentar um campo também quebra literais de teste que listam todos os campos; a exceção para o campo acrescentado ficou escrita e checável.
- **Trade-off**: O nome `Session.claude` e `claude_pid` guardam o processo de qualquer agente e enganam quem lê; fica um comentário e a renomeação fica para uma spec futura que possa mexer nos testes. Uns dez literais de teste ganham uma linha com o campo novo.
- **Scope**: multiagente — AGE-01 a AGE-04, AGE-17, AGE-18; `src/protocol.rs`, `src/daemon/`, `src/procinfo.rs`, `src/focus.rs`.
- **Date**: 2026-12-20
- **Status**: active (AD-058); spec aprovada pelo dono em 2026-12-20
- **Exceção**: em 2026-12-31, o Tech Lead aprovou a exceção `capture_names_match`, restrita a `widget/src/capture.rs`, função `v3_fixtures_exist_with_the_capture_sizes` e três trocas exatas de nome, porque os nomes da cena passaram a ser genéricos (PR 128).

### AD-059
- **Decision**: `sentinel install` não faz perguntas. Integra o Claude e os agentes detectados; `--agent <nome>` e `--skip-agent <nome>` (repetíveis) mudam o conjunto, e a escolha fica gravada no registro de instalação (`agents.include`, `agents.skip`, `agents.integrated`). O conjunto aplicado é detectados mais `include`, menos `skip`, e o `sentinel update` o reaplica porque roda o `install` do pacote sem flags (AD-056). O instalador nunca apaga nem reordena entradas de terceiros: acrescenta no fim, reconhece o que é dele pelo comando, e o `uninstall` remove só isso. Os testes usam fixtures de `~/.cursor/hooks.json` e do diretório de plugins do opencode com entradas do Orca e do rtk.
- **Reason**: O `update` roda o `install` sem terminal (AD-056), e uma pergunta o travaria; hooks de terceiros apagados quebrariam o Orca e o rtk do dono (PRD AGE-10, AGE-11).
- **Trade-off**: Um agente instalado depois é integrado no próximo `update` sem pedir; quem não quer usa `--skip-agent`. `--agent` de agente não instalado integra mesmo assim e `--skip-agent claude` é recusado (AD-063).
- **Scope**: multiagente — AGE-10, AGE-11, AGENF-04; `src/installer/`, `src/main.rs`, `src/update/`.
- **Date**: 2026-12-20
- **Status**: active (AD-059); spec aprovada pelo dono em 2026-12-20

### AD-060
- **Decision**: O opencode v2 é integrado por um plugin em `~/.config/opencode/plugins/sentinel.js` (nenhuma edição de `opencode.json`) que encaminha os eventos ao daemon (`POST /v1/agents/opencode/event`) e por uma resposta às permissões (`once`, `always`, `reject`). O caminho preferido é o plugin responder pelo cliente autenticado dele, e o Sentinel nunca lê a senha do servidor; o plano B é o daemon responder lendo a credencial só no instante do uso, sem copiá-la para log, evento, cartão nem estado. `opencode` e `opencode2` são o mesmo agente, rotulado `opencode`.
- **Reason**: O esquema de autenticação do servidor não foi confirmado (discovery 2.2); o spike T1 escolhe o caminho e esta decisão vale com a escolha. NF-01 do PRD proíbe segredo em log.
- **Trade-off**: A API v2 é experimental e os eventos são voláteis: o plugin lista as permissões pendentes ao reconectar e o daemon deduplica por id; os contratos por versão cobrem a mudança.
- **Scope**: multiagente — AGE-05 a AGE-07, AGENF-01, AGENF-05; fase do opencode.
- **Date**: 2026-12-20
- **Status**: active (AD-060); caminho A ou B confirmado pelo T1

### AD-061
- **Decision**: O Cursor CLI só observa: o `sentinel hook --agent cursor` assina `beforeSubmitPrompt` e `stop` em `~/.cursor/hooks.json`, sai sempre com código 0 e nunca escreve no stdout, e a sessão nunca entra em `Esperando você` nem em `Pede permissão`. Os hooks que podem bloquear a ação (`beforeShellExecution`, `beforeMCPExecution`, `preToolUse`, `beforeReadFile`, `subagentStart`) não são assinados. O hook do Claude não cria sessão com o payload do Cursor importado de `~/.claude/settings.json`.
- **Reason**: AD-057; o Cursor trata JSON inválido de um hook de ação como bloqueio, e não existe evento "permissão pedida" no Cursor (discovery 2.3).
- **Trade-off**: O Cursor não é protegido pelo Sentinel; se o spike mostrar que dá para não pedir o que o Cursor já libera, aprovar pelo Cursor volta ao dono como decisão nova.
- **Scope**: multiagente — AGE-04, AGE-08, AGE-19; fase do Cursor.
- **Date**: 2026-12-20
- **Status**: active (AD-061); detalhes do payload confirmados pelo T1

### AD-062
- **Decision**: Cada integração de agente tem testes de contrato com payloads reais, sanitizados, em `tests/fixtures/agents/<agente>/<versão>/`; versão nova de agente é diretório novo, sem alterar os anteriores. Nenhum teste usa rede real (só um servidor falso em `127.0.0.1` dentro do teste) nem a sessão gráfica do dono. Nenhuma fixture traz senha, chave ou token: o valor vira `REDACTED`.
- **Reason**: NF-05 do PRD (API do opencode v2 experimental, docs do Cursor instáveis) e pedido do dono em 2026-12-20.
- **Trade-off**: Cada atualização de agente pede a captura de um conjunto novo de payloads reais.
- **Scope**: multiagente — AGENF-01, AGENF-05; `tests/`.
- **Date**: 2026-12-20
- **Status**: active (AD-062); spec aprovada pelo dono em 2026-12-20

### AD-063
- **Decision**: (a) Um agente instalado depois do `install` entra no próximo `sentinel update`, salvo se excluído com `--skip-agent`. (b) `--agent` de um agente não instalado integra mesmo assim. (c) `--skip-agent claude` é recusado. (d) O aviso de integração quebrada vai no cabeçalho do widget expandido, e a pílula não muda. (e) Se o opencode não tiver como aprovar, entra só observando e a decisão volta ao dono.
- **Reason**: Eram as cinco perguntas abertas da spec multiagente; o dono aprovou a spec em 2026-12-20 com o default de cada uma ("Aprovo; você mergeia", item 157).
- **Trade-off**: (a) um agente novo é integrado sem o dono pedir; (b) pode criar arquivo de um agente que não está instalado; (e) o opencode pode sair sem aprovação até o dono decidir de novo.
- **Scope**: multiagente — AGE-10, AGE-13; complementa a AD-059 e a AD-060.
- **Date**: 2026-12-20
- **Status**: active (AD-063); decisão do dono

### AD-064
- **Decision**: A implementação da feature multiagente começa a partir de 2026-12-20, sem esperar 24/12. Substitui a frase "A implementação começa depois de 24/12" do AD-057; o resto do AD-057 continua valendo.
- **Reason**: Decisão do dono em 2026-12-20, que retira a janela de validação do widget como condição de início.
- **Trade-off**: A implementação pode correr junto com a validação do widget e disputar a atenção do dono (risco que o PRD citava).
- **Scope**: multiagente (`.specs/features/multiagente/`) — o início das tasks; a T1 continua sendo o gate das demais.
- **Date**: 2026-12-20
- **Status**: active (AD-064); decisão do dono

### AD-065
- **Decision**: O spike T1 da feature multiagente termina em `Decisão: seguir`, com três decisões. (a) O processo do Cursor é identificado pela `cmdline` (um argumento que termina em `/cursor-agent/versions/<v>/index.js`) com o `starttime` de `/proc/<pid>/stat`, sem ler `environ`, sem olhar `comm` nem `exe` e sem pedir `CURSOR_AGENT_ALLOW_PROCESS_INSPECTION`. (b) No opencode, `Abrir` usa o worktree que contém o diretório da sessão, nunca o ambiente nem o pid do processo; fora do Orca mostra o diretório e o comando `opencode -s <id>`, sem abrir terminal; "processo morto" significa o servidor morto, e o resto expira por inatividade. (c) A AD-060 fica no caminho A: o plugin responde à permissão e o Sentinel não lê a senha do servidor.
- **Reason**: O Cursor se marca como não inspecionável (`comm` `MainThread`, `exe` e `environ` negados ao próprio usuário), e o opencode atende todos os terminais com um servidor único, cujo ambiente é o de quem o subiu (`.specs/features/multiagente/spike.md`). (a) e (b) foram aprovadas pelo dono em 2026-12-20; (c) é o resultado do spike, previsto na AD-060.
- **Trade-off**: A identificação do Cursor depende do caminho de instalação dele; se mudar, a sessão fica sem pid e só expira por inatividade. No opencode não há foco da janela por pid nem retomada automática, e fechar o terminal não tira a sessão da lista até o prazo de inatividade.
- **Scope**: multiagente — AGE-05, AGE-09, AGE-18, AGENF-01; `src/procinfo.rs`, `src/focus.rs`, fases do opencode e do Cursor. Complementa a AD-048 (origem do `Abrir`) e a AD-060.
- **Date**: 2026-12-20
- **Status**: active (AD-065); decisão do dono

### AD-066
- **Decision**: O ícone do Sentinel passa a ser a opção B, "Central": sessões em volta de um centro, uma em âmbar pedindo atenção. Três desenhos em `docs/assets/`: `icone-sentinel.svg` (48 px ou mais), `icone-sentinel-pequeno.svg` (32 px ou menos) e `icone-sentinel-mono.svg` (uma cor). Substitui a AD-026 e o trecho da AD-049 que diz que o ícone não muda; a paleta da AD-049 não muda. Continua sem ícone de bandeja.
- **Reason**: Escolhido e aceito pelo dono em 2026-12-20.
- **Trade-off**: A pílula recolhida (32 px) usa o desenho pequeno, pela regra "32 px ou menos" do designer; o mockup v4 usa o principal em 30 px. O cabeçalho (34 px), a janela e a página vazia usam o principal. Se o design preferir o mockup, é trocar uma linha em `view.rs` (decisão a confirmar com o design). `dev/icons.sh --check` roda no CI e falha se os PNGs ou as cópias em `widget/assets/` não vierem dos SVGs, ou se o símbolo não desenhar o mesmo que o mono. O GTK 4.14 achou `sentinel` nos tamanhos certos (16/24/32 pequeno, 48 principal, 128 PNG) e `sentinel-symbolic` no `hicolor` do usuário. As capturas já registradas do widget mostram o ícone antigo e não são refeitas. O `sentinel-symbolic.svg` instalado é o mono com os três arcos convertidos em formas preenchidas, porque o GTK preenche todo caminho de um ícone simbólico.
- **Scope**: ícone do app (widget, `.desktop`, `hicolor`); o resto do redesign v4 fica de fora.
- **Date**: 2026-12-20
- **Status**: active (AD-066); decisão do dono

### AD-067
- **Decision**: A feature `abrir-origem` entra na `main` depois da fase 2 da multiagente (T2 a T9) e antes da T26 dela, implementada pelo Dev Pleno. Como exceção explícita e única à suíte congelada (AD-058, AGE-17), a implementação dela atualiza `dev/frozen-suite.sh` (e o `baseline-tests.txt`, se preciso) só para aceitar o campo `origin` nos literais de `EventBody`, `PermissionBody` e `Target` e o texto novo do aviso (ABR-45) nos testes de `focus` que o comparam. O `Abrir` sem origem (ABR-30, ABR-45) vale para Claude e Cursor; o opencode segue a AD-065 (b) e nunca manda `origin`; o hook do Cursor manda a origem (ABR-07).
- **Reason**: Decisão do dono em 2026-12-22 (mudanças confirmadas). A fase 2 da multiagente já estava quase pronta, e esperar o `abrir-origem` a atrasaria.
- **Trade-off**: A suíte congelada deixa de ser idêntica à de `f5a276e` nesses dois pontos, e o `frozen-suite.sh` muda depois de criado.
- **Scope**: abrir-origem e multiagente — refina a AD-048 e a AD-058; complementa a AD-065.
- **Date**: 2026-12-22
- **Status**: active (AD-067); decisão do dono

### AD-068
- **Decision**: Todo cartão do widget mostra o símbolo neutro do agente (anel Claude, triângulo Cursor, colchetes opencode, hexágono para os demais) na frente do nome, mesmo com um agente só. O nome em texto continua aparecendo a partir do segundo agente, e sempre para um agente desconhecido. Uma segunda linha traz o workspace do Orca, ou o projeto do `cwd`, e o tempo no estado. O símbolo sai do campo `agent`; o único campo novo do contrato é `workspace`, opcional, resolvido pelo daemon com uma consulta ao CLI do Orca por sessão. A pílula recolhida não muda e não mostra o símbolo. Entra na 0.6.0, depois da fase 5 da multiagente; a 0.5.0 sai como está.
- **Reason**: PRD "Origem da sessão no widget (0.6.0)", decisões do dono de 23/12 e 24/12 (símbolos neutros próprios, sem logotipo de terceiro); decisões técnicas do Tech Lead.
- **Trade-off**: O símbolo toma o lugar do ícone de estado, que passa a um ponto no canto. O nome de um workspace renomeado só muda em sessão nova.
- **Scope**: origem-sessao; substitui a premissa 5 da multiagente (rótulo do agente escondido com um agente só) quanto à identificação do agente: o texto segue a regra antiga, o símbolo é sempre visível.
- **Date**: 2026-12-23
- **Status**: active (AD-068); posições no cartão a confirmar pelo dono no PR da spec
- **Emenda (2026-12-25, Tech Lead)**: a consulta do workspace que passa dos 5 s mata o grupo de processos do CLI, não só o filho direto, para não sobrar processo. Vale só para `worktree show` da consulta; `activate`, `ps` e `terminal list` continuam na regra da AD-028.
- **Emenda 2 (2026-12-26, fechamento)**: o contraste do símbolo na faixa âmbar no tema escuro usa um tile escuro só nas variantes `*-dark-band.svg` (Claude, Cursor, opencode e Outro), sem mudar o desenho; o teste `agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes` cobre os dois temas, os quatro símbolos e as faixas card, solid, window e âmbar com 3:1 (WCAG 1.4.11). O daemon cancela a consulta pendente no SIGINT/SIGTERM (`Cancel` em `Ctx`), mata o grupo do filho e sai em menos de 1 s; o teste de integração `tests/orca_query_shutdown.rs` prova isso. O filho em segundo plano da CLI do Orca é nosso: o strace do CLI real (`worktree show --worktree id:... --json`) só mostra `execve` da cadeia de shims até `orca-runtime` no mesmo PID e a saída, sem filho sobrevivente; o `sleep 60 &` que segura o stdout nos testes é do CLI falso. Por isso o grupo é morto no timeout e no encerramento, como pedido no PR 108.

### AD-069
- **Decision**: A página pública do Sentinel é um site estático em Astro, em `site/` do próprio repositório, fora do build Rust e do tarball. Português (`pt-BR`) na raiz e inglês em `/en/`, sem redirecionar, com paridade de chaves que falha o build. Publica no GitHub Pages por Actions; a versão vem de `releases/latest` no build, sem valor de reserva. O `release.yml` dispara o `site.yml` na `main` depois de publicar, porque uma release criada com `GITHUB_TOKEN` não gera o evento `release`. O primeiro deploy público só acontece com o OK do dono: Pages desligado e job condicionado a `SITE_PUBLISH=true`. Sem cookies, sem scripts de terceiros, sem rastreamento nem medição de visitas. Decisões do dono de 24/12: um domínio curto próprio antes do lançamento e, até lá, GitHub Pages sem divulgação em massa, com a base `/sentinel` configurável para a troca; publicar antes dos convites da validação de preço; GIF no topo depois do lançamento, com imagem estática e o espaço pronto até lá. A imagem do widget é captura real, e a página tem tema escuro (protótipo v3) e claro (paleta clara do widget), sem o selo de domínio do protótipo.
- **Reason**: PRD "Pagina web do Sentinel" (24/12), protótipo v3 aprovado pelo dono e decisões técnicas do Tech Lead.
- **Trade-off**: O repositório passa a ter um projeto Node. Sem medição, só se veem downloads da release. A copy não muda sozinha quando o produto muda.
- **Scope**: site-sentinel; `site/`, `.github/workflows/site.yml` e um job em `release.yml`. O `site.yml` é um segundo publicador, só do Pages (`pages: write`, `id-token: write`), fora do PROD-06 e da AD-033, que continuam valendo para a release: nela só o job `publish` escreve conteúdo, e o job novo só tem `actions: write`.
- **Date**: 2026-12-24
- **Status**: active (AD-069); domínio, medição, momento da publicação e GIF decididos pelo dono em 2026-12-24; spec aprovada pelo dono em 2026-12-24, com as diferenças do protótipo e o e-mail de contato do rodapé (WEB-13)

### AD-070
- **Decision**: O foco X11 continua escolhendo a janela pela `_NET_WM_PID` e, quando há mais de uma janela com o mesmo PID, usa a primeira da `_NET_CLIENT_LIST`. Para várias janelas do mesmo `gnome-terminal-server` não há caminho confiável e barato que identifique a janela da sessão; o limite fica registrado e nenhuma heurística de título é usada.
- **Reason**: No X11, todas as janelas do gnome-terminal expõem o PID único do `gnome-terminal-server` em `_NET_WM_PID`; os processos do shell e do agente são filhos desse servidor, sem vínculo por janela. O `WM_WINDOW_ROLE` (UUID) e o `GNOME_TERMINAL_SCREEN` do ambiente do processo (outro UUID, no objeto D-Bus da tela) não têm mapeamento entre si nem expõem o XID da janela; o `org.gnome.Terminal` não publica o XID e o método `Exec` só executa na tela. O título (`_NET_WM_NAME`) é definido pelo shell ou pelo usuário, pode repetir entre janelas e mudar durante a sessão, então casar título ou nome da sessão escolheria a janela errada em silêncio.
- **Trade-off**: Com duas ou mais janelas do gnome-terminal abertas, `Abrir` foca a primeira janela do servidor, mesmo que a sessão esteja em outra. O foco continua correto para xterm, para uma janela só do gnome-terminal e para qualquer aplicativo que publique um `_NET_WM_PID` por janela.
- **Scope**: foco de janela X11 (`src/focus.rs`, `x11_focus`); investigação do FAIL do QA no PR #107 — WEB-16 passo 3 ("na janela do terminal").
- **Date**: 2026-12-25
- **Status**: active (AD-070)

### AD-071
- **Decision**: O Grok Build é o agente `grok` (rótulo `Grok`), só de observação, separado do Cursor, que segue suportado sem prazo de remoção. Integra por hooks nativos num arquivo próprio, `~/.grok/hooks/sentinel.json` (ou em `GROK_HOME`), com `UserPromptSubmit`, `Stop`, `StopFailure` e `StopCancelled`; o comando termina em `|| true`; link simbólico nunca é seguido; `cursor_hook_entries` e a configuração do usuário não mudam. O fim de turno segue a regra do Cursor com o `promptId` no lugar do `generation_id`, e um prompt novo encerra o turno anterior. O processo só é identificado pela regra que o spike provar (AD-065); antes disso, sem `agent_pid`. A volta para versão sem suporte ao Grok remove o arquivo antes de instalar. Símbolo: hexágono neutro até o desenho do PD. O FAQ da página só cita o Grok quando ele entrar. Versão 0.6.0 se o spike der tempo, senão 0.7.0.
- **Reason**: PRD "Grok Build como agente do Sentinel (depois do 0.5.0)" e decisões do dono de 26/12; decisões técnicas do Tech Lead. O Grok bloqueia o pedido do usuário quando um hook sai com código 2 e não ordena os relatos de fim de turno (guia de hooks do Grok 2.0.25).
- **Trade-off**: O Grok não é protegido pelo Sentinel. Turno sem relato de fim fica `Rodando` até o próximo turno ou o prazo de inatividade. Em pasta sem confiança no Grok não há cartão.
- **Scope**: grok-build (`.specs/features/grok-build/`); refina a AD-061, a AD-065 e a AD-068.
- **Date**: 2026-12-26
- **Status**: active (AD-071); decisões do dono de 26/12; spec a aprovar pelo dono no PR

### AD-072
- **Decision**: Emenda a AD-006. "Mostrar o comando inteiro no widget e tirar o botao Aprovar da notificacao cortada quando o comando passa de 200 caracteres." Para comandos de shell acima de 200 caracteres visíveis, o widget mostra o comando inteiro no card, com quebra de linha e sem rolagem interna; a notificação continua cortada como na AD-006, perde os botões "Aprovar" e "Sempre permitir", mantém "Negar" e "Abrir" se já existissem antes, e passa a dizer para ver o comando inteiro no widget ou no terminal. Acima de 4000 caracteres, nem o widget oferece Aprovar/Sempre permitir: a aprovação só se responde no terminal, mas Negar continua disponível. O corte do conteúdo novo de Edit e Write e a ocultação de `old_string`/`replace_all` continuam como hoje só para o Claude. No opencode (action `edit` para edit/write), a aprovação mostra primeiro o caminho de cada arquivo de `metadata.files` com status e `+adições/-remoções`, e também caminhos de `resources` que não estejam em `files`; os caminhos e os patches contam juntos para os limites de 200 e 4000, sem corte silencioso. Depois mostra o patch com `visible()`, sem os cabeçalhos `Index:`, `===`, `---` e `+++`, mantendo `@@`, `-`, `+` e contexto, inteiro no widget até 4000; só a notificação corta cada patch (120 + "…" + 79). Sem `metadata.files`, ou com patch ausente ou vazio em algum arquivo, diz "Conteúdo não foi informado." e não oferece "Aprovar" nem "Sempre permitir" (mantém "Negar"); mudança sem patch por natureza, quando o status disser isso (ex.: `renamed`), mostra status e caminhos e mantém os botões. Para chamada genérica do opencode: `metadata.input` presente e não vazio mostra os argumentos e mantém os botões, seguindo a regra dos comandos (acima de 200, inteiros no widget e sem "Aprovar"/"Sempre permitir" na notificação; acima de 4000, só no terminal); `input` igual a `{}` mostra a ferramenta e "sem argumentos" com os botões; `input` ausente ou de tipo não objeto, com `resources` só `*` ou vazio, fica sem "Aprovar"/"Sempre permitir", só no terminal. Com `save = ["*"]` no opencode, "Sempre permitir" mostra o alcance real (`edit em qualquer arquivo` ou `<servidor>_<tool> com quaisquer argumentos`) em vez de `*`; se não der para escrever o alcance, o botão não é oferecido. Os limites de 200 e 4000 caracteres contam caracteres visíveis depois de `visible()`, como na AD-006. Emenda de 2026-12-27 (texto da aprovação inteiro): o que conta é todo o texto que a pessoa precisa ler, ou seja, o assunto mostrado mais os patches ou argumentos, e a regra vale para toda ferramenta (MCP, URL, `resources` do opencode e as demais). Até 200, a notificação oferece os três botões; acima de 200, ela perde "Aprovar" e "Sempre permitir" e avisa do corte, e o widget mostra o texto inteiro; acima de 4000, a aprovação é só no terminal, e o widget e o `subject` do stream recebem apenas um trecho cortado. Negar vale sempre. Exceção: `Write` e `Edit` do Claude continuam como na AD-009. O caminho em "Alterações em" e o nome da ferramenta passam por `visible()`. A dica do botão "Sempre permitir" vem de um campo próprio (`always_rule`), não do corpo do pedido. Emenda de 2026-12-27 (decisão do Tech Lead): Negar vale sempre nos pedidos que perdem a aprovação pelo conteúdo (acima de 4000, opencode sem argumentos ou sem patch); só Aprovar e Sempre permitir são recusados, no POST, na notificação, no botão e no Esc do widget. O widget mostra Negar nesses casos e o texto diz "Para aprovar, responda no terminal." em vez de dizer que o pedido inteiro só se responde lá. A exceção são pedidos sem retorno possível ao agente (Cursor observado e opencode cujo pedido já responde 409): continuam sem botão e qualquer decisão é recusada.
- **Reason**: Decisão do dono de 2026-12-27; a AD-006 mantinha os botões de aprovar numa notificação que mostrava só o início e o fim do comando. O dono pediu o comando inteiro no widget e a retirada do botão de aprovar da notificação cortada. O Tech Lead detalhou, a partir das capturas reais do opencode 2.6.7, como mostrar os patches de edit/write, os argumentos e os casos sem argumentos, e o alcance real do `save = ["*"]`.
- **Trade-off**: A notificação de um comando longo deixa de aprovar; o usuário precisa do widget ou do terminal. O widget cresce para mostrar o texto inteiro até 4000 caracteres visíveis; acima disso o cartão mostra um trecho e só permite Negar, com a aprovação no terminal. No opencode edit/write o patch é mostrado por inteiro no widget, e na notificação o meio do patch de cada arquivo fica oculto, sem "Aprovar" nem "Sempre permitir".
- **Scope**: `src/render.rs`, `src/protocol.rs`, `src/daemon/permission.rs`, `src/daemon/state.rs`, `src/daemon/decision.rs`, `widget/src/model.rs` e o caminho de aprovação do opencode (`src/agents/opencode.rs`); emenda a AD-006 e complementa a AD-009. Aplica-se a todos os agentes que pedem permissão: comandos de shell (`Bash` do Claude e `shell` do opencode; Cursor e Grok hoje só observam), e, no opencode, às acções `edit` (edit/write), às chamadas genéricas com `metadata.input` e ao texto de `Sempre permitir` com `save = ["*"]`. Os limites de 200 e 4000 caracteres contam caracteres visíveis depois de `visible()`, como na AD-006, inclusive para a lista de caminhos e os argumentos.
- **Date**: 2026-12-27
- **Status**: active (AD-072); decisão do dono e detalhamento do Tech Lead em 2026-12-27

### AD-073
- **Decision**: No widget, Aprovar e Sempre permitir esperam 500 ms depois que o cartão de pedido aparece ou tem a posição ou a altura alterada (inclusive quando o comando inteiro ocupa mais linhas). A espera vale no pressionar e no soltar do ponteiro e no keydown; Negar não espera e toda decisão fica presa ao pedido que estava sob o ponteiro no momento do clique. No release o hit-test é refeito no layout atual: a ação só roda sobre o mesmo botão e o mesmo pedido do press; Aprovar e Sempre permitir também cancelam se o cartão mudou de posição ou altura ou se a lista rolou entre o press e o release, enquanto Negar só exige o mesmo Negar no layout atual. Atualizar a lista preserva a posição de rolagem, o widget recolhido ignora Enter e Esc, um snapshot novo do daemon limpa a seleção e clicar num cartão move foco e seleção juntos. Emenda de 2026-12-27 (teclado e espera): o cartão selecionado aparece marcado na tela, só com cor e sombra, e depois de um redesenho recebe o foco de volta sem rolar a lista nem ativar a janela; se isso não for possível, a seleção é limpa. Depois de um redesenho, o foco volta ao mesmo controle, e, se não der, a seleção é limpa. Enter só aprova com o botão Aprovar do cartão selecionado inteiro dentro da área visível da lista; fora dela, o Enter rola até o botão, reinicia os 500 ms e não decide nada. A mesma regra vale para Enter ou espaço num botão Aprovar ou Sempre permitir focado. Só um novo aperto de Enter ou espaço, feito depois do fim da espera, aprova: a repetição automática nunca aprova, uma tecla apertada durante a espera fica presa até ser solta, e uma tecla que continua presa depois de uma decisão não aprova o cartão seguinte. Quando a janela ganha o foco (e só então, não a cada redesenho ou pedido novo), o widget consulta no X quais teclas de Enter e espaço estão fisicamente presas e as marca até a soltura, mas só quando `XDG_SESSION_TYPE` é `x11` e `WAYLAND_DISPLAY` está ausente ou vazio. Em qualquer outro caso, ou se a consulta falhar, as três (Enter, Enter do teclado numérico e espaço) contam como presas até a primeira soltura: o primeiro aperto não decide nada e o seguinte aprova, passada a espera. A marca só afeta Aprovar e Sempre permitir; Esc, Negar, setas, Tab e cliques não mudam. No Wayland o widget roda via XWayland, onde a resposta do servidor X não é confiável. Medido no sway com XWayland (não no Mutter), com a tecla presa vinda de uma janela Wayland nativa: num teclado que já estava conectado, a consulta viu a tecla; num teclado recém-conectado, respondeu que nada estava preso e a repetição chegou depois dos 500 ms. Com a regra acima, nenhum dos dois casos aprovou. O ganho de foco reinicia só a espera do teclado: a espera e a guarda dos cliques não mudam. A consulta existe porque o tempo de repetição da tecla pode passar dos 500 ms, e reiniciar a espera dos cartões faria o próprio clique que dá o foco ser ignorado. Se o redesenho move a rolagem porque a lista encolheu, a espera dos cartões recomeça. Um snapshot novo do daemon limpa a espera inteira, e um pedido com o mesmo id começa de novo. Esc não muda.
- **Reason**: Evitar cliques acidentais em cartões que acabaram de aparecer ou mudaram de lugar e manter a interface previsível ao rolar a lista e usar o teclado.
- **Trade-off**: Aprovar logo depois que um cartão aparece ou se move precisa de uma nova ação depois de 500 ms; Negar continua respondendo na hora.
- **Scope**: widget — `widget/src/guard.rs`, `widget/src/ui.rs`, `widget/src/view.rs` e `widget/src/model.rs`.
- **Date**: 2026-12-27
- **Status**: active (AD-073); ajustes de robustez do PR 125; emenda de teclado e espera em 2026-12-27

### AD-074
- **Decision**: O instalador do Claude passa a assinar também `StopFailure`, e o hook e o daemon tratam esse evento como fim de turno: `Phase::after_event` leva `StopFailure` a `Terminou`; o `HookInput` continua ignorando os campos desconhecidos do payload (`error`, `error_details`, `prompt_id`, `effort`, `model`, `context_window`), e o `EventBody` leva `hook_event = "StopFailure"` e `last_assistant_message` (o texto do erro) como o `Stop`. Quando há texto, a notificação de status e o `snippet` seguem a regra do `Stop`; um `StopFailure` sem `last_assistant_message` não lê o transcript (o último texto seria de um turno anterior), fica sem `snippet` e só gera a notificação `Turno encerrado.` (`end_without_text`). Como exceção explícita e estreita à suíte congelada (AD-058, AGE-17), `dev/frozen-suite.sh` aceita só a linha exata `"StopFailure": [{ "hooks": [{ "type": "command", "command": command.as_str() }] }],` em `tests/install.rs`, sem restringir a uma função ou helper específico (qualquer outra linha continua recusada), e a troca exata de `["Notification", "Stop", "UserPromptSubmit"]` por `["Notification", "Stop", "StopFailure", "UserPromptSubmit"]` no teste `src/installer/settings.rs:permission_hook_timeout_is_timeout_plus_10`.
- **Reason**: Problema pré-existente desde a v0.4.1: sem o hook `StopFailure`, um turno do Claude que termina com erro de API não gerava `Terminou` e o cartão ficava no último evento (Rodando). O Tech Lead pediu a correção fora do PR #112, sem bloquear o 0.5.0, com exceção da frozen-suite por arquivo e valor exato. O payload real do Claude 2.1.358 foi capturado contra uma API falsa local, com HOME temporário; a fixture sanitizada está em `tests/fixtures/agents/claude/2.1.358/StopFailure.json`.
- **Trade-off**: O Claude muda num ponto (o evento novo vira `Terminou`), contra a premissa da multiagente de não mudar o Claude; a suíte congelada aceita essa linha nova em qualquer ponto de `tests/install.rs` e a troca exata no teste de `add_hooks`, e o teste de aceite passa a esperar cinco hooks do Sentinel no Claude. A versão mínima assumida pelo instalador é 2.1.326 (`MIN_CLAUDE_VERSION`, com aviso abaixo dela): testada com `StopFailure` no `settings.json`, ela aceita o arquivo e mantém `UserPromptSubmit`/`Stop` disparando; já a 2.0.0 (anterior à mínima, com aviso do instalador) rejeita o schema de hooks e ignora o `settings.json` inteiro, deixando de rodar os outros hooks.
- **Scope**: instalação do Claude (`src/installer/settings.rs`), hook (`src/hook.rs`), daemon (`src/daemon/state.rs`, `src/daemon/integrations.rs`, `src/daemon/events.rs`, `src/render.rs`), `dev/frozen-suite.sh` e `tests/install.rs`; `tests/claude_stop_failure.rs`, `tests/frozen_suite_sh.rs`, `dev/accept.sh`, `docs/widget.md` e a fixture nova. Sem bump de versão; fora do PR #112.
- **Date**: 2026-12-26
- **Status**: active (AD-074)

## Handoff

- **Feature**: widget-ajustes (`.specs/features/widget-ajustes/`)
- **Phase / Task**: Fase 4, T11 a seguir (T9 e T10 prontas)
- **Completed**: T1–T4 e T5–T7 na `main` (#48 em `c4c7010`, #49 em `74a6179`); correção do laço de expiração `0e7d71b`; helper de testes de GTK `52620b5`; comentário do rearme `dbe9466`; T9 `74df6f9` e T10 `6cfd767` no ramo `fase4-resize`
- **In-progress** (file:line): none
- **Next step**: T11 em `widget/src/ui.rs`: o `paint` deixa de impor 340x620 a cada redesenho e abre/expande no tamanho salvo e limitado
- **Blockers**: none. T8 aprovada pelo dono em 2026-12-13; fase 4 liberada
- **Uncommitted files**: none
- **Branch**: fase4-resize (empurrado; PR a abrir quando o dono pedir ou ao fim da fase)

