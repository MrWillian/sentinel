# sentinel update Specification

**Approved**: 2026-12-19 - user: "dono, 2026-12-19"

## Problem Statement

Hoje a única forma de atualizar o Sentinel é rodar de novo `wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh`. O comando é longo, não diz se já se está na versão mais nova, não deixa instalar uma versão antiga (voltar de uma release ruim) e obriga a lembrar a URL. `sentinel version` só informa; ele imprime o `wget` e para (PROD-32, PROD-33).

Confirmado no código em 2026-12-19:

- Não existe `update`: `src/main.rs` tem `Daemon`, `Hook`, `Install`, `Uninstall`, `Status` e `Version`. O README diz "Sentinel never updates itself".
- Os binários vão para `$HOME/.local/bin/sentinel` e `$HOME/.local/bin/sentinel-widget` (`Paths::bin_file`, `widget_file` em `src/installer/mod.rs`), sempre do usuário; não há `sudo` em lugar nenhum.
- O daemon é a unit de usuário `~/.config/systemd/user/sentinel.service` (`daemon-reload`, `enable`, `restart`). O widget sobe pelo atalho `~/.config/autostart/sentinel-widget.desktop` e, no install, é aberto na hora quando há `DISPLAY`/`WAYLAND_DISPLAY` (instância única).
- `install-release.sh` só baixa `SHA256SUMS` e o `.tar.gz`, confere o SHA-256, extrai e roda `sentinel install` do pacote. Todo o resto vive em `sentinel install`: troca dos binários por cópia temporária + `rename` com `.prev` para desfazer, settings do Claude com backup, token, unit, atalho e ícones, abertura do widget.
- `sentinel install` sempre reinicia o daemon (`restart` também sobe um parado) e abre o widget novo; o pedido do dono é reiniciar só o que já roda.

## Goals

