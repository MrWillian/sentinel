# Site do Sentinel (página bilíngue) Specification

**Status**: Aprovada pelo dono em 2026-12-24
**Approved**: 2026-12-24 - user: "Aprovo a spec e o Gmail"
**Textos da 0.5.0**: em 2027-01-01 o Tech Lead conferiu os textos do PM contra o código da `v0.5.0`; o dono lê o texto final antes do primeiro deploy
**Entrega**: independente das releases do produto; o primeiro deploy público depende do OK do dono

## Problem Statement

O Sentinel só se descobre e se instala pelo README do GitHub, em inglês, com a instalação no meio de outras seções. Quem chega por indicação ou rede social não vê o que o produto faz, não sabe se é seguro rodar o instalador e não tem um caminho curto até o primeiro uso. O PRD "Pagina web do Sentinel" (24/12, protótipo v3 aprovado pelo dono) pede uma página pública, em português e inglês, que apresenta o produto, explica de forma verificável a segurança e leva ao download com um comando.

## Goals

- [ ] Em 10 segundos, quem abre o topo diz o que o Sentinel faz (teste com 5 pessoas).
- [ ] O visitante chega ao comando de instalação em até 2 cliques ou 1 rolagem (teste com 3 pessoas).
- [ ] O visitante vê o que o instalador faz antes de rodar.
- [ ] Nenhuma frase da página promete o que o produto não cumpre hoje.
- [ ] A versão mostrada é sempre a da release mais recente, sem edição manual.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Conta, blog, documentação completa, área de usuário | PRD, escopo de uma página |
| Qualquer mudança no build Rust ou no conteúdo do tarball | Decisão do Tech Lead; o site vive em `site/` |
| Prometer aprovação no Cursor, opencode v1, aarch64, pacotes de distro, assinatura ou atualização automática | A `v0.5.0` só observa o Cursor CLI e não suporta o opencode v1; o resto não existe |
| Logotipos de terceiros | WEB-17 |
| Seletor manual de tema claro/escuro | A página segue o tema do sistema |
| Interface do produto em inglês | Outra feature |
| Compra e configuração do domínio próprio | Vem antes do lançamento, fora desta feature; a base é configurável para a troca |
| Medição de visitas | Decisão do dono (24/12) |
| GIF de demonstração | Entra depois do lançamento; o espaço fica pronto |
| Documento de negócio dentro de `site/` | Repositório público |

---

## Assumptions & Open Questions

O dono aprovou a spec, com os defaults abaixo, em 2026-12-24.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Domínio próprio (PRD, pergunta 1) | Um domínio curto próprio antes do lançamento. Até lá, GitHub Pages em `mrwillian.github.io/sentinel/`, sem divulgação em massa; a base `/sentinel` é configurável para a troca | Decisão do dono | y - dono, 2026-12-24 |
| Medir visitas (PRD, pergunta 3) | Sem rastreamento nem medição de visitas | Decisão do dono | y - dono, 2026-12-24 |
| Quando publicar (PRD, pergunta 4) | Antes dos convites da validação de preço. O primeiro deploy continua só com o OK do dono: Pages desligado e job de deploy condicionado | Decisão do dono | y - dono, 2026-12-24 |
| GIF de demonstração (PRD, pergunta 5) | GIF no topo depois do lançamento; até lá, a imagem estática, num componente que aceita a troca | Decisão do dono | y - dono, 2026-12-24 |
| Idioma da raiz | Português (`pt-BR`) em `/`, inglês em `/en/`, sem redirecionar | Decisão do dono em 24/12 | y - dono, 2026-12-24 |
| Stack, hospedagem, i18n, desempenho, acessibilidade, privacidade | Como nesta spec | Decisões do Tech Lead alinhadas no PRD | y - Tech Lead |
| Tema claro | O protótipo só desenha o escuro; o claro usa a paleta clara do widget (AD-049) | AA nos dois temas é exigido, e a paleta já existe | y - dono, 2026-12-24 (aprovação da spec) |
| Imagem do widget no topo | Captura real do widget da última release (cena `v3-expandido`, escuro e claro), no lugar do widget desenhado em HTML no protótipo | WEB-15 | y - dono, 2026-12-24 (aprovação da spec) |
| Seletor `PT \| EN` e a seção atual | Os dois idiomas têm os mesmos ids de seção. Sem JS o link abre o topo do outro idioma; com JS ele leva a âncora junto | Um link estático não sabe onde o leitor está (WEB-02) | y - dono, 2026-12-24 (aprovação da spec) |
| Quando aparece "View in English" | Raiz, primeira visita, nenhum idioma do navegador começa com `pt` | Regra do Tech Lead; o PRD dizia "navegador em inglês", e esta também atende quem não lê português | y - dono, 2026-12-24 (aprovação da spec) |
| E-mail de contato | `williansoares.dev@gmail.com` no rodapé; pode virar um endereço do projeto quando houver domínio próprio | Confirmado pelo dono (WEB-13) | y - dono, 2026-12-24 |
| Data da release | Mostrada na seção Download, em UTC, no formato do idioma | WEB-08 pede versão, data e link | y - dono, 2026-12-24 (aprovação da spec) |
| Imagens de compartilhamento | PNG 1200×630, uma por idioma | Os leitores de Open Graph não garantem AVIF ou WebP | y - dono, 2026-12-24 (aprovação da spec) |
| Republicar a cada release | O `release.yml` dispara o `site.yml` por `workflow_dispatch` na `main` | Release criada com `GITHUB_TOKEN` não gera o evento `release` em outro workflow | y - dono, 2026-12-24 (aprovação da spec) |
| Copy depois da 0.5.0 | A página continua dizendo só Claude Code até um PR mudar os textos; a versão atualiza sozinha | A copy não muda sem revisão de afirmações | y - dono, 2026-12-24 (aprovação da spec) |
| Texto em inglês | O do PRD, com revisão do dono antes do primeiro deploy | PRD NF-03 | y - PRD |

