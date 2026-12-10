# Instalador de produção Specification

**Approved**: 2026-12-07 - user: "Aprovada pelo Tech Lead em 2026-12-07, com as decisões de produto do dono (Q1 B, Q2 A, Q3 A, Q4/Q5 A, Q6 A)"

## Problem Statement

Instalar o Sentinel exige `git clone`, Docker e rodar um script do checkout. Quem só quer usar, inclusive o dono numa máquina nova, precisa montar um ambiente de desenvolvimento. Falta um release com binários prontos e um comando que os baixe, confira e instale.

## Goals

- [ ] Um comando instala daemon, hooks, CLI e widget numa máquina x86_64 sem Docker e sem Rust, em menos de 1 minuto.
- [ ] Uma tag de versão gera, no CI e na mesma imagem do desenvolvimento, os binários e o SHA-256 de um GitHub Release.
- [ ] `sentinel uninstall` remove os dois binários e mantém a garantia de RNF-08 do MVP.
- [ ] `./install.sh` (Docker + clone) continua funcionando.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| aarch64 | Decisão do coordenador: só x86_64 neste ciclo |
| `.deb`, `.rpm`, Flatpak, AUR | Não objetivo do PRD |
| Atualização automática | INST-07 do PRD: sem atualização silenciosa |
| Instalar GTK/libadwaita pelo script, `sudo` | Instalação só no `$HOME`, como hoje |
| Assinatura GPG/Sigstore e attestations | O PRD pede SHA-256; o checksum protege contra download corrompido, não contra um release adulterado |
| Build bit a bit reprodutível | "Reprodutível" aqui é: mesma `dev/Dockerfile` e `Cargo.lock` (`--locked`) |
| Domínio próprio para o script | Questão do PRD que só importa com distribuição a terceiros |
| Mudanças em `widget/` e `dev/perf/` | Outros devs trabalham nelas |
| Apagar `~/.config/sentinel` e `~/.local/state/sentinel` no uninstall | Q6: ficam |
| Reescrever o histórico do git | Só com decisão do dono, a partir do relatório da varredura |
| Tornar o repositório público, criar tag, publicar release | Ações do dono |

---

## Assumptions & Open Questions

