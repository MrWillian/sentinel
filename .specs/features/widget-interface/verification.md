# Medições do redesenho

Medido em 2026-12-02 neste computador (GNOME Shell 46, Wayland). Binários de `dev/cargo build --release -p sentinel -p sentinel-widget`. A janela de release ficou mapeada (`Sentinel`, 340 px) e ociosa. O daemon já estava no ar, sem sessão nova aberta por esta medida, e não foi reiniciado.

| Processo | Agora | Fase 6 | Meta da fase 6 |
| --- | --- | --- | --- |
| `sentinel-widget` | 178532 KiB (174 MB); CPU ociosa 0,8% | 161704 KiB (158 MB); CPU não registrada | ≤ 80 MB |
| `sentinel daemon` | 6828 KiB (6,7 MB) | 7192 KiB (7,0 MB) | ≤ 30 MB |

A amostra do widget é depois de 8 s mapeado, e a CPU é a dos 5 s seguintes. Uma amostra aos 2 s deu 174376 KiB e 0,7%.

O daemon continua abaixo da fase 6 e dos 30 MB. O widget fica 16828 KiB acima dos 158 MB da fase 6, cerca de 10%. A fase 6 não registrou CPU; a ociosa desta medida ficou abaixo de 1%.

`ldd target/release/sentinel` não lista `libgtk`, `libadwaita` nem `libgdk`. `ldd target/release/sentinel-widget` lista `libgtk-4`, `libadwaita-1` e `libgdk_pixbuf-2.0` (puxada pelo GTK). `cargo tree -p sentinel-widget --depth 1` tem como UI `gtk4`, `libadwaita` e `gdk4-x11`. Não entrou outro toolkit.

O accent nas capturas deste host saiu oliva (ponto, Aprovar, alfinete e Esperando você), não o azul do mockup. É o accent do sistema. O `--capture` não troca essa cor.

## Correções do teste do dono (fase 6)

Medido em 2026-12-03 nesta máquina, com os binários de debug `./target/debug/sentinel daemon` e `./target/debug/sentinel-widget`, numa instância isolada com `DISPLAY=:0` (GNOME 46, Mutter) e também num `Xephyr` sem window manager.

| Defeito | Causa | Correção | Prova |
| --- | --- | --- | --- |
| 1. Ícones fora do centro | `GtkBox` vertical dava ao `GtkImage` dos cards a altura natural (16 px), que ficava no topo do quadrado; o título não tinha `valign` e os botões do cabeçalho também não | `vexpand` no ícone com `halign`/`valign` centro; `valign` centro no título, no alfinete e na seta | capturas `*.running.png`; ícone a 16 px no centro do quadrado de 40 px |
| 2. Pílula quebrada ao recolher | a pílula tinha `hexpand` e a janela recebia sempre `set_default_size(340, 64)`; a largura natural nunca entrava | `halign` início e `hexpand` falso na pílula; a janela assume a medida natural dela ao recolher e volta a 340×620 ao expandir | recolhido mediu 163×45 (sem texto picado nem listras) e 157×34 em outro conteúdo; x/y e `pinned` iguais nos dois sentidos |
| 3. JSON grande espremido | cada linha do bloco mono era uma `Box` horizontal com a ferramenta e um label `hexpand`; sobrava pouco para o texto | uma só `Label` quebrável (`WordChar`, sem elipse) ocupando a largura útil do card, com a ferramenta pintada por atributo Pango | pedido `AskUserQuestion` com 217 caracteres ocupou a largura toda e o card cresceu em altura |
| 4. Alfinete não funciona | o corpo inteiro estava dentro de um `gtk4::WindowHandle`, cujo gesto pega o clique da área toda | só o ponto, o título e a contagem ficam num handle; os botões ficam fora; o `_NET_WM_STATE_ABOVE` se repete 0/120/500 ms depois do clique | `xprop` com o Mutter: `pinned` alterna e `_NET_WM_STATE_ABOVE` entra e sai em 4 cliques seguidos, sobrevive a redraw e a recolher/expandir |
| 5. Ponto não muda com o daemon parado | o shutdown gracioso do daemon esperava a `GET /v1/stream` aberta, então o processo nunca saía no `SIGTERM` e o widget nunca via o stream cair | a stream termina no `watch` de parada; o widget repinta quando `down` muda | teste `daemon_stops_with_an_open_stream` falha sem a correção e passa com ela; ponto caiu ao tom de desconectado em ≤1 s e voltou ao de conectado quando o daemon subiu, com `Daemon parado` visível |