- [ ] `sentinel update` leva `~/.local/bin` à última release com um comando curto, sem `sudo`.
- [ ] `sentinel update --version vX.Y.Z` instala qualquer release publicada, inclusive mais antiga.
- [ ] `sentinel update --check` diz se há versão nova e não muda nada na máquina.
- [ ] Nada é trocado antes de o SHA-256 conferir; a troca dos binários é por `rename`.
- [ ] Sem rede, versão inexistente, checksum errado e "já está na versão X" têm cada um uma mensagem própria.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Atualização automática (o Sentinel se atualizando sozinho) | Decisão do Tech Lead, AD-056: privacidade e rede; só roda quando o usuário digita o comando |
| Checagem de versão em segundo plano, aviso periódico, timer | Mesma decisão (AD-056); o Sentinel só fala com a rede em `sentinel version` e `sentinel update` (PROD-34) |
| Instalar de um arquivo local ou de outra URL pela linha de comando | Sem flag; o único desvio é a base das releases para testes (UPD-27) |
| Atualizar o `install-release.sh` ou o pacote da release | A release (AD-035) fica como está; a spec só a consome |
| Plataformas além de Linux x86_64 | O pacote só existe para elas (AD-035) |
| Instalação em outro destino ou com `sudo` | O destino é fixo em `~/.local/bin` (instalador-binario) |
| Opção `--no-hooks` (trocar só os binários) | Decisão 4 do dono: deixaria hooks e binário em versões diferentes |
| Mudar o que `sentinel install` faz | `update` o reutiliza como está |
| `.deb`, AUR, Flatpak | Fora do escopo do instalador |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Escopo dos três modos, `--version` com rollback, sem auto-update | Como o Tech Lead decidiu | Pedido do Tech Lead em 2026-12-19 | y |
| Reusar a lógica do instalador | Reusa o **contrato** do `install-release.sh` (nomes, `SHA256SUMS`, https) e o `sentinel install` do pacote; a baixada e a conferência são em Rust, não o script | Design: o script não distingue rede de versão inexistente, não deixa decidir o reinício, e executar código baixado sem checksum é o oposto do que o comando promete (design.md, Tech Decisions) | y (decidido no design; ver AD-056) |
| Lugar das releases | `https://github.com/MrWillian/sentinel/releases`, mesmos caminhos do script (`latest/download/SHA256SUMS`, `download/vX.Y.Z/...`); a "última" não usa a API do GitHub | Igual ao script; sem limite de 60 consultas/h nem `GITHUB_TOKEN` | n |
| Base alternativa para teste | `SENTINEL_RELEASE_BASE`, e `http://` só com `SENTINEL_INSECURE_TEST=1`; os mesmos nomes do script | O `dev/accept.sh` já sobe as releases locais assim; sem isso não há teste de ponta a ponta sem rede real | n |
| O que é "instalada" | A versão do binário que roda o comando (`CARGO_PKG_VERSION`), como em `sentinel version` | Rodado como `~/.local/bin/sentinel`, é a instalada; de um build de dev compara com esse binário e atualiza `~/.local/bin` (decisão 2) | y - decisão do dono, 2026-12-19 |
| Reinício | Daemon "rodando" = `systemctl --user is-active sentinel.service` ativo; widget "rodando" = processo `sentinel-widget` do usuário | Mesmos critérios que o instalador usa (`widget::any_running`) | n |
| Como o reinício condicional é obtido | O `sentinel install` do pacote roda inteiro (hooks, unit, atalho do versão pedida) e depois o `update` desfaz o que não estava rodando (para o daemon, fecha o widget aberto pelo instalador) | Funciona para qualquer tag, inclusive as antigas que não conhecem flag nenhuma | n |
| Sinais | O `update` instala um handler de SIGINT, SIGTERM e SIGHUP com `libc::sigaction` (já dependência) que só marca uma flag; o fluxo a lê entre os blocos e entre as etapas | Sem handler o processo morre sem `Drop` (a pasta sobra e a reconciliação não roda); `libc` evita dependência nova | n |
| Reinício e `enable` | Reconciliação só quando a unit já existia: foto de `is-active` e `is-enabled`; parada se não ativa, `disable` (sem `--now`) se não habilitada. Sem unit anterior é instalação nova e o instalador decide | O `install` do pacote sempre faz `enable`; sem isso o daemon parado de propósito subiria no próximo login | n |
| Tempo de espera | 10 s para conectar e 30 s sem receber dados, por pedido; os dois valores são campos de `Env` (`Timeouts`), reduzidos nos testes | O pacote tem ~15 MB; um prazo total fixo falharia em rede lenta | n |
| Sem confirmação interativa | `update` não pergunta nada, nem no rollback | Igual ao script; roda em terminal sem tty | y - decisão do dono, 2026-12-19 |
| Código de saída | `0` quando respondeu (inclusive "já está" e "há versão nova" no `--check`), `1` em erro, `2` em uso errado (clap); sem código próprio para "há versão nova" (decisão 1) | Convenção do `main.rs` (`finish`) | y - decisão do dono, 2026-12-19 |
| Idioma das mensagens | Português, no formato `sentinel update: <erro>` em stderr | Convenção de `main.rs` | y |

**Open questions:** none - as 4 perguntas de produto foram respondidas pelo dono em 2026-12-19 e estão em "Decisões do dono", no fim.

---

## User Stories

### P1: Atualizar para a última versão ⭐ MVP

**User Story**: Como dono, quero rodar `sentinel update` e ficar na última release, para não decorar a URL do instalador.