Linhas marcadas `Q` são decisões de produto, respondidas pelo dono em 2026-12-07.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Q1: distribuição | O repositório vira público; o script baixa anonimamente, sem token | Dono, 2026-12-07: opção B | y |
| Q2: host sem GTK 4.8 / libadwaita 1.2 | Instala daemon, hooks e CLI sem o widget, avisa o que falta, sai 0 | Dono, 2026-12-07: opção A | y |
| Quem decide se o widget entra | O teste de carga (`ldd -r`), não o número de versão. 4.8 / 1.2 é o mínimo suportado e o que o aviso cita; em 2026-12-09 o binário também carregou e desenhou em ubuntu:22.04 (GTK 4.6, libadwaita 1.1) num X virtual, e lá ele é instalado | Medido; corrige a suposição anterior de que o 22.04 ficaria sem widget | n |
| Q3: quando o widget abre | Na hora; reinicia numa atualização; o uninstall fecha. Sem `DISPLAY` nem `WAYLAND_DISPLAY`, não abre e avisa que sobe no próximo login | Dono, 2026-12-07: opção A | y |
| Q4: versão instalada e última | Subcomando `sentinel version`; `status` continua sem rede; consulta anônima à API de releases, timeout curto, falha de rede não é erro | Dono, 2026-12-07: opção A | y |
| Q5: INST-07 neste ciclo | Entra, na última fase, sem atualização automática | Dono, 2026-12-07: opção A | y |
| Q6: configuração e histórico no uninstall | Ficam | Dono, 2026-12-07: opção A | y |
| Arquitetura | Só x86_64 | Decisão do coordenador (task_1893e1f9bf80) | y |
| Libc do `sentinel` | Estático, `x86_64-unknown-linux-musl` | Decisão do coordenador; medido em 2026-12-07: compila com `musl-tools`, roda em ubuntu:22.04, ubuntu:24.04 e debian:12 | y |
| Libc do `sentinel-widget` | Dinâmico contra o GTK do host; piso glibc 2.34, GTK 4.8, libadwaita 1.2 | Decisão do coordenador; piso medido no build bookworm e nas features `v4_8` e `v1_2` | y |
| Imagem de build | `dev/Dockerfile` serve a dev e release | Decisão do coordenador; ganha o alvo musl e `dev/cargo` troca a tag da imagem para forçar o rebuild | y |
| Script | `install-release.sh` na raiz, POSIX `sh`; `install.sh` não muda | Decisão do coordenador; nome distinto do instalador de desenvolvimento | y |
| Teste de aceitação | Containers ubuntu:24.04 e debian:12 contra um release servido localmente | Decisão do coordenador; não exige tag nem publicação | y |
| Ferramenta de download | `curl`, ou `wget` quando não há `curl` | As imagens limpas não têm nenhum dos dois e o Ubuntu desktop traz `wget` e não `curl` | n |
| Sem confirmação interativa | O script imprime a URL do release, os arquivos e os checksums e segue | Confirmado pelo coordenador em 2026-12-07: sem prompt, desde que imprima isso antes de baixar (INST-06) | y |
| Quem copia o widget | `sentinel install` copia `sentinel-widget` quando ele está ao lado do binário executado | Confirmado pelo coordenador em 2026-12-07. Hoje nada coloca o widget em `~/.local/bin`; o PRD supunha que `install` não mudaria | y |
| systemd no teste de aceitação | O container não tem `systemd --user`; o teste sobe `sentinel daemon` à mão. O serviço real é conferido num walk manual | Confirmado pelo coordenador em 2026-12-07 | y |
| Autostart real | Um walk na sessão gráfica do dono, avisado antes | Instrução do coordenador | y |
| Versão | A tag `vX.Y.Z` precisa ser igual à `version` dos dois `Cargo.toml`; primeira: `v0.1.0` | Confirmado pelo coordenador em 2026-12-07 | y |
| Widget no `./install.sh` | O instalador de desenvolvimento compila e instala o widget; `default-members` no `Cargo.toml` raiz faz `dev/cargo build --release` gerar os dois binários, sem mudar `install.sh` nem seus testes | Confirmado pelo coordenador em 2026-12-07 (os dois caminhos iguais); o `default-members` é o meio, porque o teste existente fixa os argumentos `build --release` | y |
| Licença | Apache-2.0: `LICENSE` com o texto oficial, `license = "Apache-2.0"` nos dois `Cargo.toml`, uma linha no README; sem cabeçalho nos arquivos de código | Dono, 2026-12-07; a linha em `widget/Cargo.toml` foi pedida pelo coordenador | y |
| `GITHUB_TOKEN` | Opcional, só para o limite de taxa da API em `sentinel version`. O script baixa pelas URLs `releases/…/download/…`, que não usam a API, então não lê o token | Coordenador, 2026-12-07: "opcional, só para limite de taxa da API" | n |
| Última versão no script | Lê `releases/latest/download/SHA256SUMS`; o nome do tarball na linha dá a versão | Dispensa API e parser de JSON em `sh` | n |
| Origem alternativa para teste | `SENTINEL_RELEASE_BASE` troca a base das URLs; a URL usada aparece na saída | Permite o teste de aceitação sem publicar release | n |
| Processo do widget a encerrar | `SIGTERM`, só do mesmo usuário. No install com widget novo, qualquer executável chamado `sentinel-widget`; no uninstall, só `~/.local/bin/sentinel-widget` | Coordenador, 2026-12-08: instância única e instalação de desenvolvimento rodando de `target/`. Isso inclui um widget aberto por `dev/perf/` | y |
| Publicação | Tornar o repositório público, criar tag e publicar release são ações do dono ou com OK dele | Instrução do coordenador | y |

**Open questions:** none - all resolved or logged above.

---

## User Stories

### P1: Uma tag gera um release verificável ⭐ MVP

**User Story**: Como dono do projeto, quero que marcar uma versão gere os binários e o checksum no CI para não compilar em cada máquina.

**Why P1**: Sem artefatos não há o que instalar.

**Acceptance Criteria**:

