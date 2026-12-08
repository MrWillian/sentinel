# Performance do widget (spike): medidas

Registro das medidas do spike. Valores em KiB, mediana (mín–máx) de 5 execuções, 30 s de espera depois da janela mapear. Todos os binários são de release com o perfil original (sem `strip`, `lto` ou `panic`).

## T5: Tabela do desktop

**Ambiente.** Desktop do dono: Ubuntu 24.04, sessão GNOME/Wayland com `GDK_BACKEND=x11` (XWayland), GTK 4.14.5, libadwaita 1.5.0, GPU NVIDIA discreta (driver proprietário 595.99.02), Mesa 25.2.8 presente. Monitores: DP-1 1366x768 em 0,0 com escala 1.0 (onde a janela abre) e HDMI-1 2560x1080 com escala 1.0; `Xft.dpi=96`. O renderer padrão desta versão do GTK é `ngl` (o minimal relata `GskNglRenderer`). `dev/perf/measure.sh <binário> --runs 5` no host, sandbox de XDG e barramento D-Bus privado, sem daemon (widget parado em "sem conexão"), 30 s de espera depois da janela mapear. Binários de release, perfil original, compilados no container de desenvolvimento (bookworm) e ligados às bibliotecas do host.

**Renderer.** A inferência pelos mapeamentos não serve: ela diz `vulkan` para a main (a pilha NVIDIA mapeia a libvulkan), mas o mesmo GTK relata `GskNglRenderer` no minimal. O renderer válido é o forçado (`GSK_RENDERER=ngl`, `GSK_RENDERER=cairo`) ou o relatado pelo próprio binário. Forçar `ngl` na main deu a mediana de 160812 KiB contra 164956 do padrão, e a faixa do padrão (160768–165716) a contém: as execuções 4 e 5 do padrão (160768 e 160968) são iguais às forçadas, então o padrão da main é `ngl`. A inferência fica descartada.

| Binário | SHA do código | Janela | Escala (monitor) | Renderer | Rss | Pss | Private | Shared | Anonymous |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| minimal | `5d81085` | 310x420 | 1.0 | GskNglRenderer (padrão, relatado) | 162216 (162080–162336) | 66132 (66099–66208) | 46640 (46608–46720) | 104544 (104428–104616) | 30912 (30908–30980) |
| minimal | idem | 310x420 | 1.0 | GskCairoRenderer (`GSK_RENDERER=cairo`) | 135556 (134860–135580) | 52374 (51812–52485) | 33460 (32884–33520) | 102080 (101924–102108) | 29468 (28924–29480) |
| main | `910e8d8` | 310x420 | 1.0 | padrão (= ngl) | 164956 (160768–165716) | 67812 (65888–68565) | 48052 (46056–48688) | 105828 (105716–105984) | 31868 (31780–32456) |
| main | idem | 310x420 | 1.0 | ngl (`GSK_RENDERER=ngl`) | 160812 (160684–161048) | 65954 (65908–66076) | 46120 (46076–46236) | 105668 (105568–105876) | 31840 (31812–31868) |
| main | idem | 310x420 | 1.0 | cairo (`GSK_RENDERER=cairo`) | 137152 (136948–137284) | 52993 (52924–53278) | 33724 (33624–33988) | 103448 (103216–103452) | 29196 (29092–29388) |

sha256 dos binários: `sentinel-widget` da main `767a6b90c822…`, `minimal` `f4ebee0fdcce…`.

**Leitura.**

- **Métrica: Anonymous**, a memória que o processo aloca (heap e mapeamentos anônimos): não depende de quem mais está aberto na máquina. O **Rss** é o contexto (é o que o dono vê); Pss e Private ficam como dado bruto, porque se deslocam entre blocos de medida (ver a T7).
- **A main não custa mais que o mínimo.** Anonymous da main contra a do mínimo: ngl 31840 contra 30912 KiB (+0,9 MB), padrão 31868 (+1,0 MB), cairo 29196 contra 29468 (−0,3 MB). O código do widget aparece em cerca de 1 MB; o que se mede é GTK, libadwaita e o renderer. Em Rss o quadro é o mesmo (ngl 160812 contra 162216).
- **O renderer pesa pouco em Anonymous e muito em Rss.** De ngl para cairo a Anonymous cai 1,4 MB (30,9 para 29,5 MB no mínimo), enquanto o Rss cai 27 MB (162 para 136 MB): a diferença do Rss é código e dados de arquivo das bibliotecas do GL e do driver (libLLVM, libnvidia-*), que contam no Rss e não são memória que o widget aloca.
- **Quanto do Rss é biblioteca compartilhada.** Na main com ngl, Rss 160812 KiB e Anonymous 31840 KiB: **129 MB (80%) do Rss são páginas de arquivo** (bibliotecas e driver mapeados), contra 32 MB (20%) de memória anônima. No cairo: 137 MB de Rss, 29 MB de Anonymous, 108 MB (79%) de arquivo.
- **Decomposição (execução de RSS mediano, abaixo).** Na main com ngl: libLLVM 41 MB, pilha NVIDIA (libnvidia-gpucomp 22 MB, /dev/nvidiactl 11 MB, libnvidia-eglcore 11 MB), libgtk 8 MB. O classificador desta tabela contou `libnvidia-*` e `/dev/nvidia*` como `outro`; foi corrigido em seguida (`fix(perf): classify nvidia driver mappings as driver`) e vale para as tabelas seguintes. Somando-os à classe Mesa/driver, o driver gráfico é a maior parte do RSS.
- Escala e monitor não mudaram durante as medidas (a escala é lida no início de cada um dos cinco blocos de medida, e os cinco leram o mesmo valor). Nenhuma janela foi fechada.

### Saída completa do measure.sh no desktop

#### minimal, renderer padrão

##### minimal 310x420, renderer padrão

Monitores (escala por monitor; a janela abre em 0,0): DP-1@0,0=1.0 HDMI-1@1366,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 162216 (162080–162336) | 66132 (66099–66208) | 46640 (46608–46720) | 104544 (104428–104616) | 30912 (30908–30980) | GskNglRenderer | 1 | 310x420 |

Decomposição da execução 2 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| outro | 64416 |
| Mesa/driver | 47648 |
| GTK | 23452 |
| anonimo | 8620 |
| heap | 6616 |
| binario | 420 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22188 | 6 |
| outro | /dev/nvidiactl | 10908 | 21 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10840 | 5 |
| anonimo | [anon] | 8620 | 84 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7832 | 5 |
| heap | [heap] | 6616 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1756 | 5 |

#### minimal, cairo

##### minimal 310x420, cairo

Monitores (escala por monitor; a janela abre em 0,0): DP-1@0,0=1.0 HDMI-1@1366,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 135556 (134860–135580) | 52374 (51812–52485) | 33460 (32884–33520) | 102080 (101924–102108) | 29468 (28924–29480) | GskCairoRenderer [forçado: GSK_RENDERER=cairo] | 1 | 310x420 |

Decomposição da execução 2 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| outro | 51516 |
| Mesa/driver | 47552 |
| GTK | 22296 |
| anonimo | 7384 |
| heap | 6388 |
| binario | 412 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22188 | 6 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 8728 | 5 |
| anonimo | [anon] | 7384 | 80 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 6848 | 5 |
| heap | [heap] | 6388 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1756 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.8000.0 | 1628 | 5 |

#### main, renderer padrão

##### main 910e8d8, renderer padrão

Monitores (escala por monitor; a janela abre em 0,0): DP-1@0,0=1.0 HDMI-1@1366,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 164956 (160768–165716) | 67812 (65888–68565) | 48052 (46056–48688) | 105828 (105716–105984) | 31868 (31780–32456) | vulkan (inferido) | 1.0 (GNOME, monitor em 0,0) | 310x420 |

Decomposição da execução 1 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| outro | 65656 |
| Mesa/driver | 47612 |
| GTK | 23448 |
| anonimo | 9160 |
| heap | 6844 |
| binario | 1192 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22188 | 6 |
| outro | /dev/nvidiactl | 10908 | 21 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10840 | 5 |
| anonimo | [anon] | 9160 | 85 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7848 | 5 |
| heap | [heap] | 6844 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf | 2028 | 4 |

#### main, ngl forçado

##### main 910e8d8, ngl forçado

Monitores (escala por monitor; a janela abre em 0,0): DP-1@0,0=1.0 HDMI-1@1366,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 160812 (160684–161048) | 65954 (65908–66076) | 46120 (46076–46236) | 105668 (105568–105876) | 31840 (31812–31868) | vulkan (inferido) [forçado: GSK_RENDERER=ngl] | 1.0 (GNOME, monitor em 0,0) | 310x420 |

