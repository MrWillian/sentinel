# Teste técnico: redimensionar a janela (T8)

Data: 2026-12-13. Feito no XWayland do dono (GNOME Wayland, `DISPLAY=:0`), com OK dele.
Protótipo descartável: `com.sentinel.WidgetResizeSpike`, `XDG_STATE_HOME=/tmp/spike-state`,
`GDK_BACKEND=x11`. O widget instalado e o `widget.json` do dono não foram tocados; o diretório
de estado do spike ficou vazio.

## Resultado

**O `resizable` funciona; o arraste pela borda não foi provado, porque a entrada sintética não
inicia o redimensionamento no Mutter.** O pedido sai correto, e o que falta é um arraste com o
mouse de verdade.

## O que foi medido

### 1. `set_resizable` publica mínimo = máximo, e é isso que trava o WM

Com `decorated(false)` e a janela em 400 × 400:

```
resizable(true)   hints: program specified minimum size: 50 by 34
resizable(false)  hints (600 ms depois): minimum size: 400 by 400 | maximum size: 400 by 400
resizable(true)   hints (600 ms depois): minimum size: 50 by 34
```

Então o caminho de AJU-06 AC 2 e AC 3 funciona: com `resizable(false)` o gerenciador recebe
mínimo igual ao máximo e não tem como redimensionar, por borda ou por Alt+F8. Voltar para
`true` devolve a faixa. A mudança **não é imediata**: o GTK reescreve as hints por volta de
algumas centenas de ms depois, então nada deve depender de ler as hints no mesmo instante.

Consequência para T11/T12: `set_resizable` é o mecanismo certo, e o `resize` do `paint` não
pode religar `false` por timer (o `design.md` já aponta isso).

### 2. O Pin sobrevive ao redimensionar e ao alternar `resizable`

```
pin: add above -> rc=0
after resize: _NET_WM_STATE = _NET_WM_STATE_ABOVE, _NET_WM_STATE_FOCUSED
resizable(false): _NET_WM_STATE = _NET_WM_STATE_ABOVE, _NET_WM_STATE_FOCUSED
maximised: _NET_WM_STATE = MAXIMIZED_HORZ, MAXIMIZED_VERT, ABOVE
```

O `ABOVE` continua depois de redimensionar, de alternar `resizable` e de maximizar. O watch de
AD-037 reaplica quando o Mutter regrava, e o resultado confirma o desenho.

### 3. `notify::default-width/height` avisa o tamanho novo

```
notify::default-width=480
notify::default-height=700
```

Dispara em `set_default_size`. É o gatilho que a T13 vai usar para gravar com espera de 500 ms.
Atenção: ele também dispara durante a aplicação do tamanho salvo na abertura, então a gravação
precisa ignorar o primeiro, ou comparar com o valor já gravado.

### 4. O arraste pela borda: pedido correto, arraste não iniciado

O gesto na margem de 8 px reconhece o canto certo e chama `begin_resize`:

```
gesture: press at (397,397) in 400x400 -> SouthEast
begin_resize button=1 time=7077283 device=true
```

Um observador de `ClientMessage` na raiz viu o pedido chegar ao gerenciador:

```
msg=_NET_WM_MOVERESIZE win=0x1800004 data=[2843 753 4 1 1]
```

`4` na terceira posição é a direção que o GDK manda para "canto sudeste" (não confirmei o
valor na fonte do GTK, mas o x/y do ponteiro e o resto do payload batem, e foi o canto que o
gesto reconheceu). Ou seja: **a mensagem está certa pelo que dá para verificar aqui**.

Mas a janela não muda de tamanho, nem durante o arraste:

```
mid-drag 10/30 size=['400', '400']
mid-drag 20/30 size=['400', '400']
mid-drag 30/30 size=['400', '400']
```

O que foi tentado, sem sucesso: botão 1 e botão 0 no `begin_resize`; arraste em 30 passos
lentos; janela `decorated(true)` (o mesmo teste não inicia o arraste); espera de 0,8 s entre o
press e o primeiro movimento. O journal do `gnome-shell` não registra nada sobre o pedido.

O que **funciona** é o WM redimensionar por programa: `wmctrl -i -r <janela> -e 0,x,y,500,520`
muda a janela para 500 × 520. Então a janela é redimensionável de fato; o que não acontece é o
arraste iniciado por entrada sintética (XTEST).

**Leitura:** o Mutter provavelmente exige um ponteiro físico para começar o arraste
interativo, e XTEST não conta. Isso é limitação do teste automatizado, não do desenho.

## O que precisa do dono

Um arraste com o mouse dele, na janela do spike, para responder a pergunta central da T8: com
`decorated(false)` e `resizable(true)`, arrastar o canto muda o tamanho?

Se mudar, a fase 4 segue como está no `design.md` (gesto na margem de 8 px + `begin_resize`).
Se não mudar, o desenho precisa de outra saída (por exemplo, desenhar um `GtkWindowHandle` ou
uma borda própria que redimensione por `set_default_size`), e isso volta para o Tech Lead e o
dono antes da fase 4.

## Memória com a janela maximizada (AD-044)

Janela maximizada em 2560 × 1048, medida com `smaps_rollup`:

| Renderer | Anônima | RSS | PSS |
| -------- | ------- | --- | --- |
| cairo (modo leve) | 12,1 MB | 51,3 MB | 18,8 MB |
| GL do sistema | 31,0 MB | 151,2 MB | 68,9 MB |

No modo leve, a janela maximizada fica **abaixo** da meta de AD-032 (25 MB anônima, 80 MB RSS),
mesmo no tamanho máximo da tela. No GL ela passa a meta, o que era esperado: a meta vale no
tamanho inicial e no modo leve (AD-044), e o GL não é o modo padrão.

O número é do protótipo (uma janela com um rótulo), não do widget com três sessões: é um piso,
não a medida da T14. Serve para responder à pergunta da T8, que era se a janela maximizada
estoura a meta; no modo leve, não.

## Conclusão

- `set_resizable` e o Pin: aprovados, com a ressalva de a hint levar algumas centenas de ms.
- `notify::default-width/height`: serve, com cuidado no primeiro disparo.
- Memória maximizada no modo leve: dentro da meta.
- **Arraste pela borda: aprovado pelo dono.** Ele testou em 2026-12-13 13:39 e redimensionou
  **as duas** janelas do protótipo, a com decoração e a sem. Então `decorated(false)` não
  impede o `begin_resize`, e a fase 4 segue como está no `design.md`.
- O arraste que a entrada sintética não iniciava era limitação do teste automatizado, como
  suspeitado. Nada no produto depende disso.

### Resposta do dono (2026-12-13, 13:39)

> As duas funcionaram, consigo redimensionar. Só não consigo movê-las arrastando o mouse, não
> sei se era a intenção. Mas sim, consigo redimensionar as spikes de teste

Não mover arrastando era esperado: o protótipo não tem `GtkWindowHandle`, que é o que o widget
real usa para arrastar o cabeçalho e a pílula (`view::drag_area` em `widget/src/view.rs`,
`model::draggable`). O protótipo media só o redimensionamento.

**Com isso a T8 está fechada e a fase 4 liberada.**