1. WHEN uma tag `vX.Y.Z` é enviada ao GitHub THEN o workflow SHALL compilar `sentinel` e `sentinel-widget` em release com `--locked`, dentro da imagem construída de `dev/Dockerfile` (PROD-01).
2. WHEN o build da tag termina THEN o GitHub Release `vX.Y.Z` SHALL conter `sentinel-vX.Y.Z-x86_64-linux.tar.gz`, com os dois binários, e `SHA256SUMS` com o hash desse arquivo (PROD-02).
3. The `sentinel` do release SHALL ser um executável estaticamente ligado (PROD-03).
4. The `sentinel-widget` do release SHALL exigir no máximo glibc 2.34, GTK 4.8 e libadwaita 1.2 (PROD-04).
5. IF a tag difere da `version` de `Cargo.toml` ou de `widget/Cargo.toml` THEN o workflow SHALL falhar sem publicar (PROD-05).
6. IF o teste de aceitação em container falha THEN o workflow SHALL terminar sem publicar o release (PROD-06).
7. WHEN um pull request é aberto contra `main` THEN o CI SHALL compilar o pacote e rodar testes, lint e o teste de aceitação sem publicar nada (PROD-07).

**Independent Test**: Num PR, o workflow produz o tarball e o `SHA256SUMS` como artefatos do job, e nenhum release aparece.

---

### P1: Um comando instala numa máquina limpa ⭐ MVP

**User Story**: Como pessoa sem Docker nem Rust, quero um comando que baixe, confira e instale.

**Why P1**: É o problema do PRD.

**Acceptance Criteria**:

1. WHEN `install-release.sh` roda numa máquina x86_64 THEN o script SHALL imprimir a versão, a URL do release, cada arquivo, o SHA-256 esperado de cada um e o destino antes de baixar o tarball (PROD-08).
2. WHEN os arquivos são baixados THEN o script SHALL comparar o SHA-256 do tarball com a linha dele em `SHA256SUMS` antes de extrair ou executar qualquer coisa do pacote (PROD-09).
3. IF o SHA-256 difere ou `SHA256SUMS` não tem a linha do tarball THEN o script SHALL sair com código diferente de 0, dizer qual conferência falhou e deixar `$HOME` inalterado (PROD-10).
4. WHEN o checksum confere THEN o script SHALL rodar `sentinel install` do pacote extraído, deixando `sentinel` em `~/.local/bin`, os hooks, a unit `systemd --user` e, quando o widget pode rodar, `sentinel-widget` em `~/.local/bin` e o autostart (PROD-11).
5. WHERE a variável `SENTINEL_VERSION` está definida o script SHALL instalar essa versão em vez da última (PROD-12).
6. IF a versão pedida não existe ou o download falha THEN o script SHALL sair com código diferente de 0, nomear a URL e deixar `$HOME` inalterado (PROD-13).
7. IF `uname -m` não é `x86_64` ou o sistema não é Linux THEN o script SHALL sair com código diferente de 0 antes de qualquer download, dizendo o que é suportado (PROD-14).
8. IF o host não tem `curl` nem `wget`, ou não tem `tar` ou `sha256sum` THEN o script SHALL sair com código diferente de 0 nomeando o programa que falta (PROD-15).
9. IF o script chega truncado ao `sh` THEN ele SHALL não executar nenhum passo da instalação (PROD-16).
10. WHEN o script termina, com sucesso ou erro, THEN ele SHALL remover os arquivos temporários que criou (PROD-17).
11. IF `sentinel install` sai com código diferente de 0 THEN o script SHALL sair com o mesmo código (PROD-18).
12. The script SHALL rodar com `/bin/sh` sem Docker, sem toolchain Rust, sem `git` e sem `sudo` (PROD-19).
13. WHEN o script roda de novo sobre uma instalação existente THEN ele SHALL substituir os binários e reiniciar o daemon, mantendo as regras "Sempre permitir", `config.json`, o token e `widget.json` (PROD-20).

**Independent Test**: Em ubuntu:24.04 e debian:12 limpos, rodar o script contra um release local e conferir os arquivos instalados e `sentinel status` com o daemon no ar.

---

### P1: Host sem as bibliotecas do widget ⭐ MVP

**User Story**: Como pessoa num desktop sem GTK novo o bastante, quero saber o que falta sem perder as notificações.

**Why P1**: O binário dinâmico do widget é o único ponto que depende do host.

