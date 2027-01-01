# Sentinel — Tutorial de Arquitetura

> **Documento desatualizado.** Ele cobre só o Claude Code e uma versão anterior da linha de comando. A referência atual da arquitetura é [arquitetura/README.md](arquitetura/README.md).

Nov 23, 2026 · @will-code

## Visão geral

Sentinel é um binário Rust que transforma os pedidos de permissão do Claude Code em notificações de desktop com botões (Aprovar, Negar, Sempre permitir). Você aprova um comando sem voltar ao terminal; se não clicar, o Claude Code cai no diálogo normal.

**Pitch de 30 segundos:** o Claude Code chama um hook a cada `PermissionRequest`, `Stop` ou `Notification`. O hook (`sentinel hook`) repassa o evento por HTTP local a um daemon (`sentinel daemon`). O daemon mostra a notificação via D-Bus, espera o clique e devolve a decisão ao hook, que a traduz para o formato de saída do Claude Code.

- **Um binário, cinco subcomandos:** `daemon`, `hook`, `install`, `uninstall`, `status` (AD-004).
- **Nunca bloqueia o agente:** qualquer erro no hook = sem saída e exit 0, e o Claude Code pergunta no terminal como sempre.
- **Segurança como requisito:** token Bearer, só `127.0.0.1`, checagem do dono da porta, filtro do remetente D-Bus e escapes de caracteres invisíveis.
- **Stack:** tokio + axum (servidor), zbus (D-Bus em Rust puro), ureq (cliente HTTP síncrono no hook), clap (CLI), x11rb (foco de janela).

## Arquitetura

São dois processos do mesmo binário: o `hook`, curto e síncrono, chamado pelo Claude Code a cada evento; e o `daemon`, de longa duração (systemd do usuário), que guarda o estado e fala com o servidor de notificações.

```mermaid
flowchart LR
  CC[Claude Code] --> H[hook]
  H -->|HTTP em 127.0.0.1| D[daemon]
  D --> B[D-Bus Notifications]
```

O `permission.rs` (destacado) é o coração: cada pedido vira uma corrida entre clique, prazo e shutdown. O `render.rs` não tem I/O, e o D-Bus fica atrás da trait `Notifier`, o que permite testar o daemon inteiro sem desktop.

## Fluxo de execução

Um pedido de permissão atravessa quatro processos e volta pelo mesmo caminho; o hook fica bloqueado no `POST` até o daemon decidir (no máximo 120 s + 5).

```mermaid
sequenceDiagram
  participant C as Claude Code
  participant H as hook
  participant D as daemon
  participant N as notificação
  C->>H: PermissionRequest
  H->>H: confere o uid da porta
  H->>D: POST /v1/permission
  D->>N: Notify
  N->>D: clique
  D->>H: decisão
  H->>C: hookSpecificOutput
```

Antes do passo 2, o hook confere em `/proc/net/tcp` que a porta 7777 é do seu uid. Eventos `Stop` e `Notification` seguem um caminho mais curto: `POST /v1/event`, resposta `202` imediata (timeout de 80 ms no hook) e notificação de status com "Abrir sessão" e "Dispensar", que substitui a anterior da mesma sessão.

## Mapa de arquivos

Toda a lógica vive em `src/lib.rs` e seus módulos; `src/main.rs` só faz o parse da CLI com clap e chama cada módulo. Total: cerca de 5,5 mil linhas em `src/`.