**Open questions:** none - todas as linhas foram confirmadas.

---

## Requisitos do produto

Trazidos do PRD para a spec se ler sozinha. Os `NF-nn` aparecem como `WEBNF-nn`.

| ID | Requisito |
| -- | --------- |
| WEB-01 | A página tem, na mesma ordem em PT e EN: (1) navegação: marca, Como funciona, Segurança, Download, GitHub e seletor `PT \| EN`; (2) hero: etiqueta, frase principal, benefício, botões `Instalar no Linux` e `Ver no GitHub`, linha de versão e licença e a imagem do widget; (3) problema; (4) como funciona, em 3 passos; (5) o que você vê em cada sessão: os quatro estados e os recursos; (6) feito para rodar só na sua máquina: segurança e privacidade; (7) download para Linux: instalar, conferir, ler antes de rodar, requisitos, o que o instalador faz, atualizar e desinstalar; (8) perguntas frequentes; (9) rodapé: GitHub, licença, versões e changelog, contato e nota de marca. |
| WEB-02 | O visitante troca de idioma pelo seletor `PT \| EN` do topo. O seletor é um link comum para a mesma seção no outro idioma e funciona sem JavaScript. |
| WEB-03 | Cada idioma tem a sua URL própria: português na raiz (`/`) e inglês em `/en/`. O link compartilhado abre no idioma de quem compartilhou. Decisão do dono em 24/12, que inverte a decisão técnica anterior (inglês na raiz). |
| WEB-04 | Idioma padrão: **português do Brasil**, na raiz. Não há redirecionamento automático pelo idioma do navegador (atrapalha SEO e quem compartilha link). Um script opcional guarda a escolha do visitante no próprio navegador e, só na primeira visita à raiz com navegador em inglês, mostra uma dica discreta "View in English". Nunca redireciona. Nesta spec, a dica aparece quando nenhum idioma do navegador começa com `pt` (regra do Tech Lead, ver premissas). |
| WEB-05 | Os dois idiomas têm o mesmo conteúdo, com a mesma estrutura. Nenhum texto fica só em PT ou só em EN. Comandos, nomes de arquivos e de estados do produto não são traduzidos, mas os nomes dos estados mostrados no widget aparecem como estão na interface (ver glossário). |
| WEB-06 | O comando de instalação tem botão `Copiar`, que confirma a cópia e funciona também sem permissão do navegador (nesse caso, seleciona o texto). |
| WEB-07 | A seção "Prefere ler antes de rodar?" fica aberta por padrão, com os três passos (baixar, ler, rodar) e a instalação manual com `sha256sum -c --ignore-missing SHA256SUMS`. |
| WEB-08 | A versão atual, a data e o link do pacote vêm da release mais recente, lidos no momento da publicação da página, sem edição manual. A página é republicada quando uma release sai. Se a leitura falhar, a publicação falha e o site anterior continua no ar: a página nunca mostra uma versão errada ou vazia. |
| WEB-09 | O comando de instalação aponta para o script da `main` e a instalação de uma versão fixa usa `SENTINEL_VERSION=<versão> sh`. |
| WEB-10 | A seção de requisitos lista: Linux x86_64 com `systemctl --user`, sessão D-Bus e serviço de notificações; `wget` ou `curl`, `tar`, `gzip`, `sha256sum`; `gnome-terminal` (só para abrir uma sessão já fechada); widget com GTK 4.8 e libadwaita 1.2 (X11, ou Wayland via XWayland); Claude Code 2.1.326 ou mais novo, com opencode v2 e Cursor CLI opcionais; testado em Ubuntu 24.04 (completo) e Debian 12 (widget); Ubuntu 22.04 não é suportado; Fedora, Arch e KDE não foram testados. |
| WEB-11 | A seção de segurança diz com clareza que o checksum detecta arquivo corrompido, mas não prova quem publicou, porque ainda não há assinatura. |
| WEB-12 | Claude Code e opencode v2 aparecem como agentes em que se aprova e nega; o Cursor CLI, como só acompanhamento (mostra quando as sessões rodam e terminam, sem aprovar nem negar). Nomes só em texto, sem logotipo (WEB-17). |
| WEB-13 | O contato público no rodapé é `williansoares.dev@gmail.com`, publicado a pedido do dono, mais o link para as issues. Quando houver domínio próprio, pode virar um endereço do projeto. |
| WEB-14 | O rodapé traz a nota de marca: "Claude Code é marca da Anthropic. Os nomes dos demais agentes pertencem aos seus donos. O Sentinel é um projeto independente." (e o equivalente em inglês). |
| WEB-15 | A imagem do widget na página é uma captura real do produto (tema escuro e claro), com texto alternativo. |
| WEB-16 | A página não faz nenhuma das promessas da lista "O que a página não pode prometer", abaixo. |
| WEB-17 | A página não usa logotipos de Claude, Cursor, opencode nem de outra empresa. Os nomes aparecem só em texto e de modo factual. |
| WEB-18 | Os links do rodapé apontam para: repositório, arquivo de licença, página das versões (changelog) e as issues. |
| WEBNF-01 | Hospedagem no GitHub Pages, publicado por GitHub Actions, sem custo. Endereço inicial `mrwillian.github.io/sentinel/`; um domínio curto próprio entra antes do lançamento e, até lá, não há divulgação em massa. O primeiro deploy público só acontece com o OK do dono. |
| WEBNF-02 | Geração e publicação: site estático gerado com Astro, na pasta `site/` do repositório, fora do build do produto e do pacote da release. Publica ao entrar na `main` uma mudança em `site/`, ao sair uma release e por disparo manual. PRs só rodam o build e os testes |
| WEBNF-03 | Internacionalização: um arquivo de textos por idioma, com as mesmas chaves; blocos longos, como o FAQ, em Markdown por idioma. Comandos, nomes de arquivo e URLs vêm de uma fonte única compartilhada e não são traduzidos. O build falha se faltar ou sobrar chave em um idioma. Sem tradução automática em tempo de execução. O PM escreve o inglês, com revisão do dono |
| WEBNF-04 | Desempenho, medido na CI: página inicial com no máximo 100 KB transferidos (sem contar imagens abaixo da dobra) e 5 KB de JavaScript; fontes do sistema, ou uma só auto-hospedada se o PD exigir; imagens em AVIF ou WebP com dimensões fixas; Lighthouse 95 ou mais em Desempenho, Acessibilidade, Boas práticas e SEO nos dois idiomas |
| WEBNF-05 | Acessibilidade: WCAG 2.2 AA, nos temas claro e escuro; foco visível; link para pular ao conteúdo; seletor de idioma em `nav` com nome acessível, `lang` de destino em cada link e `aria-current` no atual; respeita `prefers-reduced-motion`; o botão `Copiar` é um aprimoramento (sem JavaScript o comando continua visível e selecionável) e anuncia "Copiado"; verificação automática com axe na CI e passeio de teclado no QA |
| WEBNF-06 | Responsividade: usável a partir de 360 px de largura |
| WEBNF-07 | Privacidade: sem cookies de rastreamento, sem scripts de terceiros que identifiquem o visitante, sem fontes carregadas de terceiros. A página cumpre o que o produto promete |
| WEBNF-08 | SEO e compartilhamento: `<html lang>` correto, `title`, `description`, URL canônica e `hreflang` `pt-BR`, `en` e `x-default` (a raiz); Open Graph e Twitter com a imagem do widget e a frase principal, por idioma; `sitemap.xml` com as duas URLs e `robots.txt`; dados estruturados `SoftwareApplication` (Linux, gratuito, versão atual). Títulos: PT "Sentinel: aprove as ações do seu agente de IA sem sair do que está fazendo"; EN "Sentinel: approve your AI agent's actions without leaving what you are doing". A descrição contém naturalmente: agente de IA, aprovar permissões, notificação, widget, Linux; em inglês, AI agent, permission approval, desktop notifications, Linux; Claude Code aparece no texto da página (textos do PM para a `v0.5.0`, 2027-01-01). |
| WEBNF-09 | Fontes e imagens com licença que permita uso, sem logos de terceiros |

