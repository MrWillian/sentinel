# Site do Sentinel

A página em `/` (português) e `/en/` (inglês). Node 22.23.4 ou mais novo.

```sh
npm ci
SITE_RELEASE_FIXTURE=tests/fixtures/release.json npm run build   # sem a API do GitHub
npm run check
npm run test:unit
npx playwright install chromium   # uma vez
npm run test:e2e
```

## Capturas do widget

A página mostra o widget que o visitante baixa. Por isso as imagens saem do pacote de uma
release publicada, nunca de um build da `main`.

```sh
npm run capture              # a última release
npm run capture -- v0.5.0    # uma release específica
```

Precisa de Docker e do Chromium do Playwright. O comando:

1. baixa `sentinel-<tag>-x86_64-linux.tar.gz` e `SHA256SUMS` da release e confere o hash;
2. roda o `sentinel-widget` do pacote em um contêiner `sentinel-perf:noble`
   (`dev/perf/Dockerfile.noble`, criado na primeira vez), sem rede, com Xvfb próprio e
   `GDK_SCALE=2`: `sentinel-widget --capture v3-expandido-escuro <arquivo>` e
   `v3-expandido-claro`;
3. recorta a margem branca do canvas (776×1230 para a janela de 680×1190) e grava
   `src/assets/widget-dark.png`, `widget-light.png` e `widget-release.txt` (a tag);
4. redesenha os cartões `public/og-pt.png` e `og-en.png`, que levam a captura escura.

Capturas e cartões mudam sempre juntos: olhe os quatro e commite todos. Se só um texto do
cartão mudou, basta `node scripts/og.mjs`. Os cartões usam a fonte do sistema de quem os
gera.

Se a janela do widget mudar de tamanho, o comando para e diz o que ajustar.
