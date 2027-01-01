# Revisão de afirmações contra o código

Feita em 2026-12-24 sobre os textos de `site/src/i18n/{pt,en}.json`, `site/src/content/{pt,en}/faq.md` e `site/src/data/product.json`, com o código de `126a45d` (o daemon, o widget e o instalador não mudaram nesta fase). As linhas do "abrir a sessão" são do código depois de trazer a `main` (2026-12-28); as outras referências continuam as de `126a45d`.

Resultados: **ok** = o código sustenta; **ressalva** = sustenta com uma condição que a frase não diz; **falha** = o código faz outra coisa.

Ficam fora os textos que só rotulam a interface da própria página (navegação, seletor de idioma, `Copiar`, skip link, títulos de seção).

## Textos trocados depois da revisão

O passo 2 e o passo 3 do "Como funciona" diziam mais que o produto. O Tech Lead decidiu a troca e o PM revisou o texto (2026-12-24); falta a revisão do dono antes do primeiro deploy.

- Antes: "Chega uma notificação, e o widget destaca o pedido com o comando inteiro." Com o widget aberto não há notificação.
- Antes: "Aprove, negue ou abra a sessão no lugar onde ela está rodando." Nem sempre há como voltar ao lugar onde a sessão roda.

## Limite conhecido do "abrir a sessão"

Valem para o passo 3 e para o recurso "Abrir a sessão com um clique", que o resume na mesma página (Tech Lead, 2026-12-29). Na `v0.5.0` o passo 3 diz que o Sentinel "tenta" trazer o terminal, e os limites estão na pergunta do FAQ sobre o botão Abrir (2027-01-01).

- **Wayland, fora do Orca:** o foco da janela só existe no X11 (`src/focus.rs:77-80`, `:189`). O FAQ diz.
- **Várias janelas do `gnome-terminal`:** o foco escolhe uma janela pelo processo (`_NET_WM_PID`) e guarda só a primeira de cada um (`src/focus.rs:719-775`). As janelas do `gnome-terminal` são do mesmo processo, então com várias abertas o `Abrir` pode trazer para a frente a janela errada. É do produto; a correção vai em um PR separado.
- **Sessão dentro do `tmux`, fora do Orca:** o servidor do `tmux` não tem janela entre os ancestrais, então o foco falha e, com o Claude ainda rodando, aparece o aviso "O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela. {diretório}" (`src/focus.rs:250-261`, `src/focus/orca.rs:35-37`); o diretório é copiado quando há ferramenta de área de transferência. O FAQ diz a exceção, junto com o GNU screen reanexado.

## Frases