**O que a página não pode prometer**

- Aprovar ou negar no Cursor, ou suporte ao opencode v1.
- Mac, Windows, distribuições não testadas, outros agentes.
- Qualquer oferta além de "gratuito e de código aberto (Apache-2.0)".
- Assinatura dos pacotes (ainda não existe).
- Parceria, apoio ou aprovação de qualquer empresa citada, e o uso de logotipos.
- Usuários, números de instalações, depoimentos ou prêmios.
- "Nada sai da sua máquina" e "fail-open". Usar só as frases de segurança confirmadas, na seção "Texto da página".

---

## User Stories

### P1: Entender o produto ⭐ MVP

**User Story**: Como visitante, quero entender em segundos o que o Sentinel faz e para quem é.

**Why P1**: É o primeiro problema do PRD.

**Acceptance Criteria**:

1. The página SHALL ter, nesta ordem e nos dois idiomas: navegação, hero, problema, como funciona, sessões, segurança, download, FAQ e rodapé (WEB-01).
2. The hero SHALL mostrar etiqueta, título, subtítulo, os botões `Instalar no Linux` (leva a `#download`) e `Ver no GitHub` (leva ao repositório), a linha de versão e licença e a imagem do widget (WEB-01).
3. The imagem do widget SHALL ser uma captura real do produto, com texto alternativo no idioma da página (WEB-15).
4. WHILE o tema do sistema é escuro a página SHALL mostrar a captura escura, e WHILE é claro a clara (WEB-15).
5. The página em `/en/` SHALL mostrar cada nome de estado em inglês seguido do original em português entre parênteses na primeira ocorrência (WEB-05).
6. The imagem do widget SHALL ser gerada por script a partir do tarball de uma release publicada, com o checksum conferido, e SHALL NOT vir de um build local (WEB-15; Tech Lead, 2026-12-24).

**Independent Test**: Abrir `/` e `/en/` a 1280 px e a 360 px e comparar a ordem das seções com o protótipo.

---

### P1: Dois idiomas ⭐ MVP

**User Story**: Como visitante, quero ler no meu idioma e mandar o link nele.