Decomposição da execução 2 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| outro | 63544 |
| Mesa/driver | 47628 |
| GTK | 23428 |
| anonimo | 9200 |
| heap | 6832 |
| binario | 1184 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22188 | 6 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10840 | 5 |
| anonimo | [anon] | 9200 | 86 |
| outro | /dev/nvidiactl | 8860 | 20 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7848 | 5 |
| heap | [heap] | 6832 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf | 2020 | 4 |

#### main, cairo

##### main 910e8d8, cairo

Monitores (escala por monitor; a janela abre em 0,0): DP-1@0,0=1.0 HDMI-1@1366,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 137152 (136948–137284) | 52993 (52924–53278) | 33724 (33624–33988) | 103448 (103216–103452) | 29196 (29092–29388) | vulkan (inferido) [forçado: GSK_RENDERER=cairo] | 1.0 (GNOME, monitor em 0,0) | 310x420 |

Decomposição da execução 3 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| outro | 52720 |
| Mesa/driver | 47532 |
| GTK | 22304 |
| anonimo | 7956 |
| heap | 5408 |
| binario | 1224 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22188 | 6 |
| outro | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 8728 | 5 |
| anonimo | [anon] | 7956 | 86 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 6848 | 5 |
| heap | [heap] | 5408 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf | 2080 | 4 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1756 | 5 |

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

- **Métrica: Anonymous**; Rss é o contexto, Private e Pss dado bruto. A main custa **+1,7 MB** de Anonymous sobre o mínimo no renderer padrão (103964 contra 102236 KiB, 1,7%) e **+0,1 MB** no cairo (20456 contra 20312); em Rss, +2,6 MB e +1,6 MB. Neste caminho, quase tudo é o framework e o renderer, não o código do widget.
- O renderer pesa mais que o widget: do padrão (GL/llvmpipe) para o cairo a Anonymous cai de 102 MB para 20 MB no mínimo e de 104 MB para 20 MB na main (Rss: de 182 MB para 83 MB e de 185 MB para 85 MB). A diferença é o heap (85 MB contra 6 MB) e a libLLVM (53 MB contra 41 MB).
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

## T7: Binário de release e variantes

**Como.** Variantes do `sentinel-widget` da main (`910e8d8`) compiladas no container com o perfil por variável de ambiente (`CARGO_PROFILE_RELEASE_STRIP`, `_LTO`, `_PANIC`) e diretório de destino próprio, sem editar nenhum `Cargo.toml`; `git diff` do `Cargo.toml` do workspace e do `widget/Cargo.toml` ficou vazio. Cada variante foi medida no desktop (GTK 4.14.5, GPU NVIDIA, escala 1.0), 5 execuções com `dev/perf/measure.sh --renderer ngl`, na mesma sessão que a linha "original", que é o binário da T5 (`767a6b90c822`) medido de novo para a comparação. A regra de aplicação (WPF-05): a mediana da Anonymous cai ≥ 5% e a variação mín–máx das 5 execuções é ≤ 5%.

**Binário original.** `4701168` bytes (4.5 MiB), ELF 64-bit PIE x86-64, dinamicamente ligado, `not stripped`. Seções `.debug_*`: **0** (o perfil de release padrão não gera informação de depuração); a `.symtab` está presente (a tabela de símbolos é o que o `strip` remove).

| Variante | Tamanho | Símbolos | Seções `.debug_*` | `.symtab` | **Anonymous** mediana (mín–máx) KiB | Variação mín–máx | Anonymous contra o original | Rss (contexto) | Pss (bruto) | Private (bruto) | Passa na regra |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| original (sem variante) | 4591 KiB (4701168) | not stripped | 0 | 1 | **31820** (31760–31876) | 0.4% | +0.00% | 159416 (158548–159800) | 73907 | 56536 (55720–56880) | não |
| strip = true | 3470 KiB (3553048) | stripped | 0 | 0 | **31836** (31816–31884) | 0.2% | +0.05% | 159828 (159808–159984) | 74485 | 57164 (57032–57248) | não |
| lto = true | 2989 KiB (3060560) | not stripped | 0 | 1 | **31820** (31792–31844) | 0.2% | +0.00% | 159964 (159848–160000) | 74419 | 57064 (57048–57168) | não |
| panic = "abort" | 3330 KiB (3410136) | not stripped | 0 | 1 | **31836** (31768–31860) | 0.3% | +0.05% | 159548 (159448–159660) | 74193 | 56856 (55492–69156) | não |
| strip + lto | 2631 KiB (2694560) | stripped | 0 | 0 | **31820** (31744–31848) | 0.3% | +0.00% | 160112 (159892–160272) | 81692 | 69748 (69660–69908) | não |
| strip + lto + panic = "abort" | 2451 KiB (2509728) | stripped | 0 | 0 | **31816** (31748–31860) | 0.4% | -0.01% | 159648 (159428–159960) | 81915 | 70552 (69016–70660) | não |

**Leitura.**

- **Métrica: Anonymous.** A regra de aplicação (WPF-05) usa a Anonymous; Rss é contexto, Private e Pss dado bruto. A Anonymous é **31,8 MB nas seis variantes** (31816 a 31836 KiB, ±0,1%): nenhuma variante a reduz. O ganho das variantes é de **tamanho em disco** (`strip` −24%, `lto` −35%, `strip + lto` −43%, as três juntas −47%), não de memória: o que o processo mantém é o GTK, o libadwaita e o driver, não o binário do widget (cerca de 1,2 MB de RSS na classe "binário"). O Rss também fica em 159 a 160 MB nas seis.
- **Por que a Private e a Pss saíram das comparações.** A Private foi de 56,5 MB no original e 57 MB em `strip`, `lto` e `panic`, e passou a 69,7 MB em `strip + lto` e 70,6 MB nas três juntas (+23% e +25%), embora esses binários sejam os menores; `panic = "abort"` teve uma execução alta (variação de 24%). A Pss foi de 74 a 82 MB. Dentro de cada bloco de 5 execuções a variação é pequena, então a mudança é entre blocos, no tempo: páginas de arquivo (libLLVM, libgallium, libnvidia-*) contam como Private quando nenhum outro processo as mantém mapeadas e como Shared quando outro processo as mantém, e o conjunto de processos da máquina mudou durante a sessão (hipótese, não verificada). O mesmo explica a Private de 46,1 MB da T5, medida antes, para o mesmo binário. A Anonymous não muda: é memória do processo.
- **Veredito para a T8**: nenhuma variante passa na regra (a Anonymous não cai ≥ 5% em nenhuma); `panic = "abort"` nunca é aplicado (WPF-06).
- Nada ficou aplicado: o `Cargo.toml` está igual ao de antes.

## T9: Soak de 2 h da main

**Como.** `dev/perf/soak.sh ../perf-main/target/release/sentinel-widget --sentinel target/release/sentinel --minutes 120 --interval 5` no desktop do dono (início 14:08, fim 16:10, GTK 4.14.5, renderer padrão = ngl, GPU NVIDIA). Widget: `sentinel-widget` da main, SHA do código `910e8d8` (sha256 `767a6b90c822…`, perfil de release original). Daemon: `sentinel` compilado da branch `feat/widget-performance-fase-2a`, cujo `src/` é idêntico ao da main `910e8d8` (`git diff 910e8d8 -- src widget/src` vazio), sha256 `6fc149276883…`. Daemon e widget do sandbox do script (XDG temporários, porta livre, barramento D-Bus privado), nunca os de debug do Dev II. Três sessões vivas, uma trocada por id novo a cada 5 ciclos (20 s por ciclo de 4 ticks), `session_ttl_mins = 5`, timeout de pedido 15 s. Os pedidos terminam em `deny` (POST `/decision`) ou timeout; nenhum foi aprovado.

**Veredito: `estável`**, pela regra de 5% sobre o **RSS**: o veredito foi calculado em Rss porque o CSV desta corrida não tinha a Anonymous (nem a Private); as corridas da fase 2b decidem pela Anonymous, com o Rss ao lado. Média das 3 últimas amostras 165604 KiB contra 160564 das 3 primeiras, +3,1%). Pico 165844 KiB de RSS (minuto 35). Inclinação +2900 KiB/h de RSS e +2323 KiB/h de Pss, **causada por um degrau único de +5,2 MB entre os minutos 30 e 35, sem causa identificada, e não por crescimento contínuo** (ver a janela e o monitor, abaixo).