| PT | EN | Prova | Resultado |
| --- | --- | --- | --- |
| Sentinel: aprove as ações do seu agente de IA sem sair do que está fazendo | Sentinel: approve your AI agent's actions without leaving what you are doing | `src/notifier/dbus.rs:230-232`, `widget/src/ui.rs:340-341` | ok |
| Seu agente de IA pede permissão. Você responde sem sair do que está fazendo. | Your AI agent asks for permission. You answer without leaving what you are doing. | `src/notifier/dbus.rs:230-232` | ok |
| Avisos na área de trabalho e um widget flutuante mostram o que cada sessão precisa. Você aprova ou nega com um clique. | Desktop notifications and a floating widget show what each session needs. You approve or deny with one click. | `src/daemon/events.rs:57-60`, `widget/src/model.rs:594-597`, `src/notifier/dbus.rs:230-232` | ok |
| {version} · gratuito · código aberto (Apache-2.0) | {version} · free · open source (Apache-2.0) | `Cargo.toml:10`, `LICENSE:2`; a versão vem da release (`site/src/data/release.mjs`) | ok |
| Widget do Sentinel com uma sessão pedindo permissão para um git push, uma rodando e três terminadas. | Sentinel widget, in Portuguese, with one session asking permission for a git push, one running and three finished. | captura de `npm run capture` (`site/README.md`) | ok, o dono revisa a imagem |
| Você volta depois de cinco minutos e o agente esperava um "Sim" desde o início. | You come back after five minutes and the agent had been waiting for a "Yes" all along. | cenário de uso, não é promessa do produto | ok |
| Quem deixa agentes rodando em segundo plano perde tempo olhando o terminal para saber quem terminou, quem fez uma pergunta e quem está bloqueado. O Sentinel junta tudo num lugar que fica visível. | If you leave agents running in the background, you waste time checking terminals to see who finished, who asked a question and who is blocked. Sentinel puts it all in one place that stays visible. | `widget/src/model.rs:594-597`; fixado por padrão em `widget/src/persist.rs:30` | ok |
| Instale com um comando. Sem sudo e sem conta. Tudo vai para a sua pasta pessoal. | Install with one command. No sudo, no account. Everything goes into your home folder. | `install-release.sh:3-5`, `src/installer/binary.rs:91-92` | ok |
| O Sentinel avisa: no widget, ou por notificação quando o widget está fechado. | Sentinel alerts you: in the widget, or by notification when the widget is closed. | `src/daemon/permission.rs:113-121`, `:148-153`, `src/daemon/events.rs:57-60` | ok |
| Quatro estados, sempre na mesma ordem de urgência: Pede permissão, Esperando você, Rodando, Terminou. | Four states, always in the same order of urgency: Asking permission, Waiting for you, Running, Finished. | `widget/src/model.rs:594-597`, `:980-983`, `:218` | ok |
| Abrir a sessão com um clique | Open the session with one click | `widget/src/model.rs:963`, `src/daemon/session_actions.rs:17`, `src/focus.rs:176-261` | ok, resumo do passo 3 da mesma página; os limites estão na pergunta do FAQ sobre o botão Abrir |
| Widget sempre visível, que recolhe numa pílula | An always-visible widget that collapses into a pill | `widget/src/persist.rs:30`, `widget/src/ui.rs:1217`, `widget/src/ui.rs:120`, `widget/src/view.rs:30` | ok |
| Atalhos: Enter aprova, Esc nega | Shortcuts: Enter approves, Esc denies | `widget/src/model.rs:291-292` | ok |
| Atualização com um comando: sentinel update | Update with one command: sentinel update | `src/main.rs:107`, `src/update/mod.rs:102` | ok |
| Tema claro e escuro do sistema | System light and dark theme | `widget/src/ui.rs:66`, `:114`, `:316` | ok |
| Feito para rodar só na sua máquina | Built to run only on your machine | `src/daemon/server.rs:67`, `:75` | ok |
| Sem conta e sem nuvem | No account, no cloud | `src/token.rs:1`, `src/daemon/server.rs:75` | ok |
| Só sentinel version e sentinel update usam a rede, e só quando você digita | Only sentinel version and sentinel update use the network, and only when you type them | `src/main.rs:101-111`, `src/version.rs:10-12`; `status` e o widget usam `127.0.0.1` (`src/status.rs:49`, `widget/src/sse.rs:169`) | ok |
| Nunca atualiza sozinho | It never updates itself | `src/main.rs:107` é a única entrada de `update` | ok |
| Instalação sem sudo: tudo na sua pasta pessoal | No sudo: everything in your home folder | `install-release.sh:3-5`, `src/installer/mod.rs:177` | ok |
| Checksum SHA-256 conferido antes de instalar | SHA-256 checksum verified before installing | `install-release.sh:77-79` (antes da linha 88), `src/update/mod.rs:351` | ok |
| Código aberto (Apache-2.0), para você auditar | Open source (Apache-2.0), so you can audit it | `Cargo.toml:10`, `LICENSE:2` | ok |
| Desinstala removendo só o que instalou | Uninstall removes only what it installed | `src/installer/mod.rs:548`, `dev/accept.sh:421` | ok |
| Sem telemetria. O Sentinel só acessa o GitHub quando você instala, consulta a versão ou atualiza. | No telemetry. Sentinel only reaches GitHub when you install, check the version or update. | `install-release.sh:97-109`, `src/version.rs:10-12`, `src/main.rs:101-111` | ok |
| O daemon só escuta em 127.0.0.1 (porta 7777, configurável) e exige um token local. | The daemon listens only on 127.0.0.1 (port 7777, configurable) and requires a local token. | `src/daemon/server.rs:67`, `:75`, `:106`, `:149`, `src/config.rs:77` | ok |
| O checksum detecta arquivo corrompido, mas não prova quem publicou: ainda não há assinatura. Por isso o código e o instalador estão abertos para leitura. | The checksum detects a corrupted file, but it does not prove who published it: there is no signature yet. That is why the code and the installer are open to read. | `install-release.sh:77-79`; não há verificação de assinatura no instalador nem em `src/update/` | ok |
| Um comando baixa, confere o hash, instala e abre o widget. Versão atual: {version}. | One command downloads, checks the hash, installs and opens the widget. Current version: {version}. | `install-release.sh:77-88`, `src/installer/mod.rs:427-446` (sem sessão gráfica, abre no próximo login, dito no passo 2) | ok |
| Publicada em {date}. Baixar o pacote {version} | Released on {date}. Download the {version} package | dados da release (`site/src/data/release.mjs`) | ok |
| Sem wget? Use curl -fsSL no lugar de wget -qO-. Versão fixa: SENTINEL_VERSION={version} sh. | No wget? Use curl -fsSL instead of wget -qO-. Fixed version: SENTINEL_VERSION={version} sh. | `install-release.sh:21-26`, `:97-109` | ok |
| Com sessão gráfica o widget abre na hora. Sem ela, abre no próximo login. | With a graphical session the widget opens right away. Without one, it opens at your next login. | `src/installer/mod.rs:23-30`, `:427-446`, `src/installer/autostart.rs:43` | ok |
| Prefere ler antes de rodar? Baixe o script, leia com less, rode com sh | Prefer to read it first? Download the script, read it with less, run it with sh | `install-release.sh:1-9`; comandos rodados abaixo | ok |
| Instalação manual: baixe o tarball e o SHA256SUMS na página da versão e rode sha256sum -c --ignore-missing SHA256SUMS. | Manual install: download the tarball and SHA256SUMS from the release page and run sha256sum -c --ignore-missing SHA256SUMS. | `install-release.sh:52-65`, `:77-79` | ok |
| Linux x86_64 com systemctl --user, sessão D-Bus e serviço de notificações | Linux x86_64 with systemctl --user, a D-Bus session and a notification service | `install-release.sh:19-20`, `src/installer/mod.rs:128`, `src/notifier/dbus.rs:32` | ok |
| wget ou curl, tar, gzip, sha256sum | wget or curl, tar, gzip, sha256sum | `install-release.sh:21-29` | ok |
| gnome-terminal (só para abrir uma sessão já fechada) | gnome-terminal (only to open a session that already closed) | `src/focus.rs:100-104`, `:235-248` | ok |
| GTK 4.8 e libadwaita 1.2 (X11, ou Wayland via XWayland) | GTK 4.8 and libadwaita 1.2 (X11, or Wayland through XWayland) | `widget/Cargo.toml:15`, `:17`, `widget/src/env.rs:74`, `README.md:48` | ok |
| Ubuntu 24.04 (completo) e Debian 12 (widget). Ubuntu 22.04 não é suportado. Fedora, Arch e KDE não foram testados | Ubuntu 24.04 (full) and Debian 12 (widget). Ubuntu 22.04 is not supported. Fedora, Arch and KDE have not been tested | `dev/accept.sh:419-421`, `:449-451`; Ubuntu 22.04 tem GTK 4.6, abaixo do mínimo (`.specs/STATE.md:283`) | ok |
| Funciona no Mac ou no Windows? Hoje só no Linux. | Does it work on Mac or Windows? Today, Linux only. | `install-release.sh:19-20` | ok |
| Preciso de conta ou pago algo? Não. É gratuito e de código aberto. | Do I need an account or to pay? No. It is free and open source. | `LICENSE:2` | ok |
| Funciona na minha distribuição? Testamos Ubuntu 24.04 e Debian 12. Outras podem funcionar, mas ainda não foram testadas. | Does it work on my distribution? We tested Ubuntu 24.04 and Debian 12. Others may work, but have not been tested. | `dev/accept.sh:419-421`, `:449-451` | ok |
| Como desinstalo? Rode sentinel uninstall. Ele mantém as suas configurações e os backups. | How do I uninstall it? Run sentinel uninstall. It keeps your settings and backups. | `src/main.rs:96`, `src/installer/mod.rs:548` | ok |
| Contato: {contact} / issues do GitHub | Contact: {contact} / GitHub issues | `site/src/data/product.json` (e-mail aprovado pelo dono) | ok |
| Claude Code é marca da Anthropic. Os nomes dos demais agentes pertencem aos seus donos. O Sentinel é um projeto independente. | Claude Code is a trademark of Anthropic. The names of the other agents belong to their owners. Sentinel is an independent project. | nota de marca (spec, WEB-14) | ok |

