# Site do Sentinel Design

**Spec**: `.specs/features/site-sentinel/spec.md`
**Status**: Draft

---

## Architecture Overview

Um projeto Astro estático em `site/`, com `package.json` e lockfile próprios. Uma página em componentes, renderizada duas vezes (`pt` e `en`). Tudo que muda é lido no build: textos, comandos e a release. No navegador só há um script pequeno de aprimoramento.

```mermaid
flowchart LR
    T[i18n/pt.json, en.json, content/*.md] --> B[astro build]
    P[data/product.json] --> B
    R[GitHub releases/latest] --> B
    B --> D[site/dist: /, /en/, sitemap, robots]
    D --> Q[testes, axe, Lighthouse]
    Q -->|main e SITE_PUBLISH=true| G[deploy-pages]
```

**Abordagens consideradas**: (a) Astro estático, escolhido pelo Tech Lead; (b) HTML escrito à mão a partir do protótipo, sem paridade de chaves nem leitura de release no build; (c) gerador em Markdown (Jekyll), que não entrega a paridade nem o controle do `head` sem plugins.

---

## Layout de `site/`

```
site/
  package.json  package-lock.json  astro.config.mjs  tsconfig.json
  lighthouserc.json  playwright.config.ts
  src/data/product.json        comandos, arquivos, URLs, contato, demonstração
  src/data/release.mjs         leitura e validação da release
  src/i18n/pt.json en.json     textos curtos (pt é a fonte)
  src/i18n/index.mjs           paridade, marcadores e t()
  src/content/pt/faq.md  src/content/en/faq.md
  src/layouts/Base.astro       head, SEO, skip link
  src/components/*.astro       uma por seção
  src/pages/index.astro  src/pages/en/index.astro  src/pages/robots.txt.ts  src/pages/sitemap.xml.ts
  scripts/capture.mjs og.mjs   capturas e cartões, a partir de uma release
  src/styles/global.css        tokens dos dois temas
  src/scripts/enhance.ts       copiar, dica de idioma, âncora
  src/assets/widget-dark.png widget-light.png
  public/og-pt.png og-en.png favicon.svg
  tests/unit/*.test.mjs        node:test, sobre funções e sobre `dist/`
  tests/e2e/*.spec.ts          Playwright e axe
```

Nada de `site/` é membro do workspace Cargo nem é lido por `dev/package.sh`.

---

## Code Reuse Analysis

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| Paleta escura e clara | `widget/src/palette.rs:70-110`, protótipo | Tokens CSS: o escuro segue o protótipo, o claro segue o widget |
| Ícone | `docs/assets/icone-sentinel.svg`, `icone-sentinel-pequeno.svg` | Marca e favicon (AD-066) |
| Cenas de captura | `sentinel-widget --capture v3-expandido-{escuro,claro}` | Gerar as imagens a partir da tag da última release, sem tocar o código |
| Contêiner de captura | `dev/perf/Dockerfile.noble`, `widget/src/capture.rs:97-98` | Roda o `sentinel-widget` do tarball da release em Xvfb |
| Textos de instalação | `README.md`, `install-release.sh` | Fonte dos comandos e das afirmações |
| Actions fixadas por SHA | `.github/workflows/ci.yml`, `tests/workflows.rs` | Mesma convenção no `site.yml` |

---

## Components

### Textos e paridade
- **Location**: `site/src/i18n/`
- **Interfaces**: `checkParity(pt, en, mdFiles): string[]` (erros); `t(lang, key, vars)`.
- `astro.config.mjs` chama `checkParity` antes de construir e lança se houver erro. Chaves são planas (`hero.title`). Marcadores `{version}` e `{cmd.update}` são resolvidos por `product.json` e pela release; comandos saem como `<code>`. Ênfase do título (`<em>`) é uma chave própria, sem HTML nos JSON.

### Release
- **Location**: `site/src/data/release.mjs`
- **Interfaces**: `parseRelease(json): {tag, date, tarballUrl}` (lança); `loadRelease(env, fetch)`.
- `GET https://api.github.com/repos/MrWillian/sentinel/releases/latest`, com `Authorization: Bearer $GITHUB_TOKEN` quando existe, timeout de 10 s, sem valor de reserva. `latest` já ignora rascunho e pré-release. `SITE_RELEASE_FIXTURE=<arquivo>` é só para teste e é recusado com `SITE_DEPLOY=1`.

### Página e head
- **Location**: `site/src/layouts/Base.astro`, `site/src/components/`
- Astro i18n com `locales: ['pt','en']`, `defaultLocale: 'pt'`, `prefixDefaultLocale: false`. O `lang` e o `hreflang` publicados são `pt-BR` e `en`.
- `sitemap.xml` é um endpoint próprio (`pages/sitemap.xml.ts`) com as duas URLs e os alternates; `x-default` vai só no `head`. O `@astrojs/sitemap` foi descartado porque escreve `sitemap-index.xml` e `sitemap-0.xml`, e o WEBNF-08 pede `sitemap.xml`. `robots.txt` também é um endpoint, porque usa a URL configurada.
- Seções com ids iguais nos idiomas: `how`, `security`, `download`, `faq`. A navegação quebra linha a 360 px, sem menu em JavaScript.

