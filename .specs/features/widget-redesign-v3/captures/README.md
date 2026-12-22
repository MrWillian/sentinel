# Capturas do widget v3

`<nome>.png` é a referência (mockup). `<nome>.running.png` vem do widget:
`sentinel-widget --capture v3-<nome> <arquivo>`, com o mesmo tamanho da referência.

O expandido é desenhado em 340 × 595 (a altura da referência), em escala 2 e 1:1 no canvas
776 × 1230, com a margem branca de 20 px em cima e embaixo e 48 px dos lados. É o conteúdo
da janela, sem a moldura e a sombra da janela (a captura é a área que o widget pinta).
Gerado no contêiner `sentinel-perf:noble` (GTK 4.14, libadwaita 1.5) com Xvfb,
`GDK_SCALE=2`, fonte `Ubuntu Sans 11` e o renderer Cairo.

## Divergências do widget real em relação ao mockup

Resolvidas na 0.4.1 (#77 e #78): o gradiente de fundo da paleta (160°, claro e escuro) e as
alturas do expandido (a sessão com pedido é só o cartão âmbar, sem a linha acima da faixa,
nem o título do grupo; espaçamentos na grade de 4 px).

O que sobra, de propósito:

- A fonte é a do sistema (o mockup usa 11,5 a 17 px fixos): os textos saem um pouco maiores e
  o rótulo do contador quebra em `precisa` / `de você` (o mockup quebra `pede` / `permissão`;
  o rótulo é o da spec V3-03).
- Os espaçamentos ficam na grade de 4 px (o mockup usa 7, 9, 10, 11 e 14): o passo das
  linhas de `Terminou` é 80 px na captura (40 lógicos) contra 82 da referência, e o conteúdo
  cabe nos 595 px lógicos da referência sem rolar.
- O cartão de `Rodando` tem duas linhas (nome e estado), como a AD-045; o mockup tem uma
  (~56 px contra 40).
- O título de grupo (`Rodando`, `Terminou`) está em caixa alta, e o grupo `Pede permissão`
  fica sem título quando todas as sessões têm o cartão âmbar.
- Sem canal alfa na janela, os cantos ficam quadrados com o gradiente; a captura mostra só
  o conteúdo, sem o raio de 22 px do mockup.