**Acceptance Criteria**:

1. IF o `sentinel-widget` baixado não carrega no host (biblioteca ou símbolo ausente) THEN o instalador SHALL instalar daemon, hooks e CLI, não instalar o widget nem o autostart, e sair com código 0 (PROD-21).
2. IF o widget não carrega THEN o terminal SHALL mostrar as bibliotecas que faltam e as versões mínimas "GTK 4.8" e "libadwaita 1.2" (PROD-22).
3. IF o widget novo não carrega e já existe um `~/.local/bin/sentinel-widget` THEN o instalador SHALL removê-lo junto com o autostart, avisando (PROD-23).

**Independent Test**: Em debian:12 sem `libgtk-4-1`, o script sai 0, o aviso cita as duas versões e não existe `.desktop`.

---

### P1: Uninstall remove tudo o que o release instalou ⭐ MVP

**User Story**: Como usuário, quero desinstalar sem deixar sobras.

**Why P1**: INST-05 e RNF-03 do PRD.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel uninstall` THEN o instalador SHALL apagar `~/.local/bin/sentinel` e `~/.local/bin/sentinel-widget`, a unit, o autostart e os ícones, e devolver `~/.claude/settings.json` como em RNF-08 (PROD-24).
2. The instalador SHALL nunca apagar um binário `sentinel` ou `sentinel-widget` fora de `~/.local/bin` (PROD-25).
3. WHEN o install do release e depois o uninstall rodam num `$HOME` limpo THEN os únicos arquivos restantes SHALL estar em `~/.config/sentinel`, `~/.local/state/sentinel` ou ser backups `settings.json.sentinel-bak-*` (PROD-26).

**Independent Test**: No container, comparar a lista de arquivos de `$HOME` antes e depois.

---

### P1: O instalador de desenvolvimento continua ⭐ MVP

**User Story**: Como desenvolvedor, quero que `./install.sh` continue funcionando.

**Why P1**: INST-08 do PRD.

**Acceptance Criteria**:

1. The `./install.sh` SHALL manter os critérios INST-13 a INST-15 da `instalador-binario`, com os testes existentes de `tests/install_sh.rs` passando sem alteração (PROD-27).
2. WHEN `sentinel install` roda sem um `sentinel-widget` ao lado do binário executado e existe um `~/.local/bin/sentinel-widget` THEN o instalador SHALL manter o widget instalado e o autostart e avisar que o widget não foi atualizado (PROD-28).

3. WHEN `sentinel install` roda com um `sentinel-widget` ao lado do binário executado THEN o instalador SHALL copiá-lo para `~/.local/bin/sentinel-widget` com modo `0755` e criar o autostart (PROD-35).
4. WHEN `./install.sh` roda THEN ele SHALL compilar e instalar `sentinel` e `sentinel-widget` (PROD-36).
5. IF não há `sentinel-widget` ao lado do binário executado nem em `~/.local/bin` THEN `sentinel install` SHALL concluir sem o widget, avisar "widget não encontrado, autostart não criado" e sair com código 0 (PROD-37).

**Independent Test**: `cargo test` e um `./install.sh` sobre um `$HOME` com widget instalado.

---

### P2: Widget abre sem novo login

**User Story**: Como usuário, quero ver o widget assim que o comando termina.

**Why P2**: Sem isso o widget só aparece no próximo login.

**Acceptance Criteria**:

1. WHERE há sessão gráfica (`DISPLAY` ou `WAYLAND_DISPLAY` definida) o instalador SHALL iniciar o widget instalado, desligado do terminal (PROD-29).
2. WHEN `sentinel install` coloca um widget novo e há sessão gráfica THEN o instalador SHALL encerrar todo processo `sentinel-widget` do mesmo usuário, em qualquer caminho, e iniciar o novo, porque o widget é de instância única e uma instalação de desenvolvimento pode estar rodando (PROD-30).
3. WHEN o usuário roda `sentinel uninstall` com o widget aberto THEN o instalador SHALL encerrar o processo de `~/.local/bin/sentinel-widget` (PROD-31).

4. IF `DISPLAY` e `WAYLAND_DISPLAY` não estão definidas THEN o instalador SHALL não iniciar o widget e avisar que ele sobe no próximo login (PROD-40).

5. WHEN `sentinel install` não coloca um widget novo THEN o instalador SHALL não reiniciar um widget em execução e só abrir o instalado se nenhum estiver rodando e houver sessão gráfica (PROD-48).
6. IF encerrar ou iniciar o widget falha THEN `sentinel install` SHALL avisar e terminar com sucesso (PROD-49).

**Independent Test**: Walk na sessão gráfica do dono.

---

### P3: Saber se há versão nova

**User Story**: Como usuário, quero comparar a versão instalada com a última.

**Why P3**: INST-07 do PRD, prioridade Baixa.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel version` e o GitHub responde THEN o comando SHALL imprimir a versão instalada, a última publicada e, se diferirem, o comando de atualização (PROD-32).
2. IF a consulta falha ou passa de 5 segundos THEN `sentinel version` SHALL imprimir a versão instalada, dizer que não conseguiu consultar e sair com código 0 (PROD-33).
3. The Sentinel SHALL consultar o GitHub somente quando o usuário roda `sentinel version` ou o script de instalação (PROD-34).