```
monitores: DP-1@0,0=1.0 HDMI-1@1366,0=1.0 Xft.dpi=96
janela fechada durante a corrida: não; escala/monitor mudou: minuto 40.0
widget: ../perf-main/target/release/sentinel-widget
arena: padrão
sessões criadas no total: 92 (3 vivas por vez, uma trocada a cada 5 ciclos)
sessões no daemon (início/meio/fim): 3/6/6 (TTL de 5 min; sem poda o fim seria 92)
ticks: 1795 (3 sessões cada); pedidos: 898 negados, 448 deixados ao timeout; aprovados: 0
csv: /home/will-cavern/orca/workspaces/sentinel/widget-performance/target/perf/soak-main-910e8d8.csv
log do daemon (decisão/origem): {'deny/widget': 898, 'None/timeout': 448}
amostras: 25
pico: 165844 KiB RSS (minuto 35.0)
média das 3 primeiras: 160564 KiB; das 3 últimas: 165604 KiB; diferença +3.1%
inclinação: +2900 KiB/h (RSS), +2323 KiB/h (PSS)
veredito: estável
```

**Eventos da corrida, em ordem.** (1) Entre os minutos 30 e 35: degrau de +5,2 MB de RSS (160612 → 165844 KiB), **causa não identificada**. (2) Entre os minutos 35 e 40: o monitor DP-1 saiu da lista do GNOME (detectado na amostra do minuto 40). O degrau é anterior à saída do monitor, então não é atribuível a ela. O veredito `estável` continua, com esta anotação.

**Janela e monitor.**

- **A janela não foi fechada** durante a corrida (verificada em cada amostra; o processo e a janela estavam vivos nas 25 amostras).
- **O monitor mudou no minuto 40** (a leitura de cada amostra detectou a mudança entre os minutos 35 e 40): o monitor DP-1 (1366x768, em 0,0) deixou de estar na lista do GNOME e o HDMI-1 passou a ocupar 0,0. A escala continuou 1.0 e o `Xft.dpi` 96; o que mudou foi a lista de monitores (antes `DP-1@0,0=1.0 HDMI-1@1366,0=1.0`, depois `HDMI-1@0,0=1.0`). O widget (janela em 0,0) passou do monitor menor para o HDMI-1.
- **O RSS teve um degrau de +5,2 MB (160612 → 165844 KiB) entre os minutos 30 e 35 e ficou plano depois.** A mudança de monitor só aparece na amostra do minuto 40 (a do minuto 35 ainda lia a lista original), então o degrau veio **antes** da mudança detectada e não pode ser atribuído a ela; a causa é desconhecida (o desktop estava em uso pelo dono, e a máquina pode ter mudado de monitor, de tema ou de configuração gráfica entre as amostras). Fora do degrau o RSS é plano: inclinação do RSS de **+168 KiB/h** antes dele (minutos 0 a 30) e de **−54 KiB/h** depois (minutos 40 a 120). Por isso a inclinação de +2900 KiB/h do resumo é o degrau, não um crescimento contínuo; o veredito `estável` vale (+3,1% contra o limite de 5%), mas o degrau fica registrado como não explicado.
- A Pss tem dois degraus (82,7 → 78,0 → 85,3 MB, minutos 35 e 50) que seguem o mesmo padrão de ruído da T7: a Pss (e a Private, como a T7 mostrou) depende do que outros processos mantêm das mesmas páginas compartilhadas; nesta corrida só o Rss e a Pss foram gravados, e o Rss foi o usado por ser o estável entre amostras.

**Sessões e poda.** O "3" do resumo é a contagem lida depois do primeiro ciclo de hooks; a primeira linha do CSV (minuto 0, 0 sessões) foi amostrada antes do primeiro hook, e o `soak.sh` agora espera o primeiro ciclo (`78b8189`). O daemon criou **92 sessões** ao todo e tinha **3 / 6 / 6** no início, meio e fim (o início conta só as três vivas; no meio e no fim, as três vivas mais as já trocadas que o TTL de 5 min ainda não podou). Ao longo de toda a corrida a contagem ficou entre 6 e 7 (coluna `sessoes` do CSV), contra 92 sem poda: a poda pelo TTL aconteceu continuamente, e o RSS do widget não acompanhou o número de sessões criadas.

**Pedidos.** 898 negados pelo widget (`deny/widget`) e 448 deixados ao timeout (`None/timeout`) no log do daemon, **0 aprovados**.

**MALLOC_ARENA_MAX=2.** Não houve veredito `cresce`, então a segunda corrida não foi necessária (WPF-11): nenhum achado P0 de crescimento.

**Amostras (CSV completo, `target/perf/soak-main-910e8d8.csv`).**

```
minuto,rss_kib,pss_kib,sessoes
0.00,160492,82662,0
5.02,160596,82754,6
10.03,160604,82765,7
15.05,160604,82762,7
20.00,160604,82762,6
25.02,160612,82771,6
30.02,160612,82771,7
35.03,165844,78219,7
40.05,165844,78017,6
45.00,165600,77772,7
50.02,165600,85340,7
55.03,165600,85340,7
60.03,165600,85340,6
65.05,165604,85344,7
70.00,165604,85344,7
75.02,165604,85344,7
80.03,165604,85344,6
85.05,165604,85344,7
90.00,165604,85346,7
95.00,165604,85346,7
100.02,165604,85346,6
105.03,165604,85346,7
110.05,165604,85347,7
115.00,165604,85347,6
120.02,165604,85347,6
```

## T14: Redesenho no desktop

**Como.** Mesmo desktop da T5 (GTK 4.14.5, libadwaita 1.5.0, GPU NVIDIA 595.99.02, GNOME/Wayland com `GDK_BACKEND=x11`), `dev/perf/measure.sh --runs 5` num bloco só (19:14 às 19:41), renderer forçado, classificador corrigido (`libnvidia*` e `/dev/nvidia*` na classe Mesa/driver). Redesenho: `sentinel-widget` de um worktree próprio em `28077a3` (SHA congelado pelo Tech Lead; `src/`, `widget/src/`, assets e `Cargo.toml` idênticos aos da main atual), perfil de release original, sha256 `eed80bb44b2d…`; mede-se sem daemon, como na T5. Main: o binário da T5 (`910e8d8`, `767a6b90c822…`). Minimal: o mesmo binário da T5 (`f4ebee0fdcce…`; as features de `gtk4`/`libadwaita` não mudaram no redesenho). **O redesenho mapeia em 340x620**, como esperado.

**Eventos do bloco.** Um único monitor, HDMI-1 em 0,0 com escala 1.0 e `Xft.dpi=96`, nos oito blocos (o DP-1 que existia na T5 não está mais ligado). Nenhuma janela fechada.

| Configuração | SHA do código | Janela | Renderer | **Anonymous** KiB, mediana (mín–máx) | Rss (contexto) | Private (bruto) | Pss (bruto) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| minimal 310x420 | `5d81085` | 310x420 | ngl | **30912 (30904–30960)** | 161216 (157096–161256) | 56652 (54672–56720) | 74187 (72177–74246) |
| minimal 340x620 | idem | 340x620 | ngl | **30928 (30904–30960)** | 157132 (157084–161172) | 54740 (54668–56756) | 72261 (72188–74267) |
| main (antes do redesenho) | `910e8d8` | 310x420 | ngl | **31812 (31776–31868)** | 159888 (159740–159988) | 56252 (55196–56372) | 73842 (73267–73999) |
| **redesenho** | `28077a3` | 340x620 | ngl | **35484 (35400–36168)** | 179184 (178764–179660) | 66820 (65984–80164) | 85476 (84656–93048) |
| minimal 310x420, EGL só NVIDIA | `5d81085` | 310x420 | ngl | **21736 (21724–21788)** | 110576 (110548–110644) | 56220 (56176–56248) | 62869 (62810–62888) |
| minimal 310x420, GL desligado | idem | 310x420 | cairo + `GDK_DEBUG=gl-disable` | **11108 (11100–11116)** | 49956 (49856–49980) | 18052 (18016–18072) | 22441 (22413–22454) |
| minimal 340x620, GL desligado | idem | 340x620 | cairo + `GDK_DEBUG=gl-disable` | **11372 (11112–11376)** | 50144 (49640–50216) | 18324 (18004–18376) | 22695 (22357–22716) |
| **redesenho**, GL desligado | `28077a3` | 340x620 | cairo + `GDK_DEBUG=gl-disable` | **14028 (13968–14820)** | 61836 (61540–62316) | 23828 (23692–24548) | 29304 (29193–30004) |

**Leitura (Anonymous, mesmo bloco).**