**Why P1**: WEB-02 a WEB-05.

**Acceptance Criteria**:

1. The site SHALL publicar português em `/` com `lang="pt-BR"` e inglês em `/en/` com `lang="en"`, relativos à base configurada (WEB-03).
2. The site SHALL NOT redirecionar pelo idioma do navegador (WEB-04).
3. The seletor SHALL ser um `nav` com nome acessível e links comuns, com `hreflang` e `lang` de destino e `aria-current` no idioma atual, que funciona sem JavaScript (WEB-02, WEBNF-05).
4. WHEN o visitante usa o seletor com JavaScript e a URL tem âncora THEN o destino SHALL ter a mesma âncora (WEB-02).
5. WHEN a raiz é aberta pela primeira vez e nenhum idioma do navegador começa com `pt` THEN a página SHALL mostrar o link "View in English" para `/en/`, sem redirecionar (WEB-04).
6. IF a escolha ou a primeira visita já está no `localStorage`, ou o navegador tem um idioma `pt*`, THEN a página SHALL NOT mostrar a dica (WEB-04).
7. IF o `localStorage` não está disponível THEN a página SHALL funcionar sem erro e sem a dica (WEB-04).
8. IF uma chave existe em `pt.json` e não em `en.json`, ou o contrário, THEN o build SHALL falhar citando a chave (WEBNF-03).
9. IF um valor de texto é vazio, ou os marcadores `{...}` de uma chave diferem entre os idiomas, ou um bloco Markdown existe em um idioma só THEN o build SHALL falhar citando o item (WEB-05, WEBNF-03).
10. The comandos, nomes de arquivo e URLs SHALL vir de `site/src/data/product.json` e SHALL NOT estar escritos nos arquivos de texto (WEBNF-03).
11. IF o FAQ de um idioma tem pergunta a mais ou a menos, ou uma pergunta tem marcador `{...}` que a correspondente não tem, THEN o build SHALL falhar citando o bloco (WEB-05; Tech Lead, 2026-12-24).
12. IF um texto usa um marcador que a fonte única não fornece, mesmo que os dois idiomas errem igual, THEN o build SHALL falhar citando o marcador (WEBNF-03; Tech Lead, 2026-12-24).

**Independent Test**: Com JavaScript desligado, ir de `/` a `/en/` e voltar; apagar uma chave de `en.json` e ver o build falhar.

---

### P1: Instalar com confiança ⭐ MVP

**User Story**: Como visitante no Linux, quero copiar o comando sabendo o que ele faz.

**Why P1**: WEB-06 a WEB-11.

**Acceptance Criteria**:

1. The seção Download SHALL mostrar como comando principal `wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh`, igual em PT e EN (WEB-09).
2. The seção Download SHALL dizer como usar `curl -fsSL` e como fixar a versão com `SENTINEL_VERSION=<versão> sh`, com a versão da release mais recente (WEB-09).
3. WHEN o visitante usa `Copiar` e o navegador permite THEN a área de transferência SHALL receber o comando exato e uma região `aria-live` SHALL anunciar "Copiado" ou "Copied", no idioma da página (WEB-06, WEBNF-05).
4. IF a área de transferência é negada ou não existe THEN a página SHALL selecionar o texto do comando, SHALL NOT anunciar "Copiado" e SHALL anunciar por `aria-live` "Não foi possível copiar; selecione o comando" (em inglês, "Could not copy; select the command"), de novo a cada clique (WEB-06, WEBNF-05; Tech Lead, 2026-12-24).
5. WHILE não há JavaScript a página SHALL mostrar os comandos visíveis e selecionáveis e SHALL NOT mostrar botão `Copiar` (WEBNF-05).
6. The bloco "Prefere ler antes de rodar?" SHALL vir aberto, com baixar, `less` e `sh`, e a conferência manual com `sha256sum -c --ignore-missing SHA256SUMS` (WEB-07).
7. The seção Download SHALL listar os requisitos do WEB-10: sistema, ferramentas, widget, agente (Claude Code 2.1.326 ou mais novo; opencode v2 e Cursor CLI opcionais) e distribuições testadas (WEB-10).
8. The seção Download SHALL dizer o que o instalador faz e mostrar `sentinel status`, `sentinel update --check`, `sentinel update` e `sentinel uninstall` (WEB-01).
9. The seção Segurança SHALL dizer que o checksum detecta arquivo corrompido e não prova quem publicou, porque não há assinatura (WEB-11).

**Independent Test**: Copiar o comando, rodá-lo num contêiner Ubuntu 24.04 limpo e conferir o que a página descreve.

---

### P1: Versão da release, sem edição manual ⭐ MVP

**User Story**: Como visitante, quero ver a versão atual e baixar o pacote dela.

**Why P1**: WEB-08.

**Acceptance Criteria**:

1. WHEN o site é construído THEN o build SHALL ler `releases/latest` do repositório com `GITHUB_TOKEN` e mostrar o número, a data e o link do tarball versionado `sentinel-<tag>-x86_64-linux.tar.gz` (WEB-08).
2. IF a API responde erro, passa de 10 s, devolve JSON inválido, tag fora de `vX.Y.Z`, sem data, ou sem o tarball ou o `SHA256SUMS` THEN o build SHALL falhar com a causa na mensagem (WEB-08).
3. IF o build falha THEN o workflow SHALL NOT rodar o deploy, e o site publicado continua o anterior (WEB-08).
4. IF um build de deploy recebe a variável de dado fictício de teste THEN o build SHALL falhar (WEB-08).