**Why P1**: É o pedido; sem ele as outras histórias não têm base.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel update` e a última release é mais nova que a instalada THEN o comando SHALL baixar o `SHA256SUMS` e o pacote dela, conferir o SHA-256, instalar e imprimir `Atualizado de vA para vB.` com saída 0 (UPD-01).
2. WHEN o usuário roda `sentinel update` e a última release é igual à instalada THEN o comando SHALL imprimir `Já está na versão vX.Y.Z.`, sair com 0 e não baixar o pacote nem alterar nenhum arquivo (UPD-02).
3. WHEN o usuário roda `sentinel update` e a instalada é mais nova que a última publicada THEN o comando SHALL imprimir `A versão instalada (vA) é mais nova que a última publicada (vB); nada a fazer. Use --version para trocar.`, sair com 0 e não alterar nenhum arquivo (UPD-03).
4. The `sentinel update` SHALL não escrever nem remover nada em `~/.local/bin`, `~/.config`, `~/.claude` e `~/.local/state` antes de o SHA-256 do pacote conferir; até lá só existe a pasta temporária do comando (UPD-04).
5. The `sentinel update` SHALL colocar `sentinel` e `sentinel-widget` em `~/.local/bin` com o `sentinel install` do pacote, que grava cada binário em arquivo temporário na mesma pasta e troca por `rename` (UPD-05).
6. IF o `sentinel install` do pacote sai com erro THEN o comando SHALL imprimir `sentinel update: a instalação de vB falhou; a vA continua instalada` e sair com 1, e os binários de `~/.local/bin` SHALL ficar byte a byte como estavam (UPD-06).
7. The `sentinel update` SHALL escrever só dentro de `$HOME`, nunca chamar `sudo` e funcionar com a conta comum; IF `~/.local/bin` não é gravável THEN SHALL imprimir `sentinel update: não foi possível gravar <caminho>` e sair com 1 sem trocar nada (UPD-07).

**Independent Test**: Num contêiner com uma release local (`dev/accept.sh`), com o Sentinel `vA` instalado, `sentinel update` deixa `~/.local/bin/sentinel --version` igual a `vB`.

---

### P1: Instalar uma versão específica, inclusive mais antiga ⭐ MVP

**User Story**: Como dono, quero `sentinel update --version vX.Y.Z` para voltar a uma release que funcionava.

**Why P1**: É o rollback; sem ele uma release ruim só se desfaz à mão.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel update --version vX.Y.Z` e a release existe e é diferente da instalada THEN o comando SHALL instalar exatamente essa versão, e imprimir `Atualizado de vA para vX.Y.Z.` se ela é mais nova, ou `Revertido de vA para vX.Y.Z.` se é mais antiga (UPD-08).
2. WHEN a versão pedida é a instalada THEN o comando SHALL imprimir `Já está na versão vX.Y.Z.` e não alterar nenhum arquivo (UPD-09).
3. WHEN o valor de `--version` aceita um `v` opcional (`0.3.0` e `v0.3.0` são a mesma versão) THEN o comando SHALL usar `v0.3.0` nas mensagens e na URL (UPD-10).
4. IF o valor de `--version` não é `X.Y.Z` com só dígitos THEN o comando SHALL imprimir `sentinel update: versão inválida: use vX.Y.Z` e sair com 1 sem abrir conexão (UPD-11).
5. IF a release pedida não existe (o servidor responde 404 ao `SHA256SUMS` dela) THEN o comando SHALL imprimir `sentinel update: a versão vX.Y.Z não existe nas releases` e sair com 1 sem alterar nada (UPD-12).
6. WHEN o comando instala uma versão anterior à `v0.4.0`, a primeira com `sentinel update`, THEN ele SHALL imprimir, depois de `Revertido ...`, uma linha: `Aviso: a vX.Y.Z não tem sentinel update; para atualizar de novo use: wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh` (UPD-37).

**Independent Test**: Com as releases `v0.3.0` e `v0.4.0` num servidor local e a `v0.4.0` instalada, `--version v0.3.0` deixa `sentinel --version` em `0.3.0` e imprime `Revertido`; `--version v9.9.9` sai com 1 e a mensagem de inexistente.

---

### P1: Reiniciar só o que está rodando ⭐ MVP

**User Story**: Como dono, quero que a atualização troque o que está rodando e não ligue o que eu deixei desligado.

**Why P1**: Pedido do Tech Lead; o instalador de hoje liga sempre.

**Acceptance Criteria**:

1. WHILE o daemon está ativo (`systemctl --user is-active sentinel.service`) WHEN o `update` termina THEN o daemon SHALL estar rodando o binário novo (a unit reiniciada) (UPD-13).
2. WHILE o daemon não está ativo WHEN o `update` termina THEN o daemon SHALL continuar parado (UPD-14).
3. WHILE há um `sentinel-widget` do usuário rodando WHEN o `update` termina THEN o widget antigo SHALL estar encerrado e o novo aberto (UPD-15).
4. WHILE nenhum widget roda WHEN o `update` termina THEN o `update` SHALL não deixar nenhum widget aberto (UPD-16).
5. The `sentinel update` SHALL atualizar a unit, o atalho de autostart e os hooks da versão instalada (o que `sentinel install` faz), com ou sem processo rodando (UPD-17).
6. WHILE a unit existia e estava desabilitada (`systemctl --user is-enabled sentinel.service` diferente de `enabled`) WHEN o `update` termina THEN a unit SHALL continuar desabilitada, para o daemon não subir no próximo login (UPD-36).

**Independent Test**: Com um `systemctl` de mentira que registra as chamadas e `is-active` respondendo `active`, o log tem `restart sentinel.service`; respondendo `inactive`, o log termina com `stop sentinel.service`.

---

### P2: Só checar (`--check`)

**User Story**: Como dono, quero saber se há versão nova sem instalar nada.

**Why P2**: Útil, mas o `sentinel version` já informa; `--check` junta isso ao fluxo do `update`.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel update --check` e a última release é mais nova THEN o comando SHALL imprimir `Há versão nova: vB (instalada: vA). Rode: sentinel update` e sair com 0 (UPD-18).
2. WHEN a última release é igual à instalada THEN o comando SHALL imprimir `Já está na versão vX.Y.Z, a mais recente.` e sair com 0 (UPD-19).
3. WHEN a instalada é mais nova que a última publicada THEN o comando SHALL imprimir `A versão instalada (vA) é mais nova que a última publicada (vB).` e sair com 0 (UPD-20).
4. The `sentinel update --check` SHALL baixar só o `SHA256SUMS`, nunca o pacote, e não escrever nada no disco (UPD-21).
5. IF `--check` vem junto de `--version` THEN o comando SHALL recusar com a mensagem de uso do clap e sair com 2 (UPD-22).
6. IF `--check` não alcança a rede THEN o comando SHALL imprimir o erro de rede (UPD-23) e sair com 1; ao contrário de `sentinel version`, aqui a pergunta é o único propósito do comando.

**Independent Test**: Servidor local com `latest` em `v0.4.0` e a `v0.3.0` instalada: `--check` imprime a linha de versão nova e o log do servidor não tem pedido do `.tar.gz`.

---

### P2: Falhas claras e verificação

**User Story**: Como dono, quero que cada falha diga o que houve e deixe a máquina como estava.

**Why P2**: Atualizar quebrando o que funciona é pior que não ter o comando.

**Acceptance Criteria**:

1. IF não há conexão, a conexão passa de 10 s ou o servidor fica 30 s sem enviar dados THEN o comando SHALL imprimir `sentinel update: sem rede: não foi possível baixar <url>` e sair com 1 sem alterar nada (UPD-23).
2. IF o servidor responde um status que não é 200 nem 404 (403, 429, 5xx) THEN o comando SHALL imprimir `sentinel update: o servidor respondeu <status> para <url>` e sair com 1 (UPD-24).
3. IF o SHA-256 do pacote difere do que o `SHA256SUMS` diz THEN o comando SHALL imprimir `sentinel update: SHA-256 não confere para <arquivo>; nada foi alterado`, sair com 1, não extrair nem executar nada do pacote (UPD-25).
4. IF o `SHA256SUMS` não tem a linha `sentinel-vX.Y.Z-x86_64-linux.tar.gz` com 64 dígitos hexadecimais THEN o comando SHALL imprimir `sentinel update: SHA256SUMS não tem a linha do pacote x86_64: <url>` e sair com 1 (UPD-26).
5. The `sentinel update` SHALL aceitar só `https://` para o `SHA256SUMS`, o pacote e cada redirecionamento entre eles; WHERE `SENTINEL_RELEASE_BASE` aponta para `http://` e `SENTINEL_INSECURE_TEST=1` não está definida THEN SHALL recusar com `sentinel update: só https` e sair com 1 (UPD-27).
6. IF o pacote tem algo além dos arquivos regulares `sentinel` e `sentinel-widget` na raiz (outro nome, pasta, link, caminho com `..` ou absoluto) THEN o comando SHALL recusar `sentinel update: o pacote tem conteúdo inesperado: <entrada>` e sair com 1 sem instalar (UPD-28).
7. IF `sentinel --version` do pacote extraído não imprime `sentinel X.Y.Z` da versão pedida THEN o comando SHALL recusar `sentinel update: o pacote não é da versão vX.Y.Z` e sair com 1 sem instalar (UPD-29).
8. IF o sistema não é Linux x86_64 THEN o comando SHALL imprimir `sentinel update: sistema não suportado: <sistema> <arquitetura>. Há pacote só para Linux x86_64.` e sair com 1 sem abrir conexão (UPD-30).
9. IF outro `sentinel update` que vai instalar está rodando (trava `update.lock` na pasta de estado) THEN o comando SHALL imprimir `sentinel update: já há outra atualização em andamento` e sair com 1; a trava só é tomada quando o comando decidiu instalar, nunca por `--check` nem por "Já está na versão" (UPD-31).
10. The `sentinel update` SHALL criar a pasta temporária com modo `0700` e removê-la ao terminar, com sucesso, erro ou SIGINT, SIGTERM e SIGHUP; nesses sinais SHALL antes terminar a reconciliação do reinício e sair com 130 (UPD-32).

