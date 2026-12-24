# Site do Sentinel Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/site-sentinel/design.md`
**Status**: Draft
**Approved**: 2026-12-24 - user: "Aprovo a spec e o Gmail"
**Build**: `test ! -d site || (cd site && npm ci && npm run check && npm run build)`
**Run unit**: `cd site && npm run test:unit`
**Run e2e**: `cd site && npm run test:e2e -- --reporter=list`

**Quem**: Dev Pleno, com review do Dev Sênior e QA. Nenhuma task publica o site; só a T15, com o OK do dono.

O `test:unit` usa `node --test --test-reporter=spec` e constrói o site com `SITE_RELEASE_FIXTURE` antes de ler `dist/`. O `test:e2e` serve o mesmo `dist/`.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: none - strong defaults applied; o repositório não tem projeto web, e as convenções de workflow vêm de `tests/workflows.rs`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras de build (paridade, release) | unit | Todos os ramos e erros | `site/tests/unit/*.test.mjs` | `npm run test:unit` |
| HTML gerado e workflows | unit | 1:1 com os critérios | `site/tests/unit/*.test.mjs` | `npm run test:unit` |
| Comportamento no navegador | e2e | Cada gesto, nos dois idiomas | `site/tests/e2e/*.spec.ts` | `npm run test:e2e` |
| Imagens, documentos, passos do dono | none | build gate | - | - |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks com testes unit | `cd site && npm run test:unit` |
| Full | Tasks com e2e | `cd site && npm run test:unit && npm run test:e2e` |
| Build | Fim de fase, imagens e documentos | Full + `npm run check && npm run build && npm run test:budget` (este a partir da T11) |

---

## Execution Plan

### Phase 1: Base e dados

```
T1 → T2 → T3
```

### Phase 2: Página

```
T1 → T4
T3 → T5
T4 → T5 → T6 → T7 → T8 → T9
```

### Phase 3: Gates e publicação

```
T9 → T10 → T11 → T12 → T13 → T14 → T15
```

---

## Task Breakdown

### T1: Projeto Astro

**What**: Criar o projeto em `site/`, com `package.json` próprio, i18n `pt`/`en` do Astro e URL e base configuráveis.
**Where**: `site/astro.config.mjs`
**Also touches**: `site/package.json`, `site/package-lock.json`, `site/tsconfig.json`, `.gitignore` da raiz (`site/node_modules`, `site/dist`, `site/.astro`)
**Depends on**: None
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-03, WEBNF-01, WEBNF-02

**Done when**:

- [x] `site/package.json` e `site/package-lock.json`; nenhum `package.json` na raiz nem membro novo no Cargo
- [x] i18n `pt`/`en`, `SITE_URL` e `SITE_BASE` com os padrões
- [x] Scripts `check`, `build`, `test:unit`; `/` e `/en/` mínimos
- [x] Testes dos checks C9, C10, C40 e C41

**Tests**: unit
**Gate**: quick
**Commit**: `chore(site): scaffold the Astro project`

---

### T2: Textos, fonte única e paridade

**What**: Levar os textos da spec para `pt.json`, `en.json` e o FAQ em Markdown, os comandos e URLs para `product.json`, e falhar o build sem paridade.
**Where**: `site/src/i18n/index.mjs`
**Also touches**: `pt.json`, `en.json`, `content/{pt,en}/faq.md`, `data/product.json`
**Depends on**: T1
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-05, WEB-13, WEBNF-03

**Done when**:

- [x] Contato do rodapé em `product.json`: `williansoares.dev@gmail.com` (confirmado pelo dono em 2026-12-24)
- [x] Textos da seção "Texto da página" da spec
- [x] O contato do WEB-13 é lido só de `product.json`
- [x] Testes dos checks C13 a C15
- [x] Testes dos checks C66 e C67

**Tests**: unit
**Gate**: quick
**Commit**: `feat(site): texts in two languages with a parity check`

---

### T3: Leitura da release

**What**: Ler `releases/latest` no build, validar tag, data e arquivos, e falhar em qualquer resposta inválida.
**Where**: `site/src/data/release.mjs`
**Also touches**: fixtures de teste
**Depends on**: T2
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-08

**Done when**:

- [x] `parseRelease` e `loadRelease` como no design.md; timeout de 10 s
- [x] Sem valor de reserva; fixture recusada em deploy
- [x] Testes dos checks C25, C26 e C28

**Tests**: unit
**Gate**: quick
**Commit**: `feat(site): read the latest release at build time`

---

### T4: Layout, tema e SEO

**What**: Criar o `head` de SEO, o skip link, os tokens dos dois temas, sitemap, `robots.txt` e favicon.
**Where**: `site/src/layouts/Base.astro`
**Also touches**: `styles/global.css`, `pages/robots.txt.ts`, sitemap, `favicon.svg`
**Depends on**: T1
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEBNF-05, WEBNF-08, WEBNF-09

**Done when**:

- [x] `x-default` e canonical saem da URL configurada, sem caminho escrito à mão
- [x] Tokens dos dois temas, fonte do sistema, foco visível, skip link, `prefers-reduced-motion`
- [x] Testes dos checks C55 a C59 e C63

**Tests**: unit
**Gate**: quick
**Commit**: `feat(site): layout, themes and search metadata`

---

### T5: Topo da página

**What**: Montar navegação, hero, problema, como funciona, sessões e segurança nos dois idiomas.
**Where**: `site/src/components/Hero.astro`
**Also touches**: `Nav`, `Problem`, `How`, `Sessions`, `Security`
**Depends on**: T3, T4
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-01, WEB-02, WEB-05, WEB-11, WEB-16

**Done when**:

- [x] Seções com os ids `how` e `security`; nenhum texto escrito nos componentes
- [x] Composição do protótipo v3, nos dois temas
- [x] Testes dos checks C5, C8, C11, C24 e C38

**Tests**: unit
**Gate**: quick
**Commit**: `feat(site): navigation, hero and product sections`

---

### T6: Download, FAQ e rodapé

**What**: Montar download (instalar, conferir, ler antes, requisitos, instalador, atualizar e desinstalar), FAQ e rodapé.
**Where**: `site/src/components/Download.astro`
**Also touches**: `Faq`, `Footer`
**Depends on**: T5
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-01, WEB-07, WEB-09, WEB-10, WEB-12, WEB-13, WEB-14, WEB-17, WEB-18

**Done when**:

- [x] Seções com os ids `download` e `faq`; "Prefere ler antes de rodar?" com `<details open>`
- [x] Testes dos checks C1, C16, C17, C21 a C23, C27, C42 a C46 e C64

**Tests**: unit
**Gate**: quick
**Commit**: `feat(site): download, FAQ and footer`

---

### T7: Imagens do widget e cartões

**What**: Capturar o widget da última release nos dois temas, gerar AVIF e WebP e os dois cartões PNG de compartilhamento.
**Where**: `site/src/components/WidgetShot.astro`
**Also touches**: `src/assets/widget-*.png`, `public/og-*.png`
**Depends on**: T6
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-15, WEBNF-04, WEBNF-08

**Done when**:

- [x] Binário: `sentinel-widget` extraído do tarball da última release, com o `SHA256SUMS` conferido
- [x] Captura em contêiner `sentinel-perf:noble` (`dev/perf/Dockerfile.noble`) com Xvfb e `GDK_SCALE=2`, sem a sessão gráfica do dono: `sentinel-widget --capture v3-expandido-escuro <arquivo>` e `v3-expandido-claro`
- [x] Capturas geradas com `--capture` a partir da tag da última release, sem tocar a tela do dono nem mudar o código
- [x] Testes dos checks C2 a C4, C53, C61 e C62

**Tests**: unit
**Gate**: quick
**Commit**: `feat(site): widget screenshots and share images`

---

### T8: Aprimoramentos

**What**: Escrever o script de copiar, dica de idioma e âncora, e a configuração do Playwright.
**Where**: `site/src/scripts/enhance.ts`
**Also touches**: `playwright.config.ts`, `test:e2e`
**Depends on**: T7
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-02, WEB-04, WEB-06, WEBNF-05

**Done when**:

- [x] Todo acesso ao `localStorage` em `try`; o botão `Copiar` nasce `hidden`
- [x] Testes dos checks C6, C7, C12, C18 a C20 e C65
- [x] Falha ao copiar anunciada por `aria-live`, com o comando selecionado (Tech Lead, 2026-12-24; C19)

