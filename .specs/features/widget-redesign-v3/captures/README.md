# Capturas do widget v3

`<nome>.png` é a referência (mockup). `<nome>.running.png` vem do widget:
`sentinel-widget --capture v3-<nome> <arquivo>`, com o mesmo tamanho da referência.

O expandido é desenhado na altura natural do widget (340 × 760) e reduzido para caber no
canvas 776 × 1230 com a margem branca de 20 px, para os três cartões `Terminou` ficarem
visíveis. Por isso o texto sai cerca de 20% menor que na referência.

## Divergências do widget real em relação ao mockup (pendências do widget, não da captura)

- A linha da sessão (`dev-mobile · Pede permissão · 40 s`) aparece acima da faixa âmbar:
  vem de `session_card` em `widget/src/view.rs` (~130 px).
- Espaçamentos e alturas maiores que os do mockup (~160 px; as linhas de `Terminou` têm
  100 px de passo contra 82).
- Sem gradiente de fundo: `widget/src/style.css` não usa `@sentinel_bg_*`; a janela fica
  com o fundo do tema do sistema. A captura mostra o que o widget desenha.