- **Framework, main e redesenho:** o mínimo (310x420 ou 340x620) tem 30,9 MB; a main antiga acrescenta **+0,9 MB** (31,8 MB); o redesenho acrescenta **+3,7 MB** sobre a main (35,5 MB), ou +4,6 MB sobre o mínimo no tamanho dele. O tamanho da janela não pesa na Anonymous (30,9 MB nos dois).
- **Quanto do Rss é biblioteca compartilhada:** no redesenho, Rss 179 MB contra Anonymous 35,5 MB: **144 MB (80%) são páginas de arquivo** (bibliotecas e driver).
- **A Mesa sai do mapa com o EGL só da NVIDIA** (`__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/10_nvidia.json`): em `/proc/<pid>/maps` não aparece nenhuma biblioteca da Mesa (`libEGL_mesa`, `libgallium`, `libLLVM`), que o mínimo padrão mapeia (a libLLVM sozinha com 41 MB de RSS). O mínimo cai de 30,9 para **21,7 MB de Anonymous (−9,2 MB)** e de 161 para **111 MB de Rss (−51 MB)**, com o mesmo renderer `GskNglRenderer`. Medido só no mínimo; o efeito no redesenho não foi medido.
- **Piso da stack com o GL desligado** (`GSK_RENDERER=cairo` + `GDK_DEBUG=gl-disable`; o GTK 4.14 aceita a variável): o mínimo fica em **11,1 MB de Anonymous e 50 MB de Rss**; o redesenho em **14,0 MB de Anonymous e 62 MB de Rss**. Contra o ngl, no redesenho: **−21,5 MB de Anonymous e −117 MB de Rss**, abaixo da meta original de 80 MB de RSS. Uma execução do redesenho nesta configuração deu 14,8 MB (faixa 13,97 a 14,82 MB, 6% de variação).

**O redesenho funciona com o GL desligado?** Widget do redesenho em sandbox (daemon do próprio worktree, 4 sessões falsas: pede permissão, esperando você, rodando e terminou), capturado com `import`/`xwd` no padrão e em cairo + `gl-disable`, expandido (340x620) e recolhido (pílula 117x34). Capturas: `evidence/t14-redesenho-padrao-vs-cairo-gl-disable.png` e `evidence/t14-cantos-padrao-vs-cairo-gl-disable.png` (fundo magenta mostra o que é transparente).

- **Transparência:** funciona igual. A janela é de 32 bits nos dois casos, com os cantos em alpha 23 a 33 de 255 (sombra sobre transparente) e o centro opaco, com os mesmos valores.
- **Cantos arredondados:** iguais, expandido e recolhido (ver o recorte ampliado).
- **Aparência:** indistinguível a olho; diferem 106 de 210800 pixels (0,05%) no expandido e 51 de 3978 (1,3%) na pílula, em mais de 8/255.
- **Animações:** não conferidas neste bloco (o widget não tem animação própria, sem `@keyframes`, `Revealer`, `Spinner` nem transição no código; as transições do tema Adwaita dependem de ponteiro). **Conferidas pelo dono na T10: funcionando normalmente.**
- **Não medido:** CPU e suavidade com o renderer de software.

### Saída completa do measure.sh no bloco da T14

#### minimal 310x420

##### min310-ngl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 161216 (157096–161256) | 74187 (72177–74246) | 56652 (54672–56720) | 93488 (93420–93560) | 30912 (30904–30960) | GskNglRenderer [forçado: GSK_RENDERER=ngl] | 1 | 310x420 |

Decomposição da execução 3 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 92016 |
| GTK | 23024 |
| outro | 19560 |
| anonimo | 8620 |
| heap | 6580 |
| binario | 372 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22152 | 6 |
| Mesa/driver | /dev/nvidiactl | 10908 | 21 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10316 | 5 |
| anonimo | [anon] | 8620 | 83 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7820 | 5 |
| heap | [heap] | 6580 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1756 | 5 |

#### minimal 340x620

##### min340-ngl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 157132 (157084–161172) | 72261 (72188–74267) | 54740 (54668–56756) | 93388 (93344–93456) | 30928 (30904–30960) | GskNglRenderer [forçado: GSK_RENDERER=ngl] | 1 | 340x620 |

Decomposição da execução 4 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 89952 |
| GTK | 23024 |
| outro | 19568 |
| anonimo | 8620 |
| heap | 6600 |
| binario | 372 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22152 | 6 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10316 | 5 |
| Mesa/driver | /dev/nvidiactl | 8860 | 20 |
| anonimo | [anon] | 8620 | 81 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7820 | 5 |
| heap | [heap] | 6600 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1756 | 5 |

#### main (antes do redesenho)

##### main-ngl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 159888 (159740–159988) | 73842 (73267–73999) | 56252 (55196–56372) | 94620 (94512–95712) | 31812 (31776–31868) | vulkan (inferido) [forçado: GSK_RENDERER=ngl] | 1.0 (GNOME, monitor em 0,0) | 310x420 |

Decomposição da execução 2 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 89912 |
| GTK | 23024 |
| outro | 20712 |
| anonimo | 9200 |
| heap | 6832 |
| binario | 1212 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22152 | 6 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10316 | 5 |
| anonimo | [anon] | 9200 | 89 |
| Mesa/driver | /dev/nvidiactl | 8860 | 20 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7820 | 5 |
| heap | [heap] | 6832 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |
| outro | /usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf | 2028 | 4 |

#### redesenho

##### red-ngl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 179184 (178764–179660) | 85476 (84656–93048) | 66820 (65984–80164) | 99684 (86404–99700) | 35484 (35400–36168) | vulkan (inferido) [forçado: GSK_RENDERER=ngl] | 1.0 (GNOME, monitor em 0,0) | 340x620 |

Decomposição da execução 5 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 94088 |
| GTK | 28192 |
| outro | 23436 |
| anonimo | 9656 |
| heap | 9432 |
| binario | 1288 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1 | 41296 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22152 | 6 |
| Mesa/driver | /dev/nvidiactl | 12956 | 22 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10316 | 5 |
| anonimo | [anon] | 9656 | 94 |
| heap | [heap] | 9432 | 1 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7884 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/librsvg-2.so.2.50.0 | 4032 | 5 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libgallium-25.2.8-0ubuntu0.24.04.4.so | 3268 | 5 |

#### minimal 310x420, EGL só NVIDIA

##### min310-egl-nvidia

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

Variáveis de ambiente extras: __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/10_nvidia.json

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 110576 (110548–110644) | 62869 (62810–62888) | 56220 (56176–56248) | 45364 (45304–45420) | 21736 (21724–21788) | GskNglRenderer [forçado: GSK_RENDERER=ngl] | 1 | 310x420 |

Decomposição da execução 3 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 44976 |
| GTK | 22860 |
| outro | 19208 |
| anonimo | 7936 |
| heap | 6180 |
| binario | 420 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-gpucomp.so.595.99.02 | 22152 | 6 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libnvidia-eglcore.so.595.99.02 | 10316 | 5 |
| Mesa/driver | /dev/nvidiactl | 8860 | 20 |
| anonimo | [anon] | 7936 | 82 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 7820 | 5 |
| heap | [heap] | 6180 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1756 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.8000.0 | 1624 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libcrypto.so.3 | 1416 | 5 |

#### minimal 310x420, GL desligado

##### min310-cairo-nogl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

Variáveis de ambiente extras: GDK_DEBUG=gl-disable

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 49956 (49856–49980) | 22441 (22413–22454) | 18052 (18016–18072) | 31904 (31840–31916) | 11108 (11100–11116) | GskCairoRenderer [forçado: GSK_RENDERER=cairo] | 1 | 310x420 |

Decomposição da execução 5 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| GTK | 21268 |
| outro | 18912 |
| anonimo | 4052 |
| heap | 3768 |
| Mesa/driver | 1532 |
| binario | 424 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 6804 | 5 |
| anonimo | [anon] | 4052 | 67 |
| heap | [heap] | 3768 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1664 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.8000.0 | 1624 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libcrypto.so.3 | 1416 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 1360 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.33 | 1348 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.8000.0 | 1012 | 5 |

#### minimal 340x620, GL desligado

##### min340-cairo-nogl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

Variáveis de ambiente extras: GDK_DEBUG=gl-disable

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 50144 (49640–50216) | 22695 (22357–22716) | 18324 (18004–18376) | 31820 (31636–31840) | 11372 (11112–11376) | GskCairoRenderer [forçado: GSK_RENDERER=cairo] | 1 | 340x620 |

Decomposição da execução 3 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| GTK | 21304 |
| outro | 18872 |
| anonimo | 4052 |
| heap | 4040 |
| Mesa/driver | 1508 |
| binario | 368 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 6804 | 5 |
| anonimo | [anon] | 4052 | 64 |
| heap | [heap] | 4040 | 1 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1664 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.8000.0 | 1624 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libcrypto.so.3 | 1416 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 1360 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.33 | 1348 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.8000.0 | 1012 | 5 |