**Tests**: e2e
**Gate**: full
**Commit**: `feat(site): copy button and language hint`

---

### T9: Acessibilidade, telas e privacidade

**What**: Cobrir axe, teclado, movimento reduzido, 360 px e pedidos de rede com testes no navegador.
**Where**: `site/tests/e2e/a11y.spec.ts`
**Also touches**: `responsive.spec.ts`, `privacy.spec.ts`
**Depends on**: T8
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEBNF-05, WEBNF-06, WEBNF-07

**Done when**:

- [x] A comparação do walk usa `.specs/features/site-sentinel/prototipo.html`
- [x] Testes dos checks C47 a C51 e C60
- [x] Walk a 1280 px e 360 px, dois temas, comparado ao protótipo
- [x] Alvo de toque de 24 px fora do texto corrido (Tech Lead, 2026-12-24; C70)

**Tests**: e2e
**Gate**: full
**Commit**: `test(site): accessibility, narrow screens and privacy`

---

### T10: Orçamento de desempenho

**What**: Configurar o Lighthouse CI e o teste de tamanho do JavaScript.
**Where**: `site/lighthouserc.json`
**Also touches**: `test:budget`, teste do JS
**Depends on**: T9
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEBNF-04

**Done when**:

- [x] Script `test:budget` em `site/package.json`
- [x] `/` e `/en/`, 3 execuções, 4 categorias em 0.95, total ≤ 102400 bytes
- [x] Teste do check C52 e prova do C54

**Tests**: unit
**Gate**: build
**Commit**: `test(site): performance budget`

---

### T11: Workflow do site

**What**: Criar o workflow com os jobs `changes`, `build`, `deploy`, `redispatch` e `site-gate`.
**Where**: `.github/workflows/site.yml`
**Also touches**: `site/tests/unit/workflows.test.mjs`
**Depends on**: T10
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEBNF-01, WEBNF-02, WEBNF-04

**Done when**:

- [x] PR que não toca o site pula o `build` e não chama a API de releases
- [x] Actions fixadas por SHA; permissões mínimas
- [x] Testes dos checks C29, C31, C33 a C37 e C39
- [x] `site.yml` verde no PR, sem publicar

**Tests**: unit
**Gate**: quick
**Commit**: `ci: build, check and deploy the site`

---

### T12: Republicar na release

**What**: Acrescentar ao `release.yml` o job `site` que redispara o workflow do site.
**Where**: `.github/workflows/release.yml`
**Also touches**: teste em `workflows.test.mjs`
**Depends on**: T11
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-08

**Done when**:

- [x] `needs: publish`, `actions: write` só, `GH_TOKEN` e `--repo "$GITHUB_REPOSITORY"`
- [x] O comentário do topo do `release.yml` passa a dizer que o `site.yml` publica o Pages, fora do PROD-06
- [x] Job novo depois do `publish`, só `actions: write`
- [x] `dev/cargo test` segue verde, com `tests/workflows.rs` sem mudança
- [x] Testes dos checks C30 e C32

**Tests**: unit
**Gate**: quick
**Commit**: `ci: republish the site after a release`

---

### T13: Revisão de afirmações

**What**: Registrar em `claims.md` a prova no código de cada afirmação da página.
**Where**: `.specs/features/site-sentinel/claims.md`
**Depends on**: T12
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEB-16

**Done when**:

- [x] Uma linha por frase: texto PT, texto EN, `arquivo:linha`, resultado
- [ ] Cada frase sobre o produto, PT e EN, com o arquivo e a linha do código que a sustenta
- [x] Instalação, `status`, `update --check` e `uninstall` rodados em contêiner Ubuntu 24.04
- [ ] OK do Tech Lead registrado; o dono revisa o inglês e a imagem

**Tests**: none
**Gate**: build
**Commit**: `docs(site): review every claim against the code`

---

### T14: Documentação da publicação

**What**: Descrever no README como rodar, publicar e desligar o site.
**Where**: `README.md`
**Depends on**: T13
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEBNF-01, WEBNF-02

**Done when**:

- [x] Inclui o comando local com `SITE_RELEASE_FIXTURE`
- [x] Como rodar o site, como publicar e como desligar
- [x] Passo do dono: exigir o check `site-gate` na `main`
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs: how the site is built and published`

---

### T15: GATE: primeiro deploy, só com o OK do dono

**What**: Publicar pela primeira vez, só com o OK do dono.
**Where**: `.specs/features/site-sentinel/deploy.md`
**Depends on**: T14
**Reuses**: ver Code Reuse Analysis do design.md
**Requirement**: WEBNF-01

**Done when**:

- [ ] **Parar e pedir o OK do dono.** Sem a frase dele registrada em `deploy.md`, nada desta task é feito
- [ ] Com o OK: ligar o Pages (GitHub Actions), criar `SITE_PUBLISH=true`, disparar `site.yml`
- [ ] Conferir `/`, `/en/`, a versão e o cartão de compartilhamento; registrar a URL
- [ ] Enquanto não houver domínio próprio, sem divulgação em massa
- [ ] Sem o OK, a feature termina com o Pages desligado e o PR de implementação mergeável

**Tests**: none
**Gate**: build
**Commit**: `docs(site): record the first public deploy`

---

## Checks

**C1** - Nove partes na ordem do WEB-01, iguais em PT e EN (WEB-01, Entender AC 1)
Proof: run unit | ✔ nine parts in order in both languages

**C2** - Hero com etiqueta, título, subtítulo, dois botões com destino, versão, licença e imagem (WEB-01, Entender AC 2)
Proof: run unit | ✔ hero has its parts and button targets

**C3** - Imagem real do widget com alternativo por idioma (WEB-15, Entender AC 3)
Proof: run unit | ✔ widget image has a localized alt

**C4** - Tema escuro mostra a captura escura e claro a clara (WEB-15, Entender AC 4)
Proof: run unit | ✔ picture picks the capture by color scheme

**C5** - Em `/en/` o estado vem com o original entre parênteses na primeira vez (WEB-05, Entender AC 5)
Proof: run unit | ✔ english state names carry the portuguese original once

**C6** - `/` é `pt-BR` e `/en/` é `en`, sob a base (WEB-03, Idiomas AC 1)
Proof: run e2e | ✓ each language has its own url and lang

**C7** - Sem redirecionamento pelo idioma do navegador (WEB-04, Idiomas AC 2)
Proof: run e2e | ✓ no redirect for an english browser

**C8** - Seletor em `nav` nomeado, com `hreflang`, `lang` e `aria-current` (WEB-02, Idiomas AC 3)
Proof: run unit | ✔ language switch is a labelled nav of plain links

**C9** - Base configurável em links, assets, canonical e sitemap (WEBNF-01, Publicação AC 8)
Proof: run unit | ✔ site base is applied everywhere

**C10** - `SITE_BASE=/` não gera barra dupla (WEBNF-01, Edge Cases)
Proof: run unit | ✔ root base has no double slash

**C11** - HTML num texto de idioma sai escapado (WEBNF-03, Edge Cases)
Proof: run unit | ✔ markup in a text is escaped

**C12** - A âncora atual segue para o outro idioma (WEB-02, Idiomas AC 4)
Proof: run e2e | ✓ language switch keeps the anchor

**C13** - Chave faltando ou sobrando falha o build citando a chave (WEBNF-03, Idiomas AC 8)
Proof: run unit | ✔ parity fails on a missing or extra key

**C14** - Valor vazio, marcador diferente ou Markdown de um idioma só falha (WEB-05, Idiomas AC 9)
Proof: run unit | ✔ parity fails on empty values, placeholders and blocks

**C15** - Comandos, arquivos e URLs só em `product.json` (WEBNF-03, Idiomas AC 10)
Proof: run unit | ✔ texts contain no command or url

**C16** - Comando principal é o `wget` do `install-release.sh` da `main`, igual nos idiomas (WEB-09, Instalar AC 1)
Proof: run unit | ✔ main install command is exact in both languages

**C17** - `curl -fsSL` e `SENTINEL_VERSION=<tag> sh` com a tag da release (WEB-09, Instalar AC 2)
Proof: run unit | ✔ curl and pinned version notes use the release tag

**C18** - `Copiar` grava o comando exato e anuncia "Copiado" (WEB-06, Instalar AC 3)
Proof: run e2e | ✓ copy writes the command and announces it

**C19** - Clipboard negado ou ausente seleciona o texto, não anuncia "Copiado" e anuncia a falha (WEB-06, Instalar AC 4)
Proof: run e2e | ✓ denied clipboard selects the command

**C20** - Sem JavaScript: comandos visíveis, nenhum botão `Copiar` (WEBNF-05, Instalar AC 5)
Proof: run e2e | ✓ without javascript commands show and copy is hidden

**C21** - "Ler antes" aberto, três passos e `sha256sum -c --ignore-missing SHA256SUMS` (WEB-07, Instalar AC 6)
Proof: run unit | ✔ read before running is open with manual check

**C22** - Requisitos do WEB-10, com 2.1.326 (WEB-10, Instalar AC 7)
Proof: run unit | ✔ requirements list the supported system

**C23** - O que o instalador faz e os quatro comandos `sentinel` (WEB-01, Instalar AC 8)
Proof: run unit | ✔ installer effects and sentinel commands are listed

**C24** - Aviso de checksum sem assinatura (WEB-11, Instalar AC 9)
Proof: run unit | ✔ checksum warning says there is no signature

**C25** - Versão, data e link do tarball vêm da release (WEB-08, Versão AC 1)
Proof: run unit | ✔ release gives tag date and tarball

**C26** - Cada resposta inválida da API falha com a causa (WEB-08, Versão AC 2)
Proof: run unit | ✔ bad release responses fail the build

**C27** - A versão e o link aparecem nas duas páginas (WEB-08, Versão AC 1)
Proof: run unit | ✔ both pages show the release version and link

**C28** - Fixture em build de deploy falha (WEB-08, Versão AC 4)
Proof: run unit | ✔ fixture is refused on a deploy build

**C29** - PR roda build e testes e não publica (WEBNF-02, Publicação AC 1)
Proof: run unit | ✔ pull requests build and never deploy

**C30** - Release publicada pelo `release.yml` dispara o `site.yml` na `main`, com `needs: publish`, `actions: write`, `GH_TOKEN` e `--repo` (WEB-08, Publicação AC 3)
Proof: run unit | ✔ release workflow dispatches the site on main

**C31** - Push na `main` em `site/**` e disparo manual constroem e publicam (WEBNF-02, Publicação AC 2)
Proof: run unit | ✔ main push and manual run deploy when allowed

**C32** - Release feita à mão redispara na `main` (WEB-08, Publicação AC 3)
Proof: run unit | ✔ a published release redispatches on main

**C33** - Sem `SITE_PUBLISH=true` o deploy é pulado (WEBNF-01, Publicação AC 4)
Proof: run unit | ✔ deploy needs SITE_PUBLISH

**C34** - Fora da `main` o deploy é pulado (WEBNF-02, Publicação AC 5)
Proof: run unit | ✔ deploy only from main

**C35** - Deploy depende do build: build vermelho não publica (WEB-08, Versão AC 3)
Proof: run unit | ✔ deploy depends on a green build

**C36** - `site-gate` responde em todo PR (WEBNF-04, Publicação AC 6)
Proof: run unit | ✔ site gate always reports

**C37** - Actions do `site.yml` fixadas por SHA e escrita só no deploy (WEBNF-02, Publicação AC 2)
Proof: run unit | ✔ site actions are pinned and least privileged

**C38** - As três frases confirmadas, palavra por palavra (WEB-16, Promessa AC 1)
Proof: run unit | ✔ confirmed security sentences are verbatim

**C39** - Rust e tarball não mudam com o site (WEBNF-02, Publicação AC 7)
Proof: run unit | ✔ package script and cargo workspace ignore the site

**C40** - `SITE_URL` padrão e base `/sentinel` (WEBNF-01, Publicação AC 8)
Proof: run unit | ✔ default url and base

**C41** - `pt` e `en` servidos de `site/dist` sem servidor de aplicação (WEBNF-02, Idiomas AC 1)
Proof: run unit | ✔ build is static with both pages

**C42** - Sem as frases proibidas (WEB-16, Promessa AC 2)
Proof: run unit | ✔ forbidden sentences are absent

**C43** - Sem promessa fora do produto (WEB-16, Promessa AC 3)
Proof: run unit | ✔ no unsupported promises

**C44** - Cursor e opencode só no FAQ, sem data (WEB-12, Promessa AC 4)
Proof: run unit | ✔ other agents appear only in the faq

**C45** - Nenhum logotipo de terceiro: as imagens são as da lista do site (WEB-17, Promessa AC 5)
Proof: run unit | ✔ only own images are shipped

**C46** - Rodapé com os links, contato e nota de marca (WEB-18, Promessa AC 6)
Proof: run unit | ✔ footer has links contact and trademark note

**C47** - Nenhum pedido a outra origem e nenhum cookie (WEBNF-07, Promessa AC 7)
Proof: run e2e | ✓ no third party request and no cookie

**C48** - axe sem violação nos dois idiomas e temas (WEBNF-05, Acessível AC 1)
Proof: run e2e | ✓ axe finds no violation

**C49** - O primeiro `Tab` é o skip link visível (WEBNF-05, Acessível AC 2)
Proof: run e2e | ✓ first tab is the skip link

**C50** - Foco visível em todo focável (WEBNF-05, Acessível AC 3)
Proof: run e2e | ✓ every focusable shows focus

**C51** - Movimento reduzido sem animação nem rolagem suave (WEBNF-05, Acessível AC 4)
Proof: run e2e | ✓ reduced motion has no animation

**C52** - JavaScript de cada página ≤ 5 KB (WEBNF-04, Leve AC 2)
Proof: run unit | ✔ javascript stays within 5 kb

**C53** - Imagens AVIF e WebP com `width` e `height` (WEBNF-04, Leve AC 4)
Proof: run unit | ✔ images are avif and webp with dimensions

**C54** - Lighthouse ≥ 95 nas 4 categorias e ≤ 100 KB, nas duas páginas (WEBNF-04, Leve AC 1 e AC 5)
Proof: `cd site && npm run test:budget`

**C55** - `title` e `description` por idioma, com o título do PRD (WEBNF-08, Achável AC 1)
Proof: run unit | ✔ title and description per language

**C56** - Canonical e os três `hreflang` (WEBNF-08, Achável AC 2)
Proof: run unit | ✔ canonical and hreflang

**C57** - Open Graph e Twitter por idioma (WEBNF-08, Achável AC 3)
Proof: run unit | ✔ social card per language

**C58** - Sitemap com alternates e `robots.txt` apontando para ele (WEBNF-08, Achável AC 4)
Proof: run unit | ✔ sitemap and robots

**C59** - JSON-LD com `inLanguage`, Linux, preço 0 e versão (WEBNF-08, Achável AC 5)
Proof: run unit | ✔ software application data

**C60** - Sem rolagem horizontal a 360 px (WEBNF-06, Acessível AC 5)
Proof: run e2e | ✓ no horizontal scroll at 360 px

**C61** - Sem demonstração, imagem estática na caixa fixa (WEBNF-04, GIF AC 1)
Proof: run unit | ✔ static image fills the demo box

**C62** - Há WebP de alternativa ao AVIF (WEBNF-04, Edge Cases)
Proof: run unit | ✔ webp fallback follows avif

**C63** - Nenhuma fonte web (WEBNF-04, Leve AC 3)
Proof: run unit | ✔ no web font is loaded

**C64** - O FAQ tem as cinco perguntas do PRD nos dois idiomas (WEB-05, Entender AC 1)
Proof: run unit | ✔ faq has the five questions

**C65** - A dica aparece só na primeira visita sem `pt*`, e nunca com `localStorage` bloqueado, escolha gravada ou navegador `pt` (WEB-04, Idiomas AC 5 a AC 7)
Proof: run e2e | ✓ language hint only on a first non portuguese visit

**C66** - FAQ com pergunta a mais, a menos ou marcador de um idioma só falha o build (WEB-05, Idiomas AC 11)
Proof: run unit | ✔ faq parity fails on a question or a placeholder of one language only

**C67** - Marcador que a fonte única não fornece falha o build, mesmo igual nos dois idiomas (WEBNF-03, Idiomas AC 12)
Proof: run unit | ✔ a placeholder missing from product.json fails even in both languages

**C68** - A captura sai por script do pacote de uma release, nunca de um build local (WEB-15, Entender AC 6)
Proof: run unit | ✔ capture script reads a release, not the local build

**C69** - Pacote que não confere com o `SHA256SUMS` é recusado (WEB-15, Entender AC 6)
Proof: run unit | ✔ capture takes only a checked release package

**C70** - Links fora de texto corrido, botões e `summary` têm pelo menos 24×24 px (WEBNF-05, Acessível AC 6)
Proof: run e2e | ✓ targets are at least 24 px

**C71** - O build publicado define `SITE_DEPLOY=1` e não recebe a fixture (WEB-08, Versão AC 4)
Proof: run unit | ✔ the published build refuses the test fixture

---

## Handoff

**Settled mid-build:**

- FAQ com Cursor e opencode fica como está (Tech Lead, 2026-12-24): "em desenvolvimento" é verdade e não promete nada; sem data, versão ou instrução de instalação em nenhuma parte do site.
- T11 (Dev Sênior, review do PR 104): o job de deploy define `SITE_DEPLOY=1`, com um teste que prove isso, porque a recusa da fixture depende dele.
- T11 a T13 (Dev Sênior): os workflows que constroem o site usam `setup-node`; a imagem de dev tem Node 18 e o site pede 22.23.4 ou mais novo.
- `npm audit` reavaliado na fase 3: 6 alertas (3 moderados, 3 altos), todos em dependências de build e teste (via Astro e, agora, o Lighthouse CI); `--omit=dev` limpo. O site publicado é estático e não leva nenhuma delas.
- Ícone (Tech Lead, 2026-12-24): fica a captura da v0.4.1, a última release, com o ícone que o usuário baixa. A página não mostra nada diferente do pacote. A captura sai de `npm run capture` a partir do tarball de uma release (comando, contêiner e corte em `site/README.md`) e é refeita quando a aparência do widget mudar (`RELEASING.md`).
- T15 (Dev Sênior): no GitHub Pages de projeto, o `robots.txt` em `/sentinel/` não vale, porque buscadores só leem a raiz do host. O sitemap não é descoberto por ele até haver domínio próprio; o dono pode enviá-lo no buscador.
- `Copiar` que falha seleciona o comando e anuncia a falha (Tech Lead, 2026-12-24). Substitui o silêncio registrado na fase 2.
- `--ignore-lock` no `astro preview` do Playwright é necessário: rodado por um agente, o Astro 7 se desprende em segundo plano e o teste não sobe. Na CI a flag é inócua.
- Para depois (Dev Sênior): `fill` recursa sem fim se um valor de `product.json` citar o próprio marcador; C26 sem caso de 403/429; `helpers.mjs` sem mensagem clara quando o `dist/` não é o da fixture.
- T13: o passo 2 do "Como funciona" não se sustenta no código e "no lugar onde ela está rodando" tem ressalva (`claims.md`, pendências). A copy é a aprovada na spec e não foi alterada; decidir antes do primeiro deploy.
**Walked:** fase 3 (2026-12-24), depois dos alvos de 24 px (`inline-flex` em nav, seletor, dica e rodapé), `/` e `/en/` a 1280 e 360 px, claro e escuro: nav, seletor, dica de idioma e rodapé alinhados, o e-mail na linha de "Contato:", sem rolagem horizontal.
- T11 e C54 confirmados no runner (PR 107, run 51674414806): Chrome encontrado, orçamento aprovado nas duas páginas, deploy pulado e Pages desligado.
**Dispatched:** none
**Walked:** fase 2 (2026-12-24), build servido por `astro preview`, `/` e `/en/` a 1280 e 360 px, claro e escuro, comparado ao `prototipo.html`: nove partes na ordem, seletor e dica de idioma, comandos com `Copiar`, "ler antes" aberto, FAQ fechado e rodapé com o contato. Diferenças previstas: captura real no lugar do widget em HTML e a caixa das três frases confirmadas. Corrigidos no walk: espaço antes do link do pacote, linha sob a navegação e brilho do hero. Os testes com pessoas dos Goals não foram feitos.