**Independent Test**: Servidor local que serve um pacote com um byte trocado: sai com 1, o log do `sentinel` falso do pacote não existe (nunca foi executado) e `~/.local/bin` não mudou.

---

### P3: `sentinel version` aponta para o novo comando

**User Story**: Como dono, quero que o aviso de versão nova me diga `sentinel update`.

**Why P3**: Acabamento; o comando antigo continua válido para quem tem versão sem `update`.

**Acceptance Criteria**:

1. WHEN `sentinel version` encontra uma release mais nova THEN ele SHALL imprimir `Para atualizar: sentinel update` no lugar da linha do `wget` (UPD-33).
2. The README SHALL descrever `sentinel update`, `--version` e `--check`, e manter o `wget` só para a primeira instalação e para quem tem uma versão sem `update` (UPD-34).

**Independent Test**: `sentinel version` contra um servidor com versão mais nova imprime a linha nova.

---

## Edge Cases

- WHEN `--version` pede uma pré-release ou tag fora de `X.Y.Z` THEN UPD-11 recusa.
- WHEN o `SHA256SUMS` traz várias linhas `sentinel-v*` THEN o comando SHALL usar a da versão pedida; na "última" usa a primeira linha válida (mesma regra do script).
- WHEN o `update` roda de um binário que não é `~/.local/bin/sentinel` (um build em `target/`) THEN o comando SHALL comparar com a versão desse binário e atualizar `~/.local/bin` (Pergunta 2).
- WHEN a rede cai no meio do download do pacote THEN o comando SHALL tratar como UPD-23 e deixar a pasta temporária removida.
- WHEN o usuário aperta Ctrl+C (SIGINT) ou o processo recebe SIGTERM ou SIGHUP THEN o comando SHALL parar o download no próximo bloco lido, esperar o `sentinel install` do pacote se ele já roda (o sinal do terminal vai também a ele, que restaura os binários como hoje), terminar a reconciliação do reinício, remover a pasta temporária e sair com 130. SIGKILL e queda de energia não passam por esse caminho: a pasta temporária pode sobrar em `/tmp` e a reconciliação pode ficar sem rodar.
- WHEN `~/.claude/settings.json` é inválido THEN o `sentinel install` do pacote recusa antes de tocar nos binários e o `update` repassa o erro como UPD-06.

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| UPD-01 | P1: Última versão | Tasks | Pending |
| UPD-02 | P1: Última versão | Tasks | Pending |
| UPD-03 | P1: Última versão | Tasks | Pending |
| UPD-04 | P1: Última versão | Tasks | Pending |
| UPD-05 | P1: Última versão | Tasks | Pending |
| UPD-06 | P1: Última versão | Tasks | Pending |
| UPD-07 | P1: Última versão | Tasks | Pending |
| UPD-08 | P1: --version | Tasks | Pending |
| UPD-09 | P1: --version | Tasks | Pending |
| UPD-10 | P1: --version | Tasks | Pending |
| UPD-11 | P1: --version | Tasks | Pending |
| UPD-12 | P1: --version | Tasks | Pending |
| UPD-13 | P1: Reinício | Tasks | Pending |
| UPD-14 | P1: Reinício | Tasks | Pending |
| UPD-15 | P1: Reinício | Tasks | Pending |
| UPD-16 | P1: Reinício | Tasks | Pending |
| UPD-17 | P1: Reinício | Tasks | Pending |
| UPD-18 | P2: --check | Tasks | Pending |
| UPD-19 | P2: --check | Tasks | Pending |
| UPD-20 | P2: --check | Tasks | Pending |
| UPD-21 | P2: --check | Tasks | Pending |
| UPD-22 | P2: --check | Tasks | Pending |
| UPD-23 | P2: Falhas e verificação | Tasks | Pending |
| UPD-24 | P2: Falhas e verificação | Tasks | Pending |
| UPD-25 | P2: Falhas e verificação | Tasks | Pending |
| UPD-26 | P2: Falhas e verificação | Tasks | Pending |
| UPD-27 | P2: Falhas e verificação | Tasks | Pending |
| UPD-28 | P2: Falhas e verificação | Tasks | Pending |
| UPD-29 | P2: Falhas e verificação | Tasks | Pending |
| UPD-30 | P2: Falhas e verificação | Tasks | Pending |
| UPD-31 | P2: Falhas e verificação | Tasks | Pending |
| UPD-32 | P2: Falhas e verificação | Tasks | Pending |
| UPD-33 | P3: version e README | Tasks | Pending |
| UPD-34 | P3: version e README | Tasks | Pending |
| UPD-35 | Invariante: privacidade | Tasks | Pending |
| UPD-36 | P1: Reinício | Tasks | Pending |
| UPD-37 | P1: --version | Tasks | Pending |