#### redesenho, GL desligado

##### red-cairo-nogl

Monitores (escala por monitor; a janela abre em 0,0): HDMI-1@0,0=1.0 Xft.dpi=96

Variáveis de ambiente extras: GDK_DEBUG=gl-disable

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 61836 (61540–62316) | 29304 (29193–30004) | 23828 (23692–24548) | 37832 (37740–38008) | 14028 (13968–14820) | vulkan (inferido) [forçado: GSK_RENDERER=cairo] | 1.0 (GNOME, monitor em 0,0) | 340x620 |

Decomposição da execução 5 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| GTK | 26172 |
| outro | 22776 |
| heap | 5080 |
| anonimo | 4976 |
| Mesa/driver | 1532 |
| binario | 1300 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.1400.5 | 6804 | 5 |
| heap | [heap] | 5080 | 1 |
| anonimo | [anon] | 4976 | 80 |
| GTK | /usr/lib/x86_64-linux-gnu/librsvg-2.so.2.50.0 | 4032 | 5 |
| outro | /var/cache/fontconfig/0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-9 | 3368 | 1 |
| outro | /usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf | 3168 | 6 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1664 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.8000.0 | 1604 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 1484 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libcrypto.so.3 | 1416 | 5 |

## T15: Redesenho no container

**Como.** Mesmo ambiente da T6 (imagem `sentinel-perf:1.95-gtk`, GTK 4.8.3, libadwaita 1.2, Xvfb 1280x800x24, `--cpus 2 --memory 4g`), `dev/perf/container.sh <binário> --runs 5`, classificador corrigido. Redesenho: o mesmo binário da T14 (`28077a3`, sha256 `eed80bb44b2d…`), sem daemon. Mínimo: o mesmo binário da T5/T6 (`f4ebee0fdcce…`) em 340x620. Para o GL desligado: `--renderer cairo --env GDK_DEBUG=gl-disable` (o GTK 4.8 aceita a variável). Nada abriu na tela do dono.

**Ressalva.** Caminho sem GPU: o GL daqui é llvmpipe (libLLVM), à parte, e não representa um desktop nem um notebook com GPU integrada. As linhas de mínimo 310x420 e main vêm da T6 (outro bloco, mesma imagem).

| Binário | SHA do código | Janela | Renderer | **Anonymous** KiB, mediana (mín–máx) | Rss (contexto) | Private (bruto) | Pss (bruto) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| minimal (T6) | `5d81085` | 310x420 | padrão (GL, llvmpipe) | **102236 (102092–102408)** | 182224 (181856–182440) | 138180 (137808–138256) | 159610 (159246–159772) |
| main (T6) | `910e8d8` | 310x420 | padrão (GL, llvmpipe) | **103964 (103560–104000)** | 184804 (184592–185124) | 140052 (139968–140592) | 161812 (161722–162276) |
| minimal | `5d81085` | 340x620 | padrão (GL, llvmpipe) | **102300 (101988–102424)** | 181264 (180884–182004) | 137340 (136880–137964) | 158718 (158308–159398) |
| **redesenho** | `28077a3` | 342x620 | padrão (GL, llvmpipe) | **109584 (109128–109868)** | 190428 (190056–190948) | 146016 (145548–146492) | 167648 (167207–168120) |
| minimal (T6) | `5d81085` | 310x420 | cairo | **20312 (20092–20360)** | 83372 (82920–83768) | 41460 (40656–42040) | 61881 (61209–62326) |
| main (T6) | `910e8d8` | 310x420 | cairo | **20456 (20448–20468)** | 84932 (84768–85352) | 43372 (43228–43680) | 63567 (63404–63920) |
| minimal | `5d81085` | 340x620 | cairo | **20324 (20312–20332)** | 82600 (82072–82816) | 40144 (39228–40400) | 60798 (60056–61022) |
| **redesenho** | `28077a3` | 342x620 | cairo | **21812 (21752–21836)** | 86264 (85916–86408) | 44536 (44216–44720) | 64812 (64485–65000) |
| minimal, GL desligado | `5d81085` | 340x620 | cairo + `GDK_DEBUG=gl-disable` | **6148 (6124–6260)** | 26980 (26604–27328) | 21804 (21392–22068) | 23877 (23459–24172) |
| **redesenho**, GL desligado | `28077a3` | 342x620 | cairo + `GDK_DEBUG=gl-disable` | **7832 (7816–7880)** | 30812 (30688–31056) | 24892 (24744–24984) | 27334 (27183–27472) |

**Leitura (Anonymous).**

- **Redesenho sobre o mínimo 340x620:** **+7,3 MB** no padrão (109,6 contra 102,3 MB), **+1,5 MB** no cairo (21,8 contra 20,3) e **+1,7 MB** com o GL desligado (7,8 contra 6,1). Em Rss: +9,2, +3,7 e +3,8 MB.
- **Redesenho sobre a main (T6):** **+5,6 MB** no padrão e **+1,4 MB** no cairo. As janelas diferem (342x620 contra 310x420) e os blocos também; o mínimo nos dois tamanhos dá a mesma Anonymous (102,2 e 102,3 MB no padrão), então o tamanho quase não entra na conta.
- **Quanto do Rss é biblioteca compartilhada** (Rss menos Anonymous, páginas de arquivo): no redesenho, **80,8 MB de 190 MB (42%)** no padrão, **64,5 MB de 86 MB (75%)** no cairo e **23,0 MB de 31 MB (75%)** com o GL desligado.
- **GL desligado:** a Mesa sai do mapa (16 KiB na classe Mesa/driver, contra 48 MB com cairo só). No redesenho, contra o cairo: **−14,0 MB de Anonymous e −55 MB de Rss**; contra o padrão: −101,8 MB e −160 MB. Isso confirma o que a T6 deixou como hipótese: com `GSK_RENDERER=cairo` o peso da Mesa vem do GL que o GDK abre, não do renderer do GSK.
- **O redesenho abre nas três configurações e nada foi morto pelo limite de 4 GB** (WPF-20, WPF-21). Foi conferido que a janela é mapeada; aparência, clique e animação não foram conferidos no container.
- **Janela 342x620** no Xvfb, 2 px mais larga que os 340x620 do desktop (T14), nas três configurações. A causa não foi investigada.

### Saída completa do measure.sh no container: redesenho

#### Contêiner sem GPU: renderer padrão

##### redesenho 28077a3

Monitores (escala por monitor; a janela abre em 0,0): n/d Xft.dpi=n/d

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 190428 (190056–190948) | 167648 (167207–168120) | 146016 (145548–146492) | 44456 (44412–44508) | 109584 (109128–109868) | gl (inferido) | n/d | 342x620 |

Decomposição da execução 5 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| heap | 90336 |
| Mesa/driver | 63300 |
| GTK | 20800 |
| anonimo | 7652 |
| outro | 7008 |
| binario | 1332 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| heap | [heap] | 90336 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 51176 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 9540 | 5 |
| anonimo | [anon] | 7652 | 203 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 6008 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1592 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1584 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1364 | 5 |
| binario | /perf-bin/sentinel-widget | 1332 | 4 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1036 | 5 |

#### Contêiner sem GPU: GSK_RENDERER=cairo

##### redesenho 28077a3

Monitores (escala por monitor; a janela abre em 0,0): n/d Xft.dpi=n/d

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 86264 (85916–86408) | 64812 (64485–65000) | 44536 (44216–44720) | 41700 (41592–41800) | 21812 (21752–21836) | gl (inferido) [forçado: GSK_RENDERER=cairo] | n/d | 342x620 |

Decomposição da execução 2 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 47948 |
| GTK | 20408 |
| heap | 7040 |
| outro | 6368 |
| anonimo | 3296 |
| binario | 1204 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 39672 | 4 |
| heap | [heap] | 7040 | 1 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5888 | 5 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 5756 | 5 |
| anonimo | [anon] | 3296 | 162 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1592 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1584 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1364 | 5 |
| binario | /perf-bin/sentinel-widget | 1204 | 4 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1036 | 5 |

### Saída completa do measure.sh no container: minimal 340x620

#### Contêiner sem GPU: renderer padrão

##### minimal 340x620

Monitores (escala por monitor; a janela abre em 0,0): n/d Xft.dpi=n/d

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 181264 (180884–182004) | 158718 (158308–159398) | 137340 (136880–137964) | 44004 (43924–44040) | 102300 (101988–102424) | GskGLRenderer | 1 | 340x620 |

Decomposição da execução 1 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| heap | 85588 |
| Mesa/driver | 63208 |
| GTK | 20424 |
| outro | 6256 |
| anonimo | 5412 |
| binario | 376 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| heap | [heap] | 85588 | 1 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 51176 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 9416 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5772 | 5 |
| anonimo | [anon] | 5412 | 178 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1584 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1584 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1364 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1008 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libepoxy.so.0.0.0 | 1004 | 6 |