| Arquivo | Camada | O que faz |
| --- | --- | --- |
| `src/main.rs` | CLI | Subcomandos clap; cada um chama `daemon::run`, `hook::run`, `installer::*` ou `status::run` |
| `src/protocol.rs` | Contrato | Tipos serde: `HookInput`, `PermissionBody`, `EventBody`, `DecisionResponse`, `SessionsResponse` |
| `src/config.rs` | Base | `Paths` (XDG) e `Config` (porta 7777, timeout 120 s, TTL de sessão 60 min) |
| `src/token.rs` | Segurança | Gera e lê o token Bearer (arquivo 0600); comparação em tempo constante |
| `src/portcheck.rs` | Segurança | Lê `/proc/net/tcp` e confirma que o LISTEN em `127.0.0.1:<porta>` é do seu uid (AD-008) |
| `src/hook.rs` | Hook | stdin → checa porta → HTTP ao daemon → stdout; sempre retorna 0 |
| `src/hook/translate.rs` | Hook | Converte entrada do Claude Code em corpo HTTP, e `DecisionResponse` em `hookSpecificOutput` |
| `src/daemon/mod.rs` | Daemon | Sobe o runtime tokio, token, bind da porta, conexão D-Bus e sinais SIGINT/SIGTERM |
| `src/daemon/server.rs` | Daemon | Router axum, middleware de token, `/v1/health`, `/v1/sessions` e o *dispatcher* de eventos D-Bus |
| `src/daemon/permission.rs` | Daemon | `POST /v1/permission`: registra pendente, mostra notificação, `select!` entre clique, timeout e shutdown |
| `src/daemon/events.rs` | Daemon | `POST /v1/event`: responde 202 e mostra a notificação de status (Stop/Notification) em outra task |
| `src/daemon/state.rs` | Daemon | Estado em memória: sessões, pedidos pendentes, ids de notificação, cliques antecipados, geração |
| `src/notifier/mod.rs` | Notifier | Trait `Notifier` (`show`, `close`, `subscribe`) e o `FakeNotifier` dos testes |
| `src/notifier/dbus.rs` | Notifier | Implementação real com zbus: `Notify`, `CloseNotification`, sinais filtrados pelo dono do nome |
| `src/render.rs` | Apresentação | Funções puras: título, corpo, botões, escapes de invisíveis, corte 120 + … + 79 |
| `src/transcript.rs` | Apoio | Fallback do texto do Stop: última mensagem do assistente no JSONL (últimos 256 KiB) |
| `src/eventlog.rs` | Apoio | Log JSON Lines em `$XDG_STATE_HOME/sentinel/events.jsonl` |
| `src/focus.rs` | Apoio | "Abrir sessão": foca janela via X11/EWMH ou copia o diretório para o clipboard |
| `src/installer/` | Instalação | `settings.rs` edita `~/.claude/settings.json` (idempotente, com backup); `systemd.rs` gera a unit do usuário |
| `src/status.rs` | CLI | `sentinel status`: lista sessões e pendentes via `/v1/sessions` |
| `tests/` | Testes | Testes de integração: fluxo de permissão, eventos, API, hook CLI, instalador |
| `.specs/` | Docs | Specs por feature, decisões (AD-001 a AD-010) em `STATE.md`, provas e verificações |
| `dev/` | Build | `Dockerfile` + wrapper `dev/cargo`: toolchain Rust só dentro do container (AD-005) |

## Conceitos de baixo nível

Os pontos difíceis do projeto são concorrência (quem decide um pedido) e confiança (de onde vem um clique). Cada item abaixo aponta o arquivo onde mora.

**1. Um pedido = uma future com corrida.** Em `daemon/permission.rs`, o handler cria um pedido pendente com um canal `oneshot` e faz `tokio::select!` entre: clique ou fechamento (chega pelo `oneshot`), prazo de 120 s contado desde a chegada, e shutdown do daemon. O primeiro vence; `State::resolve` devolve `false` para o segundo, então um clique duplicado é ignorado.

**2. Limpeza via `Drop`.** Se o hook morre (você respondeu no terminal), o axum descarta a future do handler. O `PendingGuard` e o `ShowTask` implementam `Drop` e, ao serem descartados, removem o pendente e fecham a notificação, mesmo que ela ainda não tenha aparecido.

**3. Dispatcher de eventos.** O `DbusNotifier` publica `Action`, `Closed` e `OwnerChanged` num `broadcast`. Uma task em `server.rs` (`dispatch`) roteia pelo id da notificação: id de pedido → `permission::on_event`; id de status → `events::on_event` (Abrir sessão / Dispensar).

**4. Cliques antecipados.** O clique pode chegar antes de o daemon saber o id da notificação (a resposta do `Notify` ainda não voltou). O `State` guarda esses cliques numa fila `early` por até 5 s e os aplica quando o id é ligado ao pedido.

**5. Reinício do servidor de notificações.** Se o GNOME Shell reinicia, o novo servidor renumera ids a partir de 1. O D-Bus emite `NameOwnerChanged`; o notifier vira `OwnerChanged`, e `State::forget_notifications` incrementa uma *geração*, limpa a fila `early`, esquece ids de status e resolve como `Closed` todo pedido já mostrado. Com a geração, o daemon não fecha nem substitui ids que agora pertencem a outra notificação.