**Independent Test**: Rodar o build com a API apontada para um 500 e ver a falha.

---

### P1: Publicação pelo GitHub Pages ⭐ MVP

**User Story**: Como dono, quero que o site se publique sozinho, e só depois do meu primeiro OK.

**Why P1**: WEBNF-01 e WEBNF-02.

**Acceptance Criteria**:

1. WHEN um PR contra `main` muda `site/**` ou o `site.yml` THEN o workflow SHALL rodar build e testes e SHALL NOT publicar (WEBNF-02).
2. WHEN entra na `main` uma mudança em `site/**` ou no `site.yml`, ou há disparo manual na `main`, THEN o workflow SHALL construir e, com a publicação liberada, publicar com `deploy-pages` (WEBNF-02).
3. WHEN uma release é publicada, pelo `release.yml` ou à mão, THEN o `site.yml` SHALL ser disparado na `main` (WEB-08, WEBNF-02).
4. WHILE a variável `SITE_PUBLISH` do repositório não é `true` o job de deploy SHALL ser pulado e o resto do workflow SHALL passar (WEBNF-01).
5. IF o workflow roda fora da `main` THEN o job de deploy SHALL ser pulado (WEBNF-02).
6. The workflow SHALL reportar o check `site-gate` em todo PR, verde quando o PR não toca o site, para o dono poder exigi-lo no merge (WEBNF-04).
7. The site SHALL NOT entrar no build Rust nem no tarball da release (WEBNF-02).
8. WHERE `SITE_URL` e `SITE_BASE` são informados o build SHALL usá-los em todos os links, assets, canonical e sitemap, com `https://mrwillian.github.io` e `/sentinel` por padrão (WEBNF-01).

**Independent Test**: Abrir um PR que muda um texto: build e testes rodam, nada é publicado.

---

### P1: Promessa honesta e privacidade ⭐ MVP

**User Story**: Como dono, quero que a página só diga o que o produto faz e não vigie o visitante.

**Why P1**: WEB-16 e WEBNF-07.

**Acceptance Criteria**:

1. The seção Segurança SHALL trazer, palavra por palavra, as três frases confirmadas do PRD, em cada idioma (WEB-16).
2. The páginas SHALL NOT conter "nada sai da sua máquina", "nothing leaves your machine" nem "fail-open" (WEB-16).
3. The páginas SHALL NOT prometer Mac, Windows, aarch64, pacotes de distribuição, assinatura, atualização automática, outra oferta além de gratuito e código aberto, números de usuários ou apoio de empresa (WEB-16).
4. The páginas SHALL dizer que se aprova e nega com Claude Code e opencode v2 e que o Cursor CLI é só acompanhado, e SHALL citar Cursor e opencode só no FAQ e na seção Download (requisitos, o que o instalador faz e desinstalar) (WEB-12).
5. The páginas SHALL NOT ter logotipo de terceiro (WEB-17).
6. The rodapé SHALL ter repositório, licença, versões, issues, o contato do WEB-13 e a nota de marca do WEB-14 no idioma da página (WEB-13, WEB-14, WEB-18).
7. WHEN uma página é carregada THEN o navegador SHALL NOT fazer pedido a outra origem nem gravar cookie (WEBNF-07).

**Independent Test**: Carregar as duas páginas com a aba de rede aberta: só a própria origem, nenhum cookie.

---

### P1: Acessível nos dois temas ⭐ MVP

**User Story**: Como visitante que usa teclado, leitor de tela ou celular, quero usar a página inteira.

**Why P1**: WEBNF-05 e WEBNF-06.

**Acceptance Criteria**:

1. WHEN o axe roda em `/` e `/en/`, nos temas claro e escuro, THEN ele SHALL reportar zero violação WCAG 2.2 A e AA (WEBNF-05).
2. WHEN o visitante usa `Tab` no início da página THEN o primeiro foco SHALL ser o link de pular ao conteúdo, visível (WEBNF-05).
3. The elementos focáveis SHALL ter foco visível nos dois temas (WEBNF-05).
4. WHERE o sistema pede `prefers-reduced-motion` a página SHALL NOT animar nem rolar suavemente (WEBNF-05).
5. The página SHALL NOT ter rolagem horizontal do documento a 360 px de largura; um comando longo rola dentro do próprio bloco (WEBNF-06).
6. The links fora de texto corrido (navegação, seletor de idioma, rodapé), os botões e os `summary` SHALL ter área clicável de pelo menos 24×24 px; um link dentro de uma frase de parágrafo é isento (WEBNF-05, WCAG 2.2 AA 2.5.8; Tech Lead, 2026-12-24).

**Independent Test**: Percorrer a página só com o teclado nos dois temas e a 360 px.

---

### P1: Leve ⭐ MVP

**User Story**: Como visitante no celular, quero a página carregando rápido.

**Why P1**: WEBNF-04.

**Acceptance Criteria**:

1. The página inicial de cada idioma SHALL transferir no máximo 100 KB, sem contar imagens abaixo da dobra (WEBNF-04).
2. The JavaScript de cada página, externo ou inline, sem o JSON-LD, SHALL somar no máximo 5 KB (WEBNF-04).
3. The páginas SHALL NOT carregar fonte web (WEBNF-04, WEBNF-09).
4. The imagens da página SHALL ser AVIF com alternativa WebP, com `width` e `height` (WEBNF-04).
5. WHEN o Lighthouse roda na CI em `/` e `/en/` THEN Desempenho, Acessibilidade, Boas práticas e SEO SHALL ter 95 ou mais, e abaixo disso o `site-gate` SHALL falhar (WEBNF-04).