#### Contêiner sem GPU: GSK_RENDERER=cairo

##### minimal 340x620

Monitores (escala por monitor; a janela abre em 0,0): n/d Xft.dpi=n/d

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 82600 (82072–82816) | 60798 (60056–61022) | 40144 (39228–40400) | 42456 (42396–42844) | 20324 (20312–20332) | GskCairoRenderer [forçado: GSK_RENDERER=cairo] | 1 | 340x620 |

Decomposição da execução 2 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| Mesa/driver | 48024 |
| GTK | 19900 |
| heap | 5696 |
| outro | 5380 |
| anonimo | 3192 |
| binario | 408 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/libLLVM-15.so.1 | 39672 | 4 |
| Mesa/driver | /usr/lib/x86_64-linux-gnu/dri/swrast_dri.so | 5840 | 5 |
| heap | [heap] | 5696 | 1 |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5564 | 5 |
| anonimo | [anon] | 3192 | 154 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1608 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1572 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 1364 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1032 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 984 | 5 |

### Saída completa do measure.sh no container: redesenho, GL desligado

##### redesenho 28077a3, cairo + gl-disable

Monitores (escala por monitor; a janela abre em 0,0): n/d Xft.dpi=n/d

Variáveis de ambiente extras: GDK_DEBUG=gl-disable

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 30812 (30688–31056) | 27334 (27183–27472) | 24892 (24744–24984) | 5944 (5860–6072) | 7832 (7816–7880) | cairo (inferido) [forçado: GSK_RENDERER=cairo] | n/d | 342x620 |

Decomposição da execução 5 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| GTK | 17772 |
| outro | 5732 |
| heap | 3388 |
| anonimo | 2564 |
| binario | 1340 |
| Mesa/driver | 16 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5872 | 5 |
| heap | [heap] | 3388 | 1 |
| anonimo | [anon] | 2564 | 56 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1560 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1468 | 5 |
| binario | /perf-bin/sentinel-widget | 1340 | 4 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 1064 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1032 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 848 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libharfbuzz.so.0.60000.0 | 832 | 5 |

### Saída completa do measure.sh no container: minimal 340x620, GL desligado

##### minimal 340x620, cairo + gl-disable

Monitores (escala por monitor; a janela abre em 0,0): n/d Xft.dpi=n/d

Variáveis de ambiente extras: GDK_DEBUG=gl-disable

5 execução(ões); valores em KiB: mediana (mín–máx).

| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 26980 (26604–27328) | 23877 (23459–24172) | 21804 (21392–22068) | 5196 (5052–5260) | 6148 (6124–6260) | GskCairoRenderer [forçado: GSK_RENDERER=cairo] | 1 | 340x620 |

Decomposição da execução 1 (a de RSS mediano), RSS por classe:

| Classe | RSS KiB |
| --- | --- |
| GTK | 17472 |
| outro | 4656 |
| anonimo | 2500 |
| heap | 1960 |
| binario | 376 |
| Mesa/driver | 16 |

Top 10 por RSS:

| Classe | Mapeamento | RSS KiB | Mapeamentos |
| --- | --- | --- | --- |
| GTK | /usr/lib/x86_64-linux-gnu/libgtk-4.so.1.800.3 | 5752 | 5 |
| anonimo | [anon] | 2500 | 48 |
| heap | [heap] | 1960 | 1 |
| GTK | /usr/lib/x86_64-linux-gnu/libgio-2.0.so.0.7400.6 | 1580 | 5 |
| outro | /usr/lib/x86_64-linux-gnu/libc.so.6 | 1468 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.7400.6 | 1016 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libadwaita-1.so.0 | 980 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libcairo.so.2.11600.0 | 892 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30 | 848 | 5 |
| GTK | /usr/lib/x86_64-linux-gnu/libharfbuzz.so.0.60000.0 | 752 | 5 |

## T16: Soak de 2 h do redesenho

**Como.** `dev/perf/soak.sh ../perf-redesign/target/release/sentinel-widget --sentinel ../perf-redesign/target/release/sentinel --minutes 120 --interval 5` no desktop do dono (19:41 às 21:42, GTK 4.14.5, renderer padrão = ngl, GPU NVIDIA, antes da T8, perfil de release original). Widget e daemon do mesmo worktree, `28077a3` (sha256 do widget `eed80bb44b2d…`, do daemon `e39e60a4662c…`), no sandbox do script. Três sessões vivas, uma trocada por id novo a cada 5 ciclos, `session_ttl_mins = 5`, timeout de pedido 15 s; os pedidos terminam em `deny` ou timeout.

**Veredito: `estável`** pela regra de 5% sobre a **Anonymous**: média das 3 últimas amostras 38896 KiB contra 37668 das 3 primeiras (**+3,3%**). Rss ao lado: +1,5% (185353 para 188044 KiB), também `estável`. Pico 38896 KiB de Anonymous e 188044 KiB de Rss (minuto 80). Inclinação: +702 KiB/h de Anonymous e +1229 KiB/h de Rss.

```
monitores: HDMI-1@0,0=1.0 Xft.dpi=96
janela fechada durante a corrida: não; escala/monitor mudou: não
widget: ../perf-redesign/target/release/sentinel-widget
arena: padrão
sessões criadas no total: 92 (3 vivas por vez, uma trocada a cada 5 ciclos)
sessões no daemon (início/meio/fim): 3/6/6 (TTL de 5 min; sem poda o fim seria 92)
ticks: 1795 (3 sessões cada); pedidos: 898 negados, 448 deixados ao timeout; aprovados: 0
csv: /home/will-cavern/orca/workspaces/sentinel/widget-performance/target/perf/soak-redesign-28077a3.csv
log do daemon (decisão/origem): {'deny/widget': 898, 'None/timeout': 448}
amostras: 25
pico: 38896 KiB Anonymous (minuto 80.0); 188044 KiB RSS (minuto 80.0)
Anonymous, média das 3 primeiras: 37668 KiB; das 3 últimas: 38896 KiB; diferença +3.3%
RSS, média das 3 primeiras: 185353 KiB; das 3 últimas: 188044 KiB; diferença +1.5%
inclinação: +702 KiB/h (Anonymous), +1229 KiB/h (RSS), -110 KiB/h (Private), +413 KiB/h (PSS)
veredito: estável (Anonymous)
veredito RSS: estável
```

**Eventos da corrida.**

- **A janela não foi fechada** e **o monitor e a escala não mudaram** (HDMI-1 em 0,0, escala 1.0, nas 25 amostras).
- **Dois degraus de Anonymous, e plano no resto:** de 36,8 para 38,1 MB entre os minutos 0 e 5 (aquecimento: primeiras sessões desenhadas), plano até o minuto 65; mais 0,8 MB (38084 → 38896 KiB) entre os minutos 65 e 80, plano até o fim (40 min). A causa do segundo degrau não foi identificada. A Anonymous de hoje com 3 sessões na tela (38,9 MB) está 3,4 MB acima da ociosa sem daemon da T14 (35,5 MB).
- A Private e a Pss caem e voltam entre os minutos 70 e 85 (86 → 72 → 86 MB) sem mudança na Anonymous: é o efeito dos outros processos sobre páginas compartilhadas, o motivo de elas não entrarem nas comparações.

**Sessões e poda.** 92 sessões criadas; o daemon tinha 3 / 6 / 6 no início, meio e fim e ficou entre 6 e 7 durante a corrida: a poda pelo TTL aconteceu continuamente.

**Pedidos.** 898 negados (`deny/widget`) e 448 por timeout no log do daemon, **0 aprovados**.

**MALLOC_ARENA_MAX=2.** Não houve `cresce`, então a segunda corrida não foi necessária (WPF-11).

**Amostras (`target/perf/soak-redesign-28077a3.csv`).**

```
minuto,rss_kib,pss_kib,private_kib,anonymous_kib,sessoes
0.07,181812,93408,82088,36836,3
5.00,187124,96687,85368,38084,6
10.02,187124,96687,85368,38084,7
15.03,187124,96686,85368,38084,7
20.05,187124,96686,85368,38084,6
25.00,187124,96687,85368,38084,6
30.02,187124,96687,85368,38084,7
35.02,187124,96687,85368,38084,7
40.03,187124,96686,85368,38084,6
45.05,187124,96687,85368,38084,6
50.00,187124,96686,85368,38084,7
55.02,187124,96687,85368,38084,7
60.03,187124,96687,85368,38084,6
65.05,187124,96687,85368,38084,7
70.05,187632,89635,72468,38468,7
75.00,187856,89913,72692,38708,7
80.02,188044,90100,72880,38896,6
85.03,188044,97661,86288,38896,7
90.05,188044,97660,86288,38896,7
95.00,188044,97659,86288,38896,7
100.00,188044,97660,86288,38896,6
105.02,188044,97659,86288,38896,7
110.03,188044,97660,86288,38896,7
115.05,188044,97660,86288,38896,7
120.00,188044,97660,86288,38896,6
```