Limite desta medida: o `Xephyr` não tem window manager, então `_NET_WM_STATE` só foi conferido no `DISPLAY=:0`; e o dono precisa reiniciar `./target/debug/sentinel-widget` (e o daemon, se estiver rodando) para pegar o binário novo.

## Terceira rodada (binários de 22h)

Medido em 2026-12-03 nesta máquina, GNOME 46 em Wayland com o widget em XWayland (`GDK_BACKEND=x11`), numa instância isolada do `control-sentinel` no `DISPLAY=:0`.

| Defeito | Causa | Correção | Prova |
| --- | --- | --- | --- |
| 1. Pílula recolhida sai em listras | `paint` chamava `set_default_size` com a janela já mapeada; o tamanho só chegava ao compositor no frame seguinte, então o conteúdo estreito era apresentado na alocação antiga de 340×620. Pior: a pílula não tinha fundo próprio fora da cena de `--capture`, então o que estava atrás aparecia | `configure_window` no X11 no mesmo turno (min=max do `set_resizable(false)` continua valendo) e superfície opaca da pílula (`.pill-surface .pill`) | recolher/expandir 5× seguidas: 127×36, 157×34 e 163×45 dependendo do conteúdo, sem listras nem texto cortado; expandir volta a 340×620 em x/y igual |
| 2. Alfinete não segura no topo e não acende | faltava regra CSS para o ícone aceso; e o `_NET_WM_STATE_ABOVE` só era reaplicado no foco de mouse, não quando o Mutter regrava o estado ao mudar a janela ativa | `.flat.accent image { color: @accent_color; }` e reaplicação no `notify::is-active` (0/60/300 ms) | `xprop`: ligado → `_NET_WM_STATE_ABOVE` presente e ícone oliva; desligado → estado some e ícone volta ao cinza; foco em outra janela não derruba o estado enquanto o alfinete está ligado |
| 3. Aprovar só no segundo clique | o `EventControllerFocus` do card selecionava no `pressed` e a seleção disparava um `paint`; a árvore era reconstruída com o botão ainda pressionado, e o `clicked` nunca saía | selecionar não repinta mais (a seleção não tem estado visual; só decide Enter/Esc) | A/B no mesmo pixel: código antigo deixou o pedido pendente no 1º clique; com a correção o 1º clique grava `decision: allow`, `source: widget` |
| 4. `Abrir` só copia o diretório | `focus::open_session` não tinha caminho nenhum no Wayland, e as sessões chegam sem `claude_pid` | o deep link `claude://` foi tentado na terceira rodada e ficou de fora: o Claude Desktop só resolve ids `local_*`/`cse_*` e as sessões chegam como UUID. O caminho atual está na AD-028 (PR #27 e #28): worktree do Orca pela cadeia do hook e pelo `cwd`, terminal com `claude --resume` só com o `claude` conhecido e ausente (`comm` + `starttime`), senão o aviso com o diretório copiado | `focus::tests::orca_session_activates_the_worktree_without_notifying`, `focus::tests::session_outside_a_worktree_starts_a_resume_terminal`, `focus::tests::fallback_copies_dir_or_shows_session_path`, `focus::tests::a_session_without_a_known_claude_only_shows_the_notice`, `focus::tests::a_reused_pid_is_not_a_live_claude` e `tests/widget_sessions.rs::open_route_uses_focus_open_session` |
| 5. `&gt;` e `&amp;` na tela | `render::permission` escapava o corpo para a notificação (markup) e o mesmo texto ia para `PendingRequest.body`, que o widget desenha sem markup | `permission_plain` separa as duas formas: escapada só na notificação, crua no stream/widget | `pending_body_reaches_the_widget_unescaped` (integ.) e `permission_plain_body_keeps_the_shell_operators_unescaped`; notificação continua com `&gt;`/`&amp;` |

Limites desta rodada: o compositor não deixa capturar a tela inteira (`org.gnome.Shell.Screenshot` nega, `grim` precisa de `wlr-screencopy`), então o empilhamento sobre uma janela Wayland nativa não foi fotografado; o que se conferiu foi o `_NET_WM_STATE` via `xprop` e o arrasto sintético, que o Mutter desta sessão não honra para XTest. O id das sessões do dono é um UUID, que o Claude Desktop não resolve, então o `Abrir` cai no aviso honesto até o hook passar o id do Claude (ou o `claude_pid`).

## Quinta rodada (pílula fatiada no compositor)

Medido em 2026-12-06 nesta máquina, GNOME 46 em Wayland com o widget em XWayland. A prova foi feita pelo **portal `org.freedesktop.portal.Screenshot`**, que é o único caminho que devolve o que o compositor mostra nesta sessão; `import -window`, `xwd -id`, `grim`, `import -root` e `org.gnome.Shell.Screenshot` não servem.

| Defeito | Causa | Correção |
| --- | --- | --- |
| Pílula recolhida sai em listras verticais pretas | `paint` chamava `ConfigureWindow` cru pelo x11rb para mudar o tamanho da janela. A janela mudava por baixo do GTK, que continuava desenhando na alocação antiga: o compositor mostrava o buffer maior recortado nos 157×34 novos. Medido no portal: 16 px de conteúdo alternando com 16 px de preto puro, e nenhuma listra fora do retângulo da janela — ou seja, o defeito era só na superfície dessa janela, não no desktop nem no buffer do GTK (que o `import` mostrava perfeito) | `resize` usa `set_default_size` + `queue_resize` e `resizable` é reativado durante a negociação para não prender min=max no tamanho antigo, voltando a `false` 50 ms depois. Nenhuma chamada ao X11 |

Prova pelo compositor: com a pílula, as colunas totalmente pretas dentro do retângulo de 157×34 são só a coluna 0 (o canto arredondado), e a luminância média fica em 56; antes, metade das colunas era preto puro. Conferido em três ciclos expandir/recolher e também abrindo já recolhido.

## Instância única

Medido em **2026-12-06** por **Dev II** (não pelo dono), na sexta rodada do teste do dono, com o binário de debug `target/debug/sentinel-widget` desta worktree no commit **`e17328b`**. Prova aceita pelo Dev III em 2026-12-06 com estas ressalvas registradas explicitamente.

### Como foi feito

1. Com um widget já aberto e mapeado (`xwininfo -root -children` mostrava a janela `Sentinel`), lancar de novo o mesmo binário: `./target/debug/sentinel-widget`.
2. Esperar o segundo lançamento terminar (ele sai assim que entrega o `activate` ao processo existente) e repetir as duas contagens.

### O que foi observado

- `xwininfo -root -children` continuou mostrando **uma única** janela com o título `Sentinel`; não apareceu uma segunda.
- `pgrep -f 'target/debug/sentinel-widget'` continuou listando **um único** PID: o segundo lançamento não criou processo próprio que ficasse vivo.

Resultado: a segunda execução apresentou a janela existente em vez de empilhar outra, que é o que a AD-031 e a UIW-44 pedem.

### Por que esta medição vale para a main

O trecho que decide a instância única não mudou entre `e17328b` e a `main`: `git diff e17328b origin/main -- widget/src/ui.rs` não tem nenhuma diferença nas linhas do guard `app.active_window()` / `present()` nem no `ApplicationFlags::FLAGS_NONE`. O código medido é o que está na main.

### Ressalvas

- O estado do `pinned` no instante da medição não foi anotado. Para a instância única isso não muda a conclusão: a contagem de janelas e de processos é o que a prova mede. O item 4 abaixo, sobre o `_NET_WM_STATE`, **não** foi medido nesta rodada.
- A medição foi de janela e de processo, não do empilhamento visual pelo compositor (a captura de tela inteira não funciona nesta sessão; ver a quinta rodada).
- Não foi refeita depois, porque o spike de performance ocupa a sessão gráfica desde então.

O que medir, se um dia for refeito com a tela livre:

1. `xwininfo -root -children | grep -c Sentinel` conta as janelas cujo título é `Sentinel`; tem de ser 1.
2. `pgrep -c sentinel-widget` conta os processos; tem de ser 1.
3. Disparar um segundo `sentinel-widget` e repetir as duas contagens depois de 2 s: continuam 1 e 1, e a janela existente vem para a frente (o compositor mostra a mesma janela, não uma nova).
4. `xprop -id <xid> _NET_WM_STATE` continua batendo com o `pinned` de `widget.json`: o segundo lançamento não muda o estado da janela que já existia.

O código a conferir é o guard `app.active_window()` no começo de `widget::ui::build` (`widget/src/ui.rs:34`). Nenhum teste cobre esse caminho, porque `active_window()` só responde com um app mapeado.

## Pin (`_NET_WM_STATE_ABOVE`): diagnóstico de 2026-12-11

Bug do dono: com o alfinete ligado o widget travava a posição mas não ficava por cima das
outras janelas. GNOME Wayland, widget via XWayland (`GDK_BACKEND=x11`).

**O caso é (a) da ordem do Tech Lead: a mensagem não saía do processo.** Nada de o Mutter
recusar, nada de empilhamento entre XWayland e Wayland nativo, nada de o estado ser
desfeito depois.

Medido na sessão do dono, sem reiniciar o widget dele (PID 6371, janela `0x800004`):

1. **A mensagem do widget está certa.** A mesma mensagem, vinda de fora — `ClientMessage`
   para a raiz, `_NET_WM_STATE`, `data=[1, 264, 0, 0, 0]`, máscara
   `SubstructureRedirect|SubstructureNotify`, fonte 0 —, aplica o `ABOVE` na hora, e o
   estado fica. É o que o `wmctrl` já tinha mostrado.
2. **Nada do widget chegava à raiz.** Com um observador de `ClientMessage` na raiz e um
   `xprop -spy` na janela, acionando o pin: as únicas mensagens de `_NET_WM_STATE` eram as
   do próprio Mutter (`data=[0, 267, 0, 1, 0]`, o state interno dele). Nenhuma do widget.
3. **O processo do autostart já começou errado.** O widget aberto pelo autostart às 21:08
   tinha `pinned:true` no `widget.json` e `_NET_WM_STATE` vazio: o envio do map e os
   retries de 50/400/1200 ms não pegaram. Com o pin desligado, o estado continuou com o
   `ABOVE` — a remoção também não saía. Ou seja, o estado não acompanhava o pin em
   nenhuma direção.
4. **Processos abertos depois aplicaram o `ABOVE`.** Instâncias novas do mesmo binário
   instalado, numa sessão e num HOME próprios, terminaram com `_NET_WM_STATE_ABOVE` na
   janela, e as mensagens do widget apareceram na raiz. Recolher e expandir não estragou
   o xid.

**Por que passou despercebido:** o caminho todo descartava retorno (`let Ok(..) else
{ return; }` e `let _ =`), e o autostart abre o widget com o stdio em `/dev/null`, então
nem stderr sobrava. Não foi possível ver o `write` no socket: `strace` é bloqueado nesta
máquina (`ptrace_scope=1`, attach negado), e reiniciar o widget esconde o sintoma, porque
o processo novo funciona.

**Correção (AD-037):** uma conexão X11 só, guardada no processo, que envia os pedidos e
observa `PropertyNotify` de `_NET_WM_STATE` **e** do ICCCM `WM_STATE` na própria janela; os
timers saíram; o pin só é enviado quando o WM já tomou a janela (antes disso a EWMH manda o
WM ignorar, e no autostart a janela abre sem foco, então nada viria corrigir); a posição
salva é reposta no mesmo gatilho; falhas e envios vão para `~/.local/state/sentinel/widget.log`.

Provas desta correção:

- `run unit | test x11::tests::the_pin_decides_and_the_current_state_only_says_what_is_missing ... ok`
  — a função pura: com o estado ilegível nunca manda nada; com o pin ligado só manda
  `Add` quando falta o `ABOVE`; com o pin desligado só manda `Remove` quando ele está lá.
- `run unit | test x11::tests::only_a_lost_connection_is_worth_dropping_the_connection ... ok`
  — `ReplyError::X11Error` (erro de protocolo) não derruba a conexão; `ConnectionError`
  derruba. É o que evita perder a seleção de `PROPERTY_CHANGE` por um `BadWindow`.
- `run unit | test x11::tests::the_saved_position_is_restored_only_when_it_did_not_take ... ok`
  — reposição da posição: não mexe quando já está lá, nem pela moldura do WM (2 px), e
  nunca move quando não havia posição salva.
- `run host | test x11::tests::becoming_managed_is_reported_so_the_pin_waits_for_it --ignored ... ok`
  — a ordem real: a janela mapeia, `is_managed` lê `false`, o WM grava `WM_STATE` e a
  notificação chega ao handler, que é o que faz o `apply_pin` sair sem timer. Ignorando o
  `WM_STATE` no `pump_state_changes`, o teste falha com "taking the window over reached the
  handler".
- `run unit | test x11::tests::the_pin_waits_until_the_window_is_managed ... ok` — o pin só
  é pedido com `WM_STATE` presente; estado ilegível não é motivo para mandar.
- `run host | test x11::tests::a_state_write_by_someone_else_reaches_the_watch --ignored ... ok`
  — escreve `_NET_WM_STATE` numa janela própria, como o Mutter faz, e exige que a conexão
  compartilhada reporte a mudança. Desligando o `unix_fd_add_local`, falha com "the change
  was reported once".
- `run host | test x11::tests::a_write_queued_during_a_reply_still_reaches_the_watch --ignored ... ok`
  — a escrita chega e é lida pela resposta de um `get_property`; sem a drenagem agendada o
  evento fica na fila interna do x11rb e o teste falha com "the queued event still reached
  the handler". Este é o caso que o review apontou: é o instante em que o Mutter regrava o
  estado ao focar.
- `run host | test x11::tests::the_watch_and_the_pin_come_back_after_a_reconnect --ignored ... ok`
  — depois de derrubar a conexão, o próximo uso reconecta, refaz a seleção e volta a ver as
  escritas; sem a reposição no reconectar o teste falha com "the watch came back with the
  new connection".
- `run unit | test log::tests::a_line_is_appended_to_the_state_file ... ok` e
  `run unit | test log::tests::a_big_file_rotates_once_and_a_new_one_starts ... ok`.

Os três testes de host precisam cada um da sua própria invocação (`--ignored` com o nome do
teste), porque o GTK só inicializa uma vez por processo, como os outros testes de host
deste repositório.

Ponta a ponta, num servidor X privado (`Xephyr`) com um gerenciador mínimo que aplica
`_NET_WM_STATE`, sem tocar na sessão do dono: o widget pediu o `ABOVE` **uma vez** (o código
antigo mandava de três a seis) e o estado terminou como `_NET_WM_STATE_ABOVE`. Limpando a
propriedade por fora, como uma regravação do WM faz, o widget reparou, registrou o reenvio e
parou; a contagem não voltou a subir, então não há laço de reenvio.

E, na ordem que o autostart reproduz — mapear, esperar, **só então** o WM gravar `WM_STATE`,
ignorando todo `_NET_WM_STATE` e todo `ConfigureRequest` antes disso —, com a janela abrindo
sem foco: o log mostrou `not managed yet; waiting for WM_STATE`, dois segundos e meio depois
`the window manager took … over`, a reposição da posição, e por fim
`asked for _NET_WM_STATE_ABOVE`. A janela terminou em `_NET_WM_STATE_ABOVE`, na posição
`999,125` do `widget.json`, e o log parou em 5 linhas (sem laço).

**A prova final depende do dono** e tem de cobrir os dois pontos que o código novo assume:
no próximo login, o widget aberto pelo autostart (sem foco), com o pin ligado, tem de
terminar com `_NET_WM_STATE_ABOVE`, e a janela tem de voltar ao `x`/`y` do `widget.json`
(o log registra `pin: the window is at … restoring` quando a reposição acontece). O
`widget.log` tem de mostrar o pedido.

## Flakes conhecidos da suíte

Registrados para não virarem investigação nova a cada aparição. Nenhum deles é do produto: são testes.

| Teste | Frequência observada | Situação |
| --- | --- | --- |
| `hook_cli::hook_malformed_user_prompt_submit_is_silent` | 1 em 33 rodadas da suíte completa (2026-12-07/08); não reproduzido depois | Conhecido, **não investigado**. Passa 10/10 isolado. Voltar a ele só se reaparecer no CI. |
| `api::tests::posts_decision_body_and_bearer` | 1 em 40 isolado, antes do conserto | Corrigido: o servidor de teste lê o corpo pelo `Content-Length`. |
| `widget_fallback::quiet_shutdown_answers_null_decision` | ~1 em 14, antes do conserto | Corrigido: `biased` com `stopping` antes de `left`, e a flag de shutdown é checada antes do `ShowTask::spawn`. |
| `focus::tests::orca_session_activates_the_worktree_without_notifying` | 1 em 10-20 rodadas completas, antes do conserto | Corrigido: `ETXTBSY` no `Command::spawn` (fork de irmão herdando o fd de escrita), agora com retry só de `ExecutableFileBusy` e orçamento de 1 s. |
| `tests/widget_fallback.rs::late_fallback_keeps_arrival_deadline` | 1 em 8 rodadas completas, antes do conserto | Corrigido: a asserção passou a usar o `latency_ms` do daemon (chegada → resolução) em vez do relógio do teste antes do `spawn`. |

Duas armadilhas de ambiente que já produziram falhas irregulares e não são flake de código:

- **Disco cheio.** Em 2026-12-09 o `/` chegou a 100% e `sentinel install` devolvia `No space left on device`; `install_prints_installed_binary_path` falhou 2 em 8 rodadas. Conferir `df -h` antes de chamar um teste de intermitente.
- **Build de outra worktree na mesma máquina.** Os testes deste repositório medem tempo em alguns pontos; dois `cargo test --workspace` simultâneos (por exemplo, de outra worktree do Sentinel) inflam a carga e podem fabricar falha. Rodar uma suíte por vez.