**Independent Test**: Rodar `npm run test:budget` em `site/`.

---

### P1: Achável e compartilhável ⭐ MVP

**User Story**: Como dono, quero que o link compartilhado mostre o idioma, o título e a imagem certos.

**Why P1**: WEBNF-08.

**Acceptance Criteria**:

1. The cada página SHALL ter `title` e `description` próprios do idioma, com o título sugerido no PRD (WEBNF-08).
2. The cada página SHALL ter canonical próprio e `hreflang` `pt-BR`, `en` e `x-default`, este apontando para a raiz (WEBNF-08).
3. The cada página SHALL ter Open Graph e Twitter Card com título, descrição, URL absoluta e imagem do idioma (WEBNF-08).
4. The site SHALL gerar sitemap com as duas URLs e seus alternates, e `robots.txt` que aponta para ele (WEBNF-08).
5. The cada página SHALL ter JSON-LD `SoftwareApplication` com `inLanguage`, Linux, preço 0 e a versão da release (WEBNF-08).

**Independent Test**: Colar as duas URLs num validador de cartão e de dados estruturados.

---

### P3: Espaço para o GIF

**User Story**: Como dono, quero pôr o GIF no topo depois, sem refazer o layout.

**Why P3**: O GIF entra depois do lançamento (decisão do dono, 24/12).

**Acceptance Criteria**:

1. WHERE `product.json` não informa uma demonstração o topo SHALL mostrar a imagem estática, na mesma caixa de dimensões fixas que a demonstração usaria (WEBNF-04).

**Independent Test**: O topo de hoje mostra a imagem estática.

---

## Edge Cases

- IF o navegador não suporta AVIF THEN a página SHALL mostrar o WebP (WEBNF-04).
- IF `SITE_BASE` é `/` THEN os links SHALL sair sem barra dupla (WEBNF-01).
- IF um texto de idioma traz HTML THEN a página SHALL mostrá-lo como texto, sem interpretar (WEBNF-03).

---

## Requirement Traceability

Os requisitos estão em "Requisitos do produto".

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| WEB-01 | Entender; Instalar | Tasks | Pending |
| WEB-02 | Idiomas | Tasks | Pending |
| WEB-03 | Idiomas | Tasks | Pending |
| WEB-04 | Idiomas | Tasks | Pending |
| WEB-05 | Entender; Idiomas | Tasks | Pending |
| WEB-06 | Instalar | Tasks | Pending |
| WEB-07 | Instalar | Tasks | Pending |
| WEB-08 | Versão; Publicação | Tasks | Pending |
| WEB-09 | Instalar | Tasks | Pending |
| WEB-10 | Instalar | Tasks | Pending |
| WEB-11 | Instalar | Tasks | Pending |
| WEB-12 | Promessa | Tasks | Pending |
| WEB-13 | Promessa | Tasks | Pending |
| WEB-14 | Promessa | Tasks | Pending |
| WEB-15 | Entender | Tasks | Pending |
| WEB-16 | Promessa | Tasks | Pending |
| WEB-17 | Promessa | Tasks | Pending |
| WEB-18 | Promessa | Tasks | Pending |
| WEBNF-01 | Publicação | Tasks | Pending |
| WEBNF-02 | Publicação | Tasks | Pending |
| WEBNF-03 | Idiomas | Tasks | Pending |
| WEBNF-04 | Leve; Publicação; GIF | Tasks | Pending |
| WEBNF-05 | Acessível; Idiomas; Instalar | Tasks | Pending |
| WEBNF-06 | Acessível | Tasks | Pending |
| WEBNF-07 | Promessa | Tasks | Pending |
| WEBNF-08 | Achável | Tasks | Pending |
| WEBNF-09 | Leve | Tasks | Pending |

---

## Differences from the source

O protótipo v3 é a referência visual. Confirmadas com a aprovação da spec.

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| Widget desenhado em HTML no topo | Captura real do widget, com o ícone da última release (o que o visitante baixa) | y - AD-069; ícone: Tech Lead, 2026-12-24 |
| Só o tema escuro | Escuro e claro, conforme o sistema | y - AD-069 |
| Seletor que troca o texto na mesma página | Links entre `/` e `/en/` | y - PRD WEB-02, WEB-03 |
| Selo "domínio a definir" no rodapé | Sem selo | y - AD-069 |
| Links `#` de GitHub, licença e versões | Links reais do repositório | y - PRD WEB-18 |

## Sources

- PRD "Pagina web do Sentinel" (24/12, fora do git) - origem dos requisitos e textos copiados nesta spec; nada nela depende de abri-lo
- [prototipo.html](prototipo.html) - protótipo v3 aprovado em 24/12, sem o e-mail e sem o selo de domínio; referência visual de composição, ordem e tema escuro
- `README.md`, `install-release.sh`, `src/installer/mod.rs` - comandos, comportamento e versão mínima do Claude Code

---

## Success Criteria

- [ ] `/` e `/en/` publicados depois do OK do dono, com a versão da última release.
- [ ] Os testes com pessoas dos Goals passam.
- [ ] Revisão de afirmações contra o código registrada em `claims.md`, com OK do Tech Lead e do dono.