4. WHERE `GITHUB_TOKEN` está definida `sentinel version` SHALL enviá-la no cabeçalho `Authorization` da consulta (PROD-38).
5. The Sentinel SHALL nunca escrever o valor de `GITHUB_TOKEN` na saída nem em log (PROD-39).

**Independent Test**: Contra um servidor local que responde uma versão maior, e outro que não responde.

---

### P1: O repositório pode virar público ⭐ MVP

**User Story**: Como dono, quero saber o que fica exposto antes de abrir o repositório.

**Why P1**: Q1: sem o repositório público o comando anônimo não baixa nada, e abrir expõe o histórico inteiro.

**Acceptance Criteria**:

1. WHEN a varredura de segredos roda THEN ela SHALL cobrir os commits de todas as branches locais e remotas e relatar cada achado com regra, arquivo e commit, sem o valor do segredo (PROD-41).
2. WHEN a revisão de dados pessoais roda sobre `.specs/` e `docs/` THEN o relatório SHALL listar cada ocorrência de caminho `/home/<usuário>`, endereço de e-mail e nome de máquina, com arquivo e linha (PROD-42).
3. WHEN a varredura roda THEN ela SHALL cobrir também título, corpo e comentários de todas as PRs e issues do GitHub, procurando os mesmos segredos e dados pessoais, e nomear a PR ou issue de cada achado (PROD-44).
4. WHEN a varredura roda THEN o relatório SHALL listar, sem julgar, os documentos que citam modelo de negócio, planos pagos, preço ou concorrentes (PROD-45).
5. IF o caminho do relatório fica dentro de um work tree git, mesmo num diretório ignorado, THEN a varredura SHALL sair com código diferente de 0 sem gravar nada, e sem argumento SHALL gravar num diretório temporário novo e dizer onde (PROD-46).
6. The relatório SHALL registrar o commit em que `.specs/` e `docs/` foram lidos e cada ref lida com seu commit (PROD-47).
7. The repositório SHALL conter `LICENSE` com o texto oficial da Apache-2.0, `license = "Apache-2.0"` nos dois `Cargo.toml` e uma linha no README (PROD-43).

**Independent Test**: Rodar a varredura numa cópia com um segredo falso commitado numa branch e conferir que ele aparece sem o valor.

---

## Edge Cases

- IF o tarball não contém `sentinel` THEN o script SHALL sair com código diferente de 0 sem alterar `$HOME` (PROD-10).
- IF a cópia de um dos binários para `~/.local/bin` falha THEN `sentinel install` SHALL sair com código diferente de 0 sem alterar settings, unit nem o binário anterior (PROD-11).
- WHEN `HOME` contém espaços THEN o script SHALL concluir a instalação (PROD-11).

**Dimensions sweep:** validação de entrada → PROD-12, PROD-14, PROD-15; falha parcial → PROD-10, PROD-13, PROD-16, PROD-18; idempotência → PROD-20, PROD-28; auth → PROD-38, PROD-39; concorrência (binário em uso) → INST-04 da `instalador-binario`, PROD-30; ciclo de vida → PROD-17, PROD-24 a PROD-26; observabilidade → PROD-08, PROD-22; dependência externa → PROD-13, PROD-33; transições de estado → N/A, não há máquina de estados nova.