**Coverage:** 37 total, 37 mapped to tasks, 0 unmapped

UPD-35 (invariante de privacidade): The Sentinel SHALL falar com a rede só quando o usuário roda `sentinel version` ou `sentinel update`; nenhum processo do Sentinel (daemon, hook, widget) consulta releases nem agenda consulta (AD-056, PROD-34). O hook, o `status` e o widget usam `ureq` só para falar com o daemon local em `127.0.0.1`. Verificada por T10 (busca no código, ver Checks).

---

## Sources

- Pedido do Tech Lead, 2026-12-19 - escopo dos três modos, requisitos obrigatórios, fora do escopo, AD-046
- `install-release.sh` e AD-035 - contrato da release: `sentinel-vX.Y.Z-x86_64-linux.tar.gz`, `SHA256SUMS`, https, TLS 1.2+
- `src/installer/mod.rs`, `binary.rs`, `systemd.rs`, `widget.rs`, `autostart.rs` - o que `sentinel install` faz
- `src/version.rs`, PROD-32 a PROD-34 - `sentinel version` e a regra de falar com a rede só a pedido
- AD-046 - versionamento: comportamento novo sobe o minor

## Success Criteria

- [ ] Do `v0.3.0` instalado para a release seguinte com um comando, sem `sudo`, com daemon e widget no binário novo.
- [ ] Voltar à release anterior com `--version` e ver `sentinel --version` voltar.
- [ ] Nenhuma falha deixa arquivo trocado pela metade; todas dizem a causa em uma linha.

---

## Decisões do dono

Respondidas em 2026-12-19, todas com a recomendação da spec; cada uma já está nos critérios e na tabela de assumptions.

1. **`--check` e o código de saída:** 0 com "há versão nova" e com "já está"; 1 em erro. Sem código próprio (UPD-18 a UPD-20, UPD-23).
2. **Versão "instalada" num build de dev:** compara com a versão do binário que roda e atualiza `~/.local/bin` mesmo assim (Edge Cases).
3. **Voltar para uma versão sem `update`:** imprime o aviso de uma linha, só quando a versão pedida é anterior à `v0.4.0` (UPD-37).
4. **`--no-hooks`:** não existe; a troca sempre inclui o `sentinel install` do pacote (Out of Scope).
