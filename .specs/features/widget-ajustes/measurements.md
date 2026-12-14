# Medições — ajustes de uso do widget

## T14: memória com saídas longas (AJU-09, AC 12)

Medido em 2026-12-13, num X privado (`Xephyr`, escala 1.0), modo leve
(`GSK_RENDERER=cairo`), janela em 340 × 620, com **3 sessões em `Terminou` e
saída de várias linhas** — o caso que o cartão novo desenha em duas linhas.

Comando:

```
dev/perf/measure.sh target/release/sentinel-widget --runs 3 --settle 20 \
  --finished 3 --sentinel target/release/sentinel
```

O `--finished 3` é novo nesta task: o `--sessions` só abre pedido, esperando e
rodando, então o trecho do cartão nunca era medido com texto longo.

### Resultado

| Rss | Pss | Private | Shared | Anonymous | renderer | janela |
| --- | --- | --- | --- | --- | --- | --- |
| 58688 (58420–58712) | 33695 (33690–33726) | 25328 (25300–25432) | 33384 (32988–33388) | 12196 (12160–12540) | GskCairoRenderer, modo leve | 340 × 620 |

O daemon do sandbox confirmou 3 sessões na leitura, nenhum pedido pendente.

### Contra a meta (AD-032, refinada pelo AD-044)

| Medida | Meta | Medido | |
| --- | --- | --- | --- |
| Anônima | ≤ 25 MB (25600 KiB) | 12196 KiB = **11,9 MB** | passa |
| RSS | ≤ 80 MB (81920 KiB) | 58688 KiB = **57,3 MB** | passa |

Valores em KiB, mediana de 3 execuções; os intervalos são mínimo–máximo.

### O que esta medição não cobre

- É a janela no tamanho inicial, 340 × 620, como o AD-044 manda. A janela
  maximizada foi medida na T8, mas **num protótipo de uma janela com um rótulo**:
  12,1 MB anônima e 51,3 MB RSS no modo leve (`spike.md`). É um piso, não a
  medição do widget com três sessões; o widget maximizado não foi medido.
- Não é uma corrida de horas: o LEVE-12 já cobre o crescimento em uso real, e
  aqui o que se mede é o custo de desenhar três trechos de duas linhas.
- Uma máquina, uma sessão de desktop, sem compositor no display de teste.