## T8: Aplicação de `strip` e LTO

**Decisão: nada aplicado; o `Cargo.toml` não mudou.** A regra (WPF-05, calculada na Anonymous) pede que a mediana caia pelo menos 5% com variação mín–máx ≤ 5% nas 5 execuções. Na T7:

| Variante | Anonymous mediana KiB | Contra o original (31820) | Variação mín–máx | Passa |
| --- | --- | --- | --- | --- |
| `strip = true` | 31836 | +0,05% | 0,2% | não |
| `lto = true` | 31820 | 0,00% | 0,2% | não |
| `strip + lto` | 31820 | 0,00% | 0,3% | não |

Nenhuma reduz a Anonymous. `panic = "abort"` não é aplicado em nenhum caso (WPF-06). As variantes foram medidas na main anterior ao redesenho (`910e8d8`); o redesenho não foi medido com elas. O efeito delas é só no tamanho do arquivo (`strip + lto` −43% no binário da T7), que fica como opção de distribuição, fora da regra deste spike. Como nada foi aplicado, não há medida extra com perfil novo. Gate completo verde: 334 testes passaram, 2 ignorados (`cargo test --workspace --all-targets` na branch com o redesenho).

## T10: Checagem no desktop do dono

**Como.** Uso real, sem sandbox: `sentinel daemon` e `sentinel-widget` de release em `28077a3` (sha256 `e39e60a4662c…` e `eed80bb44b2d…`), na porta padrão, com a config e o estado reais do dono e os hooks reais das sessões dele (o cliente do hook é o que o `settings.json` do dono já apontava, um binário de debug de outro worktree). O serviço do systemd ficou parado; `settings.json` e a unit não mudaram (sha256 conferido antes e depois). Dois monitores (DP-1 em 0,0 e HDMI-1 em 1366,0), 6 de dezembro de 2026. Uma leitura de `smaps_rollup` por medida (não é mediana de 5 execuções). Renderer padrão inferido como ngl pelos mapeamentos (Mesa e NVIDIA mapeadas; o widget não o imprime); na versão leve o cairo é forçado e nenhum driver de GL aparece no mapa (nada de Mesa, NVIDIA, `libLLVM`, `/dev/nvidia*` ou `dri`); ficam mapeados só os carregadores GLVND (`libEGL.so.1`, `libGL.so.1`, `libGLX`, `libGLdispatch`).

| Medida | Hora | Desde a abertura | Estado | Janela | **Anonymous** KiB | Rss (contexto) | Private (bruto) | Pss (bruto) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| padrão, início | 22:37:35 | 47 s | 0 sessões | 340x620 | **35480** | 176076 | 59540 | 79206 |
| padrão, fim | 22:50:12 | 13 min | 3 sessões | 340x620 | **37736** | 187244 | 66232 | 85909 |
| leve (`GSK_RENDERER=cairo GDK_DEBUG=gl-disable`) | 22:50:53 | 40 s | 3 sessões | 340x620 | **15068** | 63752 | 26960 | 32297 |
| leve, extra antes de fechar | 23:06:10 | 16 min | recolhido | 117x34 | **17856** | 66676 | 29772 | 35136 |

As três primeiras são as medidas pedidas; a quarta foi tirada a mais, logo antes de fechar. O intervalo entre as duas do padrão foi de **12,6 minutos**. Entre 22:36 e 22:50 o daemon registrou eventos de 3 sessões do dono (prompts, paradas, notificações e pedidos de permissão).

**Comparação com o soak (T16, mesmo binário, renderer padrão, 3 sessões vivas).**

- **Padrão:** Anonymous de 35480 para 37736 KiB (+2,3 MB, +6,4%) e Rss de 176076 para 187244 KiB (+11,2 MB, +6,3%). A primeira medida é com a tela vazia, então a diferença inclui o primeiro desenho das sessões; não é a mesma conta da regra de 5% do soak, que parte de 3 sessões já na tela. O fim (37,7 MB) fica **dentro da faixa do soak** (36836 a 38896 KiB de Anonymous; Rss de 181812 a 188044 KiB).
- **Leve:** com as mesmas 3 sessões, 15068 contra 37736 KiB de Anonymous (**−22,7 MB, −60%**) e 63752 contra 187244 KiB de Rss (**−123 MB, −66%**), abaixo da meta original de 80 MB de RSS.
- **Crescimento da versão leve não foi medido por soak.** A leitura extra subiu 2,8 MB de Anonymous (+18,5%) em 16 minutos, com a janela já recolhida e outro estado de sessões; duas amostras não dão tendência. O soak de 2 h da T16 vale só para o renderer padrão.

**Conferência do dono na versão leve.** Nas palavras do dono: "Em termos de performance e animações, sim, está funcionando normalmente." A frase não cita clique nem arrasto. O `widget.json`, que o próprio widget grava ao fixar, recolher ou expandir, passou de `x=3210 y=334` expandido (abertura da versão leve) para `x=3087 y=244` recolhido: durante a conferência a janela mudou de lugar e o botão de recolher foi acionado.

**Confirmação posterior do dono (registrada em 6 de dezembro de 2026, repassada pelo Tech Lead).** Na versão leve (`GSK_RENDERER=cairo` com o GL desligado), funcionaram: aprovar e negar um pedido com clique real, arrastar a janela com o alfinete desligado, e recolher e expandir.

**Prova de aprovar e negar na versão leve.** Na sessão acima o `widget.json` acompanhou o arrasto e o recolher, mas o `deny` e o `allow` do log eram de quando o widget aberto era o padrão. O dono repetiu os dois num widget leve novo, no mesmo dia: `sentinel-widget` de `28077a3` (sha256 `eed80bb44b2d…`), **PID 1694796**, aberto às 23:18:47 com `GSK_RENDERER=cairo` e `GDK_DEBUG=gl-disable` (lidos de `/proc/1694796/environ`), sem driver de GL no mapa; daemon do mesmo SHA (`e39e60a4662c…`) com a config real do dono. Linhas `PermissionRequest` do `events.jsonl` enquanto ele esteve aberto (sem o id da sessão e o conteúdo do pedido):

| `ts` (UTC) | Hora local | `tool` | `decision` | `source` | `latency_ms` |
| --- | --- | --- | --- | --- | --- |
| `2026-12-07T02:24:42.101Z` | 23:24:42 | Bash | `allow` | `widget` | 6693 |
| `2026-12-07T02:24:44.601Z` | 23:24:44 | Bash | `deny` | `widget` | 2329 |

Logo depois, às 23:24:50, o mesmo PID seguia vivo, com a janela expandida em 340x620, 17020 KiB de Anonymous e 65740 KiB de Rss (leitura única). Widget e daemon foram fechados às 23:24:58.

**`widget.json`.** O uso mudou o arquivo do dono (original `x=3170 y=255`, expandido, sem pin; no fim da primeira sessão `x=3087 y=244`, **recolhido**, sem pin). Ficou como está, por decisão do coordenador. Na repetição o dono expandiu a janela, e o widget gravou `x=3155 y=311`, expandido, sem pin.

## Conclusão

Métrica: **Anonymous** (a memória que o processo aloca). O Rss fica como contexto; Pss e Private são dado bruto. Valores em MB = 1000 KiB. Salvo indicação, desktop do dono (NVIDIA, GTK 4.14.5), medianas de 5 execuções, widget ocioso sem daemon (T14).

> **Recomendação: a versão leve, aplicada pelo próprio widget** (opção 1 do plano). O dono conferiu nela performance e animações, aprovar e negar um pedido, arrastar com o alfinete desligado e recolher e expandir (T10). A meta fica em Anonymous, com o Rss ao lado.

### O que pesa

| Parcela da Anonymous do redesenho (35,5 MB) | KiB | Parte |
| --- | --- | --- |
| Framework: mínimo GTK4 + libadwaita em 340x620 | 30928 | 87% |
| Sentinel: redesenho acima do mínimo no mesmo tamanho | 4556 | 13% |

Pela main antiga: ela acrescentava 900 KiB (31812 contra 30912 do mínimo no tamanho dela, 310x420) e o redesenho acrescenta mais 3672 KiB sobre a main (35484 contra 31812). O tamanho da janela não pesa (30912 e 30928 KiB no mínimo nos dois tamanhos). **O código do Sentinel custa pouco: cerca de 4,6 MB.**