**6. Confiança no clique.** Qualquer processo no D-Bus de sessão pode emitir um sinal `ActionInvoked`. `notifier/dbus.rs` só aceita sinais cujo *sender* é o dono atual de `org.freedesktop.Notifications` (feature endurecimento-aprovacao).

**7. Confiança na porta.** Antes de mandar o token, `hook.rs` e `status.rs` usam `portcheck.rs` para ler `/proc/net/tcp` e confirmar que o socket em LISTEN na porta é do mesmo uid (AD-008). Porta de outro usuário = o hook desiste em silêncio.

**8. Texto que decide a aprovação.** `render.rs` transforma quebras de linha, controles, bidi, U+2028/U+2029 e espaços invisíveis em escapes visíveis. Texto acima de 200 caracteres vira 120 primeiros + … + 79 últimos, para o fim do comando continuar visível (AD-006). Edit/Write mostram o novo conteúdo; Bash com `dangerouslyDisableSandbox` mostra "⚠ fora do sandbox" e perde o "Sempre permitir".

**9. "Sempre permitir".** O daemon não inventa regras: devolve a primeira regra da primeira sugestão `addRules`/`allow` que o próprio Claude Code mandou, mostrada no corpo da notificação, com destino `userSettings` (AD-001, AD-007).

**10. Testabilidade.** Tudo que o usuário vê sai de funções puras em `render.rs`; o D-Bus fica atrás da trait `Notifier`, e os testes usam o `FakeNotifier` (`click`, `close_by_user`, `change_owner`) com o servidor em `127.0.0.1:0`.

## Como rodar, testar e depurar

Nenhuma toolchain Rust vai para o seu home: `dev/cargo` roda o cargo dentro de um container Docker (imagem `sentinel-dev:1.95-dbus`), e o binário gerado roda no host.

```bash
dev/cargo build --release        # gera target/release/sentinel
dev/cargo test                   # unit + integração (sobe um dbus-daemon de teste)
dev/cargo clippy

target/release/sentinel install    # hooks em ~/.claude/settings.json + unit systemd --user
target/release/sentinel status     # sessões e pedidos pendentes
target/release/sentinel uninstall  # remove só as entradas do Sentinel
```

- **Daemon em primeiro plano:** pare o serviço (`systemctl --user stop sentinel`) e rode `sentinel daemon` para ver o stderr.
- **Log de eventos:** `$XDG_STATE_HOME/sentinel/events.jsonl` (padrão `~/.local/state/sentinel/`), uma linha por pedido/evento com resultado e latência.
- **Config:** `config.json` opcional em `$XDG_CONFIG_HOME/sentinel/` com `port`, `timeout_secs`, `session_ttl_mins`.
- **Hook na mão:** `sentinel hook < tests/fixtures/permission_request.json` simula o Claude Code.
- **D-Bus:** `dbus-monitor --session "interface='org.freedesktop.Notifications'"` mostra `Notify`, `ActionInvoked` e `NotificationClosed`.

## Roteiro para explicar em 2 minutos

1. **Problema:** agentes do Claude Code param esperando permissão no terminal, e você só percebe quando volta para ele.
2. **Solução:** o Sentinel leva o pedido para uma notificação de desktop com Aprovar / Negar / Sempre permitir, e avisa quando um turno termina.
3. **Como:** um binário Rust com dois papéis. O `hook` é curto e síncrono, chamado pelo Claude Code; o `daemon` é assíncrono, fala D-Bus e guarda o estado.
4. **Fluxo:** hook → HTTP local com token → daemon → `Notify` no D-Bus → clique → decisão volta ao hook → JSON no stdout para o Claude Code.
5. **Regra de ouro:** o Sentinel nunca piora o caso base. Sem clique em 120 s, daemon parado ou qualquer erro, o hook sai sem resposta e o Claude Code pergunta no terminal.
6. **Segurança:** só loopback, token Bearer, checa o uid de quem escuta na porta, aceita cliques só do servidor de notificações real e mostra todo caractere que decide a aprovação.
7. **Robustez:** cada pedido é uma corrida `select!` (clique, timeout, desconexão, shutdown); `Drop` limpa o que sobrar; uma "geração" protege contra o GNOME Shell reiniciar e reusar ids.
8. **Próximo passo:** widget Tauri (AD-002), que também resolve o foco de janela no Wayland.