---

## Requirement Traceability

| Requirement ID | PRD | Story | Status |
| -------------- | --- | ----- | ------ |
| PROD-01 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-02 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-03 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-04 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-05 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-06 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-07 | INST-01, RNF-02 | P1: release | Implementing |
| PROD-08 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-09 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-10 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-11 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-12 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-13 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-14 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-15 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-16 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-17 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-18 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-19 | INST-02/03/04/06, RNF-01/04/05 | P1: um comando | Implementing |
| PROD-20 | cenário 2 | P1: um comando | Implementing |
| PROD-21 | RNF-02, RNF-05 | P1: bibliotecas | Implementing |
| PROD-22 | RNF-02, RNF-05 | P1: bibliotecas | Implementing |
| PROD-23 | RNF-02, RNF-05 | P1: bibliotecas | Implementing |
| PROD-24 | INST-05, RNF-03 | P1: uninstall | Implementing |
| PROD-25 | INST-05, RNF-03 | P1: uninstall | Implementing |
| PROD-26 | INST-05, RNF-03 | P1: uninstall | Implementing |
| PROD-27 | INST-08 | P1: dev | Implementing |
| PROD-28 | INST-08 | P1: dev | Implementing |
| PROD-35 | INST-03, INST-08 | P1: dev | Implementing |
| PROD-36 | INST-08 | P1: dev | Implementing |
| PROD-37 | INST-08 | P1: dev | Implementing |
| PROD-38 | INST-07 | P3: versão | Implementing |
| PROD-39 | INST-07 | P3: versão | Implementing |
| PROD-40 | métrica < 1 minuto | P2: widget abre | Implementing |
| PROD-41 | Q1 | P1: público | Implementing |
| PROD-42 | Q1 | P1: público | Implementing |
| PROD-48 | métrica < 1 minuto | P2: widget abre | Implementing |
| PROD-49 | métrica < 1 minuto | P2: widget abre | Implementing |
| PROD-43 | Q1 | P1: público | Implementing |
| PROD-44 | Q1 | P1: público | Implementing |
| PROD-45 | Q1 | P1: público | Implementing |
| PROD-46 | Q1 | P1: público | Implementing |
| PROD-47 | Q1 | P1: público | Implementing |
| PROD-29 | métrica < 1 minuto | P2: widget abre | Implementing |
| PROD-30 | métrica < 1 minuto | P2: widget abre | Implementing |
| PROD-31 | métrica < 1 minuto | P2: widget abre | Implementing |
| PROD-32 | INST-07 | P3: versão | Implementing |
| PROD-33 | INST-07 | P3: versão | Implementing |
| PROD-34 | INST-07 | P3: versão | Implementing |

**Coverage:** 49 total, 0 mapped to tasks.

---

## Sources

- `docs/PRD Instalador de producao.md` (2026-11-29) - requisitos INST-01 a INST-08 e RNF-01 a RNF-05.
- Tarefa do coordenador task_1893e1f9bf80 (2026-12-07) - decisões técnicas marcadas `y`.
- Resposta do coordenador (2026-12-07) - confirmou as decisões técnicas, o widget no `./install.sh`, os checksums impressos antes do download e as regras do token.
- Respostas do dono (2026-12-07), passadas pelo coordenador - Q1 a Q6 e a licença Apache-2.0.
- `.specs/features/instalador-binario/spec.md` - install/uninstall que continuam valendo.
- `.specs/STATE.md` AD-005 (build no Docker), AD-011 (dois binários), AD-031 (widget instância única).
- Medições de 2026-12-07 em containers: `sentinel` glibc exige 2.34; `sentinel` musl é estático (precisa de `musl-tools` por causa do `ring`); `sentinel-widget` exige glibc 2.34 e 7 bibliotecas ausentes nas imagens limpas.

---

## Success Criteria

- [ ] Em ubuntu:24.04 e debian:12 sem Docker nem Rust, um comando instala em menos de 1 minuto.
- [ ] Depois de `sentinel uninstall`, o `~/.claude/settings.json` é igual ao de antes.
- [ ] Os testes existentes passam sem alteração.