**Quanto do Rss é biblioteca compartilhada** (Rss menos Anonymous, páginas de arquivo):

| Configuração | Anonymous | Rss (contexto) | Páginas de arquivo |
| --- | --- | --- | --- |
| mínimo 340x620, padrão | 30,9 MB | 157 MB | 126 MB (80%) |
| main antiga, padrão | 31,8 MB | 160 MB | 128 MB (80%) |
| redesenho, padrão | 35,5 MB | 179 MB | 144 MB (80%) |
| mínimo 340x620, versão leve | 11,4 MB | 50 MB | 39 MB (77%) |
| redesenho, versão leve | 14,0 MB | 62 MB | 48 MB (77%) |

**Causa provável: o caminho GL** (o GL que o GDK abre, com a Mesa e o driver da NVIDIA), e não o código do Sentinel. Evidência:

- **Decomposição do redesenho (T14), classe Mesa/driver:** 94088 KiB de RSS no padrão contra 1532 KiB na versão leve. Os maiores mapeamentos do padrão são `libLLVM` (41296 KiB), `libnvidia-gpucomp` (22152), `/dev/nvidiactl` (12956) e `libnvidia-eglcore` (10316); nenhum deles está entre os dez maiores na versão leve.
- **Desligar o GL do GDK** leva o redesenho de 35,5 para 14,0 MB de Anonymous (−21,5 MB, −60%) e de 179 para 62 MB de Rss (−117 MB).
- **Trocar só o renderer não basta:** `GSK_RENDERER=cairo` sozinho tirou 1,4 MB de Anonymous no mínimo (30912 para 29468 KiB) e 27 MB de Rss (T5). No contêiner, o redesenho vai de 21,8 MB com cairo para 7,8 MB com o GL também desligado (T15).
- **O binário não é a causa:** `strip` e LTO não mudam a Anonymous (T7, T8).

O contêiner (T6, T15) mede o caminho sem GPU por llvmpipe, que é outro; ele confirma a direção, não os valores de um desktop. Com o EGL só da NVIDIA (`__EGL_VENDOR_LIBRARY_FILENAMES`), o mínimo ficou em 21,7 MB de Anonymous e 111 MB de Rss (contra 30,9 e 161): **é específico desta máquina; fica como dado e fora do plano.**

### Crescimento

| Soak do redesenho (T16), trecho | Anonymous | Inclinação |
| --- | --- | --- |
| minutos 0 a 5 | 36836 para 38084 KiB (+1248) | degrau de início |
| minutos 5 a 65 (13 amostras) | 38084 KiB, constante | 0 KiB/h |
| minutos 65 a 80 | 38084 para 38896 KiB (+812) | segundo degrau |
| **minutos 80 a 120 (9 amostras)** | **38896 KiB, constante** | **0 KiB/h** (Rss: 188044 KiB, também 0) |

**Não é crescimento contínuo nas 2 h medidas: são degraus, e plano entre eles e depois do último.** O primeiro é aquecimento do início (primeiras sessões desenhadas; que sejam caches é hipótese, não medida). A inclinação de +702 KiB/h da corrida inteira vem só dos dois degraus; o veredito é `estável` (+3,3%, limite de 5%).

**Achado em aberto:** o segundo degrau (+0,8 MB no minuto 65) não tem causa identificada, e o soak da main (T9) também teve um (+5,2 MB de Rss entre os minutos 30 e 35). Duas horas não dizem se degraus assim se repetem em dias de uso.

**T10 (uso real):** de 35,5 para 37,7 MB em 12,6 minutos. A primeira leitura é com a tela vazia e a segunda com 3 sessões; o fim fica dentro da faixa do soak (36,8 a 38,9 MB). É compatível com o aquecimento; duas leituras sozinhas não dão inclinação.

**Versão leve: crescimento não decidido.** Não houve soak com ela. No uso real foi de 15,1 MB (40 s) a 17,9 MB (16 min, recolhida, outro estado de sessões).

### Plano de correção (spec própria; nada disto foi feito neste spike)

**Opção 1 (recomendada): versão leve aplicada pelo próprio widget**, antes do init do GTK, como já é feito com `GDK_BACKEND=x11` em `widget/src/ui.rs`.

1. **Variáveis antes do init:** `GSK_RENDERER=cairo`; e, conforme o GTK **em execução** (`gtk4::major_version()` e `minor_version()`, que o gtk4-rs 0.8 permite chamar antes do init), `GDK_DISABLE=gl` no 4.16 ou mais novo, ou `GDK_DEBUG=gl-disable` antes disso (medido no 4.14.5 do desktop e no 4.8.3 do contêiner). Se o dono já definiu essas variáveis, o widget respeita o valor de `GSK_RENDERER` e acrescenta à lista de `GDK_DEBUG` ou `GDK_DISABLE` sem apagar o resto.
2. **Opção para voltar:** uma chave no `config.json` (proposta: `widget_renderer`, com `leve` por padrão e `padrao` para não definir nada), lida antes do init.
3. **Teste da ordem:** a preparação do ambiente recebe o lançamento do GTK como função (`start(launch)`); o teste passa uma função que confere as variáveis no momento em que seria chamada. Mais um teste da escolha das variáveis por versão, por opção do dono e com valores já definidos.
4. **Antes de entregar:** soak de 2 h na versão leve e uma medida de CPU com a lista rolando e mudando (o renderer de software não teve CPU nem suavidade medidos).

**Riscos.** `GDK_DEBUG` é variável de depuração, sem garantia entre versões do GTK; o 4.16 separou parte dela em `GDK_DISABLE`. **Nada foi medido no 4.16 ou mais novo**: o valor `gl` de `GDK_DISABLE` consta da documentação do GTK, não de uma medida nossa. Se uma versão ignorar a variável, o esperado é o widget voltar ao caminho GL e à memória de hoje (não verificado). Transparência e cantos arredondados (T14) e animações, clique, arrasto e recolher (dono, T10) foram conferidos no 4.14.5.

**Opção 2: manter o renderer padrão** e rever só a meta (abaixo). Sem código novo.

### Meta proposta

Piso medido: o mínimo GTK4 + libadwaita em 340x620 tem **30,9 MB de Anonymous (157 MB de Rss)** no padrão e **11,4 MB (50 MB)** na versão leve.

| Cenário | Meta de Anonymous | Rss (contexto) | Leituras que a sustentam |
| --- | --- | --- | --- |
| **Com a versão leve** | **≤ 20 MB** | ≤ 80 MB | 14,0 (ocioso), 15,1 e 17,9 MB (uso real); Rss de 62 a 67 MB |
| Com o renderer padrão | ≤ 42 MB | ≤ 200 MB | 35,5 (ocioso) a 38,9 MB (pico do soak); Rss de 179 a 188 MB |

A meta vale no desktop medido, ocioso ou com até 3 sessões, medida com `dev/perf/`. A folga de 20 MB sobre a versão leve é estreita contra a leitura de 17,9 MB e deve ser revista com o soak dela.

| Meta anterior (em Rss) | Padrão (179 MB; 176 a 188 em uso) | Versão leve (62 MB; 64 a 67 em uso) |
| --- | --- | --- |
| 80 MB (spec original) | não cumpre; nem o mínimo cumpre (157 MB) | cumpre |
| 160 MB (PM, merge da interface) | não cumpre | cumpre |
| 100 MB (PM, longo prazo) | não cumpre | cumpre |

Em Anonymous essas três metas não se aplicam diretamente: eram de Rss, que nesta máquina é cerca de 80% biblioteca compartilhada no padrão.

### Decisão do dono (T12)

**Decidido em 2026-12-06 (AD-032 em `.specs/STATE.md`).** A versão leve passa a ser o padrão do widget, numa spec de correção nova, com opção para voltar ao modo normal. Meta da versão leve: **Anonymous ≤ 25 MB e Rss ≤ 80 MB**, com `dev/perf/` no desktop, ociosa ou com até 3 sessões. É provisória: será revista depois do soak de 2 h da versão leve, que é critério de entrega da correção. Substitui os 80 MB de RSS da `widget-flutuante`. O dono ficou com 25 MB no lugar dos 20 MB propostos acima; a tabela da proposta fica como registro.

### Não investigado ou não medido

- **Janela de 342x620 no contêiner** (340x620 no desktop): não investigada.
- A causa do segundo degrau do soak.
- Soak, CPU e suavidade na versão leve; qualquer coisa em GTK 4.16 ou mais novo; GPU integrada (AMD ou Intel).
- O EGL só da NVIDIA no redesenho (medido só no mínimo).