## Textos conferidos na `v0.5.0`

2027-01-01, código da tag `v0.5.0` (`src/`, `widget/src/` e `install-release.sh` iguais aos da `main` nesta data). Só as frases abaixo foram conferidas nesta versão; as demais continuam com a revisão de cima.

| PT | EN | Prova | Resultado |
| --- | --- | --- | --- |
| Aprovar ou negar pela notificação ou pelo widget; comando longo só se aprova no widget, ou no terminal acima de 4.000 caracteres | Approve or deny from the notification or the widget; long commands are approved only in the widget, or in the terminal above 4,000 characters | `src/render.rs:8`, `:137`, `:352-372`; `README.md`, "Permission requests" | ressalva: `Write` e `Edit` do Claude Code mostram um trecho e mantêm os botões |
| Se o Sentinel estiver parado, o agente funciona como sempre e segue as próprias regras de permissão; o Sentinel não aprova nada sozinho. | If Sentinel is stopped, your agent works as usual and follows its own permission rules; Sentinel approves nothing on its own. | `src/hook.rs:3-4`, `:47-76`; `src/installer/agents/opencode_plugin.js` (só responde com a decisão do daemon); `src/hook/cursor.rs:1-2` | ok |
| Claude Code 2.1.326 ou mais novo; opencode v2 e Cursor CLI, opcionais | Claude Code 2.1.326 or newer; opencode v2 and Cursor CLI, optional | `src/installer/mod.rs:21`; `README.md`, "Agents" (opencode v1 não é suportado) | ok; não há versão mínima confirmada do Cursor CLI |
| Binários em ~/.local/bin; hooks do Claude Code em ~/.claude/settings.json (com backup); se detectados, o plugin do opencode em ~/.config/opencode/plugins/sentinel.js e as entradas do Cursor em ~/.cursor/hooks.json; serviço de usuário habilitado; widget no autostart. | Binaries in ~/.local/bin; Claude Code hooks in ~/.claude/settings.json (with a backup); when detected, the opencode plugin in ~/.config/opencode/plugins/sentinel.js and the Cursor entries in ~/.cursor/hooks.json; user service enabled; widget in autostart. | `src/installer/mod.rs`, `src/installer/agents/mod.rs:132-145`, `opencode.rs:10`, `cursor.rs:11` | ok |
| Desinstalar remove os hooks do Claude Code, o plugin do opencode, as entradas do Cursor, o serviço, o autostart, os ícones e os binários, e mantém suas configurações e os backups. | Uninstalling removes the Claude Code hooks, the opencode plugin, the Cursor entries, the service, autostart, icons and binaries, and keeps your settings and backups. | `src/installer/mod.rs:556-607`, `src/installer/autostart.rs:74` | ok |
| Com o Claude Code e o opencode v2 você aprova e nega pelo Sentinel. Com o Cursor CLI, o Sentinel só acompanha as sessões: mostra quando rodam e terminam, mas não aprova nem nega. | With Claude Code and opencode v2 you approve and deny from Sentinel. With the Cursor CLI, Sentinel only follows your sessions: it shows when they run and finish, but does not approve or deny. | `README.md`, "Agents"; `src/hook/cursor.rs:1-2` | ok |
| Sentinel avisa quando seu agente de IA precisa de você: aprovar permissões pela notificação na área de trabalho ou pelo widget flutuante, no Linux. | Sentinel tells you when your AI agent needs you: permission approval from desktop notifications or a floating widget, on Linux. | `README.md`, "Agents" e "Permission requests" | ok |
| Para agentes de IA no Linux | For AI agents on Linux | `README.md`, "Agents" | ok |
| Aprove, negue ou abra a sessão: no Orca, o Sentinel vai direto ao workspace; fora dele, tenta trazer o terminal para a frente. | Approve, deny, or open the session: in Orca, Sentinel goes straight to the workspace; elsewhere, it tries to bring the terminal to the front. | `src/focus.rs:176-261`; `README.md`, "Abrir" | ok, com os limites no FAQ |
| No Orca, abre o workspace da sessão. Fora do Orca, no X11, traz o terminal para a frente, exceto em sessões dentro do tmux ou do GNU screen reanexado. No Wayland, o Sentinel não consegue trazer a janela para a frente. Se a sessão já fechou, abre um gnome-terminal com ela retomada. Com o opencode fora do Orca, mostra a pasta e o comando para retomar. | In Orca, it opens the session's workspace. Outside Orca, on X11, it brings the terminal to the front, except for sessions inside tmux or a reattached GNU screen. On Wayland, Sentinel cannot bring the window to the front. If the session already closed, it opens gnome-terminal with it resumed. With opencode outside Orca, it shows the folder and the command to resume. | `src/focus.rs:77-80`, `:176-261`; `README.md`, "Abrir" | ok; continua o limite das várias janelas do `gnome-terminal` |
| Com quais agentes funciona? / Como funciona o botão Abrir? | Which agents does it work with? / How does the Open button work? | perguntas do FAQ, sem afirmação | ok |

A captura do widget e os cartões de compartilhamento são do pacote publicado da `v0.5.0` (`npm run capture -- v0.5.0`).

## Execução em contêiner Ubuntu 24.04

2026-12-24, contêiner `ubuntu:24.04` limpo, com os comandos de `product.json` contra a release publicada `v0.4.1`. O contêiner não tem systemd: `systemctl` foi um stub que registra as chamadas e o daemon foi iniciado à mão.

| Comando | Resultado |
| --- | --- |
| instalação (`wget -qO- … \| sh`) | saiu 0, com os avisos esperados (sem `claude`, `PATH`, sem sessão gráfica) |
| baixar e rodar o script (`wget -qO install-release.sh …`, `sh install-release.sh`) | saiu 0 |
| `sentinel status` | "Nenhuma sessão ativa." |
| `sentinel version` | saiu 0 |
| `sentinel update --check` | "Já está na versão v0.4.1, a mais recente." |
| `sentinel update` | saiu 0 |
| `sentinel uninstall` | saiu 0; `~/.local/bin` vazio, token e backup das configurações mantidos, `disable --now` registrado |

## OK

- Tech Lead: pendente.
- Dono (inglês e imagem): pendente.