---

## Texto da página (referência de conteúdo)

Os textos abaixo são a referência para os dois idiomas. O **português é a fonte** e segue o protótipo aprovado. O **inglês é a tradução**, com revisão do dono antes de publicar; o PD ajusta o comprimento no layout.

| Parte | Português | Inglês |
| --- | --- | --- |
| Etiqueta | Para agentes de IA no Linux | For AI agents on Linux |
| Título | Seu agente de IA pede permissão. Você responde sem sair do que está fazendo. | Your AI agent asks for permission. You answer without leaving what you are doing. |
| Subtítulo | Avisos na área de trabalho e um widget flutuante mostram o que cada sessão precisa. Você aprova ou nega com um clique. | Desktop notifications and a floating widget show what each session needs. You approve or deny with one click. |
| Botões | Instalar no Linux · Ver no GitHub | Install on Linux · View on GitHub |
| Linha de versão | `<versão>` · gratuito · código aberto (Apache-2.0) | `<version>` · free · open source (Apache-2.0) |
| Problema (título) | Você volta depois de cinco minutos e o agente esperava um "Sim" desde o início. | You come back after five minutes and the agent had been waiting for a "Yes" all along. |
| Problema (texto) | Quem deixa agentes rodando em segundo plano perde tempo olhando o terminal para saber quem terminou, quem fez uma pergunta e quem está bloqueado. O Sentinel junta tudo num lugar que fica visível. | If you leave agents running in the background, you waste time checking terminals to see who finished, who asked a question and who is blocked. Sentinel puts it all in one place that stays visible. |
| Como funciona (título) | Como funciona | How it works |
| Passo 1 | Instale com um comando. Sem sudo e sem conta. Tudo vai para a sua pasta pessoal. | Install with one command. No sudo, no account. Everything goes into your home folder. |
| Passo 2 | O agente pede permissão. O Sentinel avisa: no widget, ou por notificação quando o widget está fechado. | The agent asks for permission. Sentinel alerts you: in the widget, or by notification when the widget is closed. |
| Passo 3 | Você decide. Aprove, negue ou abra a sessão: no Orca, o Sentinel vai direto ao workspace; fora dele, tenta trazer o terminal para a frente. | You decide. Approve, deny, or open the session: in Orca, Sentinel goes straight to the workspace; elsewhere, it tries to bring the terminal to the front. |
| Sessões (título e abertura) | O que você vê em cada sessão. Quatro estados, sempre na mesma ordem de urgência. | What you see in each session. Four states, always in the same order of urgency. |
| Estados | Pede permissão · Esperando você · Rodando · Terminou | Asking permission · Waiting for you · Running · Finished |
| Recursos | Aprovar ou negar pela notificação ou pelo widget; comando longo só se aprova no widget, ou no terminal acima de 4.000 caracteres · Abrir a sessão com um clique · Widget sempre visível, que recolhe numa pílula · Atalhos: Enter aprova, Esc nega · Atualização com um comando: `sentinel update` · Tema claro e escuro do sistema | Approve or deny from the notification or the widget; long commands are approved only in the widget, or in the terminal above 4,000 characters · Open the session with one click · An always-visible widget that collapses into a pill · Shortcuts: Enter approves, Esc denies · Update with one command: `sentinel update` · System light and dark theme |
| Segurança (título) | Feito para rodar só na sua máquina | Built to run only on your machine |
| Segurança (itens) | Sem conta e sem nuvem · Só `sentinel version` e `sentinel update` usam a rede, e só quando você digita · Nunca atualiza sozinho · Instalação sem sudo: tudo na sua pasta pessoal · Checksum SHA-256 conferido antes de instalar · Código aberto (Apache-2.0), para você auditar · Desinstala removendo só o que instalou | No account, no cloud · Only `sentinel version` and `sentinel update` use the network, and only when you type them · It never updates itself · No sudo: everything in your home folder · SHA-256 checksum verified before installing · Open source (Apache-2.0), so you can audit it · Uninstall removes only what it installed |
| Segurança (frases confirmadas no código, 24/12; a terceira, 01/01/2027 na `v0.5.0`) | Sem telemetria. O Sentinel só acessa o GitHub quando você instala, consulta a versão ou atualiza. · O daemon só escuta em 127.0.0.1 (porta 7777, configurável) e exige um token local. · Se o Sentinel estiver parado, o agente funciona como sempre e segue as próprias regras de permissão; o Sentinel não aprova nada sozinho. | No telemetry. Sentinel only reaches GitHub when you install, check the version or update. · The daemon listens only on 127.0.0.1 (port 7777, configurable) and requires a local token. · If Sentinel is stopped, your agent works as usual and follows its own permission rules; Sentinel approves nothing on its own. |
| Segurança (aviso) | O checksum detecta arquivo corrompido, mas não prova quem publicou: ainda não há assinatura. Por isso o código e o instalador estão abertos para leitura. | The checksum detects a corrupted file, but it does not prove who published it: there is no signature yet. That is why the code and the installer are open to read. |
| Download (título e abertura) | Download para Linux. Um comando baixa, confere o hash, instala e abre o widget. Versão atual: `<versão>`. | Download for Linux. One command downloads, checks the hash, installs and opens the widget. Current version: `<version>`. |
| Passo 1 | 1. Instale | 1. Install |
| Nota do passo 1 | Sem `wget`? Use `curl -fsSL` no lugar de `wget -qO-`. Versão fixa: `SENTINEL_VERSION=<versão> sh`. | No `wget`? Use `curl -fsSL` instead of `wget -qO-`. Fixed version: `SENTINEL_VERSION=<version> sh`. |
| Passo 2 | 2. Confira. Com sessão gráfica o widget abre na hora. Sem ela, abre no próximo login. | 2. Check. With a graphical session the widget opens right away. Without one, it opens at your next login. |
| Ler antes | Prefere ler antes de rodar? Baixe o script, leia com `less` e rode com `sh`. Instalação manual: baixe o tarball e o `SHA256SUMS` na página da versão e rode `sha256sum -c --ignore-missing SHA256SUMS`. | Prefer to read it first? Download the script, read it with `less`, then run it with `sh`. Manual install: download the tarball and `SHA256SUMS` from the release page and run `sha256sum -c --ignore-missing SHA256SUMS`. |
| Requisitos (título) | Requisitos | Requirements |
| Requisitos (linhas) | Sistema · Ferramentas · Widget · Agente · Testado (conteúdo em WEB-10) | System · Tools · Widget · Agent · Tested (content in WEB-10) |
| O que o instalador faz | Binários em `~/.local/bin`; hooks do Claude Code em `~/.claude/settings.json` (com backup); se detectados, o plugin do opencode em `~/.config/opencode/plugins/sentinel.js` e as entradas do Cursor em `~/.cursor/hooks.json`; serviço de usuário habilitado; widget no autostart. | Binaries in `~/.local/bin`; Claude Code hooks in `~/.claude/settings.json` (with a backup); when detected, the opencode plugin in `~/.config/opencode/plugins/sentinel.js` and the Cursor entries in `~/.cursor/hooks.json`; user service enabled; widget in autostart. |
| Atualizar e desinstalar | Comandos `sentinel update --check`, `sentinel update` e `sentinel uninstall`. Desinstalar remove os hooks do Claude Code, o plugin do opencode, as entradas do Cursor, o serviço, o autostart, os ícones e os binários, e mantém suas configurações e os backups. | Commands `sentinel update --check`, `sentinel update` and `sentinel uninstall`. Uninstalling removes the Claude Code hooks, the opencode plugin, the Cursor entries, the service, autostart, icons and binaries, and keeps your settings and backups. |
| FAQ 1 | Funciona no Mac ou no Windows? Hoje só no Linux. | Does it work on Mac or Windows? Today, Linux only. |
| FAQ 2 | Com quais agentes funciona? Com o Claude Code e o opencode v2 você aprova e nega pelo Sentinel. Com o Cursor CLI, o Sentinel só acompanha as sessões: mostra quando rodam e terminam, mas não aprova nem nega. | Which agents does it work with? With Claude Code and opencode v2 you approve and deny from Sentinel. With the Cursor CLI, Sentinel only follows your sessions: it shows when they run and finish, but does not approve or deny. |
| FAQ do Abrir (depois da FAQ 2) | Como funciona o botão Abrir? No Orca, abre o workspace da sessão. Fora do Orca, no X11, traz o terminal para a frente, exceto em sessões dentro do tmux ou do GNU screen reanexado. No Wayland, o Sentinel não consegue trazer a janela para a frente. Se a sessão já fechou, abre um gnome-terminal com ela retomada. Com o opencode fora do Orca, mostra a pasta e o comando para retomar. | How does the Open button work? In Orca, it opens the session's workspace. Outside Orca, on X11, it brings the terminal to the front, except for sessions inside tmux or a reattached GNU screen. On Wayland, Sentinel cannot bring the window to the front. If the session already closed, it opens gnome-terminal with it resumed. With opencode outside Orca, it shows the folder and the command to resume. |
| FAQ 3 | Preciso de conta ou pago algo? Não. É gratuito e de código aberto. | Do I need an account or to pay? No. It is free and open source. |
| FAQ 4 | Funciona na minha distribuição? Testamos Ubuntu 24.04 e Debian 12. Outras podem funcionar, mas ainda não foram testadas. | Does it work on my distribution? We tested Ubuntu 24.04 and Debian 12. Others may work, but have not been tested. |
| FAQ 5 | Como desinstalo? Rode `sentinel uninstall`. Ele mantém as suas configurações e os backups. | How do I uninstall it? Run `sentinel uninstall`. It keeps your settings and backups. |
| Rodapé | GitHub · Licença Apache-2.0 · Versões e changelog · Contato: `<contato>` · issues do GitHub | GitHub · Apache-2.0 license · Releases and changelog · Contact: `<contato>` · GitHub issues |
| Nota de marca | Claude Code é marca da Anthropic. Os nomes dos demais agentes pertencem aos seus donos. O Sentinel é um projeto independente. | Claude Code is a trademark of Anthropic. The names of the other agents belong to their owners. Sentinel is an independent project. |

**Glossário (nomes dos estados).** No widget, os estados aparecem em português (`Pede permissão`, `Esperando você`, `Rodando`, `Terminou`). Na página em inglês (`/en/`), o nome em inglês acompanha o original entre parênteses na primeira vez, para quem comparar com a tela, até o produto ter interface em inglês.

O português é a fonte. Na implementação, `site/src/i18n/*.json` e os blocos Markdown passam a ser a fonte, e comandos e URLs saem de `product.json`.