### Imagens
- `getImage()` gera AVIF e WebP das duas capturas; um `<picture>` com `media="(prefers-color-scheme: …)"` escolhe tema e formato. A caixa tem dimensões fixas e aceita a demonstração informada em `product.json`.
- OG em PNG 1200×630 por idioma, versionado em `public/`.

### Aprimoramento
- **Location**: `site/src/scripts/enhance.ts`
- Botão `Copiar` nasce com `hidden` e o script o revela. Sem `navigator.clipboard` ou com erro, seleciona o texto com `Range`.
- Dica: chave `sentinel.lang` no `localStorage`, gravada na primeira visita e ao usar o seletor. Todo acesso fica em `try`.

### Publicação
- **Location**: `.github/workflows/site.yml`
- Gatilhos: `pull_request` (main, sem filtro de caminho), `push` (main; `site/**`, `.github/workflows/site.yml`), `release: published`, `workflow_dispatch`.
- Em PR que não toca `site/**` nem o `site.yml`, o `changes` pula o `build`: a API de releases não é chamada e o `site-gate` fica verde.
- Jobs: `changes` → `build` (check, build, unit, e2e, orçamento) → `deploy`; `site-gate` roda sempre e falha se `build` falhar; `redispatch` só no evento `release`.
- `deploy` exige `github.ref == 'refs/heads/main'`, evento diferente de `pull_request` e `vars.SITE_PUBLISH == 'true'`; permissões `pages: write` e `id-token: write` só nele, ambiente `github-pages`, concorrência `pages` sem cancelar.
- `release.yml` ganha o job `site`, com `needs: publish`, só `permissions: actions: write` (sem `contents: write`), sem checkout, com `env: GH_TOKEN: ${{ github.token }}`, que roda `gh workflow run site.yml --repo "$GITHUB_REPOSITORY" --ref main`. O `redispatch` do `site.yml` usa o mesmo comando, permissão e `env`. A documentação do GitHub confirma que eventos criados com `GITHUB_TOKEN` não disparam workflows, exceto `workflow_dispatch` e `repository_dispatch`. O evento `release` (release feita à mão) também só redispara, porque rodar na tag construiria o `site/` antigo.

### Liberação da primeira publicação
Duas travas, as duas do dono: ligar o Pages (fonte "GitHub Actions") e criar `SITE_PUBLISH=true`. Hoje o repositório não tem Pages.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| API de release falha no build | Build falha | O site anterior continua; um PR que toca o site fica vermelho até rodar de novo |
| Chave de texto faltando | Build falha | Nada é publicado |
| Deploy falha | Job vermelho; rodar de novo à mão | O site anterior continua |
| Dispatch do `release.yml` falha | A release fica publicada; disparar o `site.yml` à mão | Versão antiga até o disparo |
| Clipboard negado | Seleciona o texto | O visitante copia à mão |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| `robots.txt` em `/sentinel/` não é lido por buscadores, que só leem a raiz do host | GitHub Pages de projeto | O sitemap não é descoberto por ele | Gerar mesmo assim (vale com domínio próprio); o dono pode enviar o sitemap no buscador |
| Check obrigatório com filtro de caminho trava PR que não toca o site | `site.yml` | Merge preso | Sem filtro no `pull_request`; `site-gate` sempre responde |
| `main` sem proteção de branch | Configuração do repositório | "Bloquear o merge" depende de o dono exigir `site-gate` | Passo do dono na T14 |
| Texto fica velho depois da 0.5.0 | `site/src/i18n/` | A página omite o que já existe | Revisar a copy em cada release; `claims.md` é o roteiro |
| Script principal vem da `main`, o tarball da release | `install-release.sh` | Um erro na `main` afeta quem instala | Já é o comportamento do README; fora desta feature |
| Capturas com nomes de sessão de exemplo do código | `widget/src/capture.rs:191-197` | Nomes já públicos no repositório aparecem na página | O dono confere na revisão da imagem |
| Lighthouse varia entre execuções | CI | Falha intermitente | 3 execuções, mediana |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Versões | Astro 7, Node 22.23.4 ou mais novo | Atuais no npm em 2026-12-24; o lockfile fixa. O sitemap não usa integração (ver Página e head) |
| Testes | `node:test`, Playwright com `@axe-core/playwright`, `@lhci/cli` | Só dependências de desenvolvimento; nada vai para o navegador |
| Fonte | A do sistema | Atende o limite sem arquivo de fonte |
| Orçamento | Lighthouse `resource-summary` para o total; teste próprio para o JS, que também conta o inline | O Lighthouse soma script inline no documento |
| Aviso de privacidade | O GitHub Pages registra IPs no servidor; a página não acrescenta coleta | A promessa é sobre cookies e scripts da página |
