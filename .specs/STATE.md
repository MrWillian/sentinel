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
- **Status**: active

### AD-003
- **Decision**: "Abrir sessão" (RF-17) é best-effort: foca a janela do terminal/IDE quando a sessão de desktop é X11 e a janela é identificável; caso contrário entrega o diretório da sessão ao usuário (clipboard quando disponível, senão no texto de uma notificação).
- **Reason**: Pergunta: "How should the low-priority navigation requirements be handled?" — opção escolhida: "Best-effort RF-17 + RF-18 (Recommended)". GNOME 46 no Wayland não expõe API para focar janela de outro processo.
- **Trade-off**: No desktop do autor (GNOME Wayland) o botão não traz a janela para frente.
- **Scope**: notificador-mvp — RF-17.
- **Date**: 2026-11-16
- **Status**: active

### AD-004
- **Decision**: Um único binário Rust `sentinel` com subcomandos `daemon`, `hook`, `install`, `uninstall`, `status`; D-Bus por implementação Rust pura (sem libdbus).
- **Reason**: O PRD decidiu Rust (base para Tauri no passo 3) e RNF-07 pede um binário sem dependências de runtime além do desktop; o hook no mesmo binário inicia rápido o bastante para RNF-02.
- **Trade-off**: Toolchain Rust (rustup/cargo) precisa ser instalada na máquina do autor antes do Execute.
- **Scope**: projeto inteiro.
- **Date**: 2026-11-16
- **Status**: active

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

## Handoff

- **Feature**: notificador-mvp (`.specs/features/notificador-mvp/`)
- **Phase / Task**: Execute, validação final - pendentes T2 (spike) e walks C64/C62
- **Completed**: T1, T3-T23; findings 1-6 do Verifier fechados (2f3371a, c6f83c1, 6759338, a14a01b, 873774d, 7181d3e) e finding 7 do round 2 (1ca07b6, clique antes do link); proofs 70/70 em f24eb87
- **In-progress** (file:line): none
- **Next step**: Com o usuário no GNOME: (1) T2 - reenviar notificação de teste com `gdbus monitor` ativo e registrar o clique em Negar; rodar `claude` numa pasta descartável com hook `PermissionRequest` de teste em `.claude/settings.json` da própria pasta (nunca no `~/.claude`) e anotar se o diálogo do terminal aparece em paralelo; escrever `spike.md` e atualizar a Assumption da spec. (2) C64 - `sentinel install` real, pedido `rm -rf build/`, clicar Negar; anotar no `**Walked:**`. (3) C62 só se houver login Xorg. Depois: `check_proofs.py notificador-mvp` em HEAD limpo, commit do proofs.md, `validate_verification.py notificador-mvp`, lessons.
- **Blockers**: walks exigem o usuário na tela GNOME (escolheu "Later")
- **Uncommitted files**: none
- **Branch**: feat/notificador-mvp
