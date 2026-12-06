# Performance do widget (spike): medidas

Registro das medidas do spike. Valores em KiB, mediana (mín–máx) de 5 execuções, 30 s de espera depois da janela mapear. Todos os binários são de release com o perfil original (sem `strip`, `lto` ou `panic`).

## T6: Tabela do container (sem GPU)

**Ressalva.** Esta tabela mede o caminho sem GPU: Xvfb e o renderer GL em software (llvmpipe), que carrega a libLLVM. Esse caminho GL por llvmpipe é à parte e não representa um desktop nem um notebook com GPU integrada. As medidas do desktop (T5) são as que valem para o dono. Nenhum binário abriu janela na tela do dono.

**Ambiente.** Imagem `sentinel-perf:1.95-gtk` (`dev/perf/Dockerfile`, base `rust:1.95-bookworm`, GTK 4.8.3, libadwaita 1.2), `docker run --cpus 2 --memory 4g`, Xvfb 1280x800x24, barramento D-Bus privado, `dev/perf/container.sh <binário> --runs 5`. Escala 1 (a do minimal, que a imprime; o widget não a imprime, o Xvfb é o mesmo). O renderer do widget é inferido pelos mapeamentos; o do minimal é o relatado pelo próprio binário.

| Binário | SHA do código | Janela | Renderer | Rss | Pss | Private | Shared | Anonymous |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| minimal | `5d81085` (branch `feat/widget-performance-fase-2a`) | 310x420 | GskGLRenderer (padrão, llvmpipe) | 182224 (181856–182440) | 159610 (159246–159772) | 138180 (137808–138256) | 44132 (43964–44184) | 102236 (102092–102408) |
| minimal | idem | 310x420 | GskCairoRenderer (`GSK_RENDERER=cairo`) | 83372 (82920–83768) | 61881 (61209–62326) | 41460 (40656–42040) | 41948 (41728–42264) | 20312 (20092–20360) |
| main | `910e8d8` (`origin/main`, worktree `../perf-main`) | 310x420 | gl, inferido (padrão, llvmpipe) | 184804 (184592–185124) | 161812 (161722–162276) | 140052 (139968–140592) | 44620 (44532–44864) | 103964 (103560–104000) |
| main | idem | 310x420 | cairo (`GSK_RENDERER=cairo` forçado) | 84932 (84768–85352) | 63567 (63404–63920) | 43372 (43228–43680) | 41560 (41492–41672) | 20456 (20448–20468) |

Binários: `minimal` e `sentinel-widget` de release, compilados no container de desenvolvimento (`dev/cargo build --release`); sha256 do `sentinel-widget` da main: `767a6b90c822…`, do `minimal`: `f4ebee0fdcce…`.

**Leitura.**

- A main custa **+2,6 MB** de RSS sobre o mínimo no renderer padrão (184804 contra 182224, 1,4%) e **+1,6 MB** no cairo (84932 contra 83372, 1,9%). Neste caminho, quase tudo é o framework e o renderer, não o código do widget.
- O renderer pesa mais que o widget: do padrão (GL/llvmpipe) para o cairo o RSS cai de 182 MB para 83 MB no mínimo e de 185 MB para 85 MB na main. A diferença é o heap (85 MB contra 6 MB) e a libLLVM (53 MB contra 41 MB).
- Com `GSK_RENDERER=cairo` a libLLVM e o swrast ainda aparecem mapeados (41 MB de RSS): o mais provável é que o GDK abra um contexto GL no display X mesmo quando o GSK renderiza em cairo (hipótese, não verificada). Em desktop com GPU esse peso não existe da mesma forma, por isso a T5 decide.
- A inferência de renderer pelos mapeamentos não distingue `cairo` forçado de GL: o widget com `GSK_RENDERER=cairo` ainda sai como `gl (inferido)`, porque a Mesa está mapeada nos dois. Onde o renderer foi forçado, o forçado é o válido. A T5 confere a inferência no desktop.
- Nenhum binário foi morto pelo limite de 4 GB; todos abriram a janela no Xvfb (WPF-20, WPF-21).

### Saída completa do measure.sh: minimal

#### Contêiner sem GPU: renderer padrão

##### minimal (310x420)

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 182224 (181856–182440) | 159610 (159246–159772) | 138180 (137808–138256) | 44132 (43964–44184) | 102236 (102092–102408) | GskGLRenderer | 1 | 310x420 |

Decomposição da execução 3 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| heap | 85440 |
| Mesa/driver | 65268 |
| GTK | 19904 |
| outro | 5896 |
| anonimo | 5380 |
| binario | 336 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| heap | [heap] | 85440 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 53392 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 9300 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5456 | 5 |
| anonimo | [anon] | 5380 | 178 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1652 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1576 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1340 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1064 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 972 | 5 |

#### Contêiner sem GPU: GSK_RENDERER=cairo

##### minimal (310x420)

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 83372 (82920–83768) | 61881 (61209–62326) | 41460 (40656–42040) | 41948 (41728–42264) | 20312 (20092–20360) | GskCairoRenderer [forçado: GSK_RENDERER=cairo] | 1 | 310x420 |

Decomposição da execução 1 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 49552 |
| GTK | 19356 |
| heap | 5680 |
| outro | 5172 |
| anonimo | 3204 |
| binario | 408 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 41360 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 5732 | 5 |
| heap | [heap] | 5680 | 1 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5280 | 5 |
| anonimo | [anon] | 3204 | 154 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1576 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1556 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1340 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1016 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 924 | 5 |

Ressalva: medido em contêiner sem GPU. O caminho GL por llvmpipe (libLLVM) é à parte e
não representa desktop nem notebook com GPU integrada.

### Saída completa do measure.sh: main

#### Contêiner sem GPU: renderer padrão

##### main 910e8d8

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 184804 (184592–185124) | 161812 (161722–162276) | 140052 (139968–140592) | 44620 (44532–44864) | 103964 (103560–104000) | gl (inferido) | n/d | 310x420 |

Decomposição da execução 3 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| heap | 87028 |
| Mesa/driver | 64924 |
| GTK | 19848 |
| outro | 6336 |
| anonimo | 5444 |
| binario | 1224 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| heap | [heap] | 87028 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 53228 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 9136 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5540 | 5 |
| anonimo | [anon] | 5444 | 191 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1576 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1556 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1340 | 5 |
| binario | /perf-bin/sentinel-widget | 1224 | 4 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1016 | 5 |

#### Contêiner sem GPU: GSK_RENDERER=cairo

##### main 910e8d8

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 84932 (84768–85352) | 63567 (63404–63920) | 43372 (43228–43680) | 41560 (41492–41672) | 20456 (20448–20468) | gl (inferido) [forçado: GSK_RENDERER=cairo] | n/d | 310x420 |

Decomposição da execução 5 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 49332 |
| GTK | 19508 |
| outro | 5952 |
| heap | 5740 |
| anonimo | 3232 |
| binario | 1168 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 41356 | 4 |
| heap | [heap] | 5740 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 5524 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5436 | 5 |
| anonimo | [anon] | 3232 | 160 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1616 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1576 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1340 | 5 |
| binario | /perf-bin/sentinel-widget | 1168 | 4 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1000 | 5 |

Ressalva: medido em contêiner sem GPU. O caminho GL por llvmpipe (libLLVM) é à parte e
não representa desktop nem notebook com GPU integrada.
