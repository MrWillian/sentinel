## Funciona no Mac ou no Windows?

Hoje só no Linux.

## Com quais agentes funciona?

Com o Claude Code e o opencode v2 você aprova e nega pelo Sentinel. Com o Cursor CLI, o Sentinel só acompanha as sessões: mostra quando rodam e terminam, mas não aprova nem nega.

## Como funciona o botão Abrir?

No Orca, abre o workspace da sessão. Fora do Orca, no X11, traz o terminal para a frente, exceto em sessões dentro do tmux ou do GNU screen reanexado. No Wayland, o Sentinel não consegue trazer a janela para a frente. Se a sessão já fechou, abre um {cmd.gnomeTerminal} com ela retomada. Com o opencode fora do Orca, mostra a pasta e o comando para retomar.

## Preciso de conta ou pago algo?

Não. É gratuito e de código aberto.

## Funciona na minha distribuição?

Testamos Ubuntu 24.04 e Debian 12. Outras podem funcionar, mas ainda não foram testadas.

## Como desinstalo?

Rode {cmd.uninstall}. Ele mantém as suas configurações e os backups.
