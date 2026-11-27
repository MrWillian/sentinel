# Instalador do binário Specification

**Approved**: 2026-11-20 - user: "task approved, lets go to the tasks"

## Problem Statement

O `sentinel install` grava nos hooks e na unit systemd o caminho do binário que o executou (`current_exe`). Rodado de `target/release/` numa worktree, tudo aponta para a pasta de build: um `cargo clean`, a remoção da worktree ou um build em outro lugar quebram as notificações sem nenhum erro visível. Atualizar também não funciona: o daemon em execução continua com o binário antigo porque `enable --now` não reinicia uma unit ativa. E não há um comando único que compile e instale.

## Goals

- [ ] Depois de `sentinel install`, hooks e unit apontam para `~/.local/bin/sentinel`, e apagar a pasta de build não afeta o Sentinel instalado.
- [ ] Rodar `install` com um binário novo deixa o daemon rodando a versão nova, sem passo manual.
- [ ] `./install.sh` na raiz do repositório compila e instala com um comando, usando só o Docker.
- [ ] `sentinel uninstall` não deixa nada do Sentinel em `~/.local/bin`.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Binário estático (musl) | Opção C do relatório; o build glibc do container (2.36) roda no host (2.39), AD-005 |
| Releases no GitHub, `curl \| sh` | Opção C; só faz sentido com outros usuários |
| Pacotes `.deb` / AUR | Opção D; hooks são por usuário, não por sistema |
| Flag `--bin-dir` ou outro destino | Usuário: "~/.local/bin fixed (Recommended)" |
| Makefile | Usuário: "./install.sh (Recommended)" |
| `install.sh --uninstall` | Desinstalar continua sendo `sentinel uninstall` |
| Alterar `PATH` do usuário (`.bashrc`, `.profile`) | Só avisa; editar arquivos de shell do usuário é invasivo |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Base do trabalho | Branch `investigate-project-installer` avançada por fast-forward até `main` (d957dcd), que já contém o MVP | Usuário: "the feat/notification-mvp branch already merged with main, just update this branch with the main and all right" | y |
| Destino do binário | Sempre `$HOME/.local/bin/sentinel`, sem flag | Usuário: "~/.local/bin fixed (Recommended)" | y |
| Uninstall remove o binário | Remove `$HOME/.local/bin/sentinel`; nenhum outro caminho | Usuário: "Yes, delete it (Recommended)" | y |
| Forma da opção B | `install.sh` POSIX na raiz | Usuário: "./install.sh (Recommended)" | y |
| `XDG_BIN_HOME` | Ignorado; o destino é `$HOME/.local/bin` | Não faz parte da especificação XDG Base Directory; o usuário escolheu caminho fixo | n |
| Binário já em `~/.local/bin` | Install rodado do próprio `~/.local/bin/sentinel` não copia nada e segue o resto do install | Copiar um arquivo sobre si mesmo trunca o binário | n |
| Como trocar o binário em uso | Cópia para arquivo temporário na mesma pasta + `rename` | Escrever sobre um executável em execução falha com `ETXTBSY`; `rename` é atômico | n |
| Reinício do daemon | Install chama `systemctl --user daemon-reload`, `enable` e `restart` (no lugar de `enable --now`) | `restart` sobe uma unit parada e reinicia uma ativa, então cobre instalação nova e atualização | n |
| Aviso de `PATH` | Avisa quando nenhuma entrada de `PATH` é igual a `$HOME/.local/bin` | Os hooks usam caminho absoluto e funcionam sem `PATH`; o aviso é só para o usuário rodar `sentinel status` | n |
| Ordem no uninstall | Para e remove a unit antes de apagar o binário | Apagar antes deixaria a unit apontando para um arquivo inexistente se o `systemctl` falhar | n |
| Uninstall rodado do próprio `~/.local/bin/sentinel` | Apaga o arquivo mesmo assim | No Linux o processo em execução mantém o inode; o comando termina normalmente | n |

**Open questions:** none - all resolved or logged above.

---

## User Stories

### P1: Install copia o binário para um lugar estável ⭐ MVP

**User Story**: Como desenvolvedor que compila o Sentinel numa worktree, quero que `sentinel install` coloque o binário em `~/.local/bin` para que limpar ou apagar a pasta de build não quebre as notificações.

**Why P1**: É a falha silenciosa que motivou o relatório; sem isso o install não é confiável.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel install` de um binário fora de `$HOME/.local/bin` THEN o instalador SHALL gravar uma cópia com o mesmo conteúdo em `$HOME/.local/bin/sentinel`, com modo `0755`, criando a pasta se ela não existe (INST-01).
2. WHEN `sentinel install` termina THEN cada entrada de hook do Sentinel em `~/.claude/settings.json` SHALL ter o comando `"<HOME>/.local/bin/sentinel" hook`, independente de onde o binário executado estava (INST-02).
3. WHEN `sentinel install` termina THEN a unit `sentinel.service` SHALL ter `ExecStart=<HOME>/.local/bin/sentinel daemon` (INST-02).
4. WHEN o usuário roda `sentinel install` a partir de `$HOME/.local/bin/sentinel` THEN o instalador SHALL manter o arquivo com o conteúdo inalterado e concluir o install normalmente (INST-03).
5. WHEN `$HOME/.local/bin/sentinel` já existe com outro conteúdo THEN `sentinel install` SHALL substituí-lo pelo binário em execução por meio de `rename` de um arquivo temporário na mesma pasta (INST-04).
6. IF a cópia para `$HOME/.local/bin` falha THEN `sentinel install` SHALL sair com código diferente de 0 e mensagem que nomeia o caminho, sem alterar `~/.claude/settings.json` nem a unit (INST-05).
7. IF nenhuma entrada de `PATH` é igual a `$HOME/.local/bin` THEN `sentinel install` SHALL imprimir um aviso que nomeia a pasta e concluir o install (INST-06).
8. WHEN `sentinel install` termina com sucesso THEN o terminal SHALL mostrar o caminho do binário instalado (INST-01).

**Independent Test**: Com `HOME` numa pasta temporária, rodar o binário de `target/` com `install`, apagar a cópia original e conferir que o settings e a unit citam `<HOME>/.local/bin/sentinel` e que esse arquivo é idêntico ao original.

---

### P1: Atualizar reinicia o daemon ⭐ MVP

**User Story**: Como desenvolvedor que acabou de compilar uma versão nova, quero que rodar `install` de novo deixe o daemon com a versão nova.

**Why P1**: Sem reinício a atualização parece funcionar mas o daemon continua com o código antigo.

**Acceptance Criteria**:

1. WHEN `sentinel install` grava a unit THEN o instalador SHALL chamar, nesta ordem, `systemctl --user daemon-reload`, `systemctl --user enable sentinel.service` e `systemctl --user restart sentinel.service` (INST-07).
2. IF uma dessas chamadas do `systemctl` falha THEN o instalador SHALL imprimir um aviso que nomeia o comando, não fazer as chamadas seguintes e manter hooks, unit e binário instalados, saindo com código 0 (INST-08).
3. WHEN `sentinel install` roda duas vezes seguidas THEN o settings SHALL conter exatamente uma entrada do Sentinel por evento e `$HOME/.local/bin` SHALL conter só o arquivo `sentinel`, sem temporários (INST-09).

**Independent Test**: Com um `System` falso, rodar `install` duas vezes e conferir a sequência de chamadas `systemctl` e o conteúdo de `$HOME/.local/bin`.

---

### P1: Uninstall remove o binário ⭐ MVP

**User Story**: Como desenvolvedor, quero que `sentinel uninstall` remova também o binário que o install copiou.

**Why P1**: Escolha do usuário; deixar o binário é sobra de uma instalação removida.

**Acceptance Criteria**:

1. WHEN o usuário roda `sentinel uninstall` e `$HOME/.local/bin/sentinel` existe THEN o instalador SHALL apagar esse arquivo depois de desabilitar e remover a unit (INST-10).
2. The instalador SHALL nunca apagar um arquivo `sentinel` fora de `$HOME/.local/bin`, inclusive o binário em execução quando ele está em outra pasta (INST-11).
3. IF `$HOME/.local/bin/sentinel` não existe THEN `sentinel uninstall` SHALL concluir o resto do uninstall e sair com código 0 (INST-12).
4. WHEN `sentinel uninstall` é executado pelo próprio `$HOME/.local/bin/sentinel` THEN o instalador SHALL apagar o arquivo e sair com código 0 (INST-10).
5. IF apagar `$HOME/.local/bin/sentinel` falha THEN `sentinel uninstall` SHALL imprimir um aviso que nomeia o caminho e sair com código 0, com hooks e unit já removidos (INST-12).

**Independent Test**: Install seguido de uninstall com `HOME` temporário: `$HOME/.local/bin/sentinel` some, o binário original em `target/` continua lá.

---

### P1: Um comando compila e instala ⭐ MVP

**User Story**: Como desenvolvedor sem toolchain Rust no host, quero rodar `./install.sh` para compilar no container e instalar.

**Why P1**: É a opção B escolhida; junta o build Docker (AD-005) e o install num passo.

**Acceptance Criteria**:

1. WHEN o usuário roda `./install.sh` de qualquer pasta THEN o script SHALL rodar `dev/cargo build --release` na raiz do repositório e, se ele terminar com 0, rodar `target/release/sentinel install` (INST-13).
2. IF `dev/cargo build --release` sai com código diferente de 0 THEN `install.sh` SHALL sair com o mesmo código sem rodar `sentinel install` (INST-14).
3. IF `sentinel install` sai com código diferente de 0 THEN `install.sh` SHALL sair com o mesmo código (INST-14).
4. The `install.sh` SHALL rodar com `/bin/sh` (POSIX, sem bashismos) e não exigir nada no host além do Docker usado por `dev/cargo` (INST-15).

**Independent Test**: Rodar `install.sh` com um `dev/cargo` substituto que falha e conferir que `install` não roda; com um que passa, conferir que `install` roda.

---

## Edge Cases

- IF `$HOME/.local/bin` existe como arquivo, não pasta THEN `sentinel install` SHALL sair com código diferente de 0 sem alterar settings nem unit (coberto por INST-05).
- IF um temporário de uma cópia interrompida ficou em `$HOME/.local/bin` THEN o próximo `sentinel install` SHALL sobrescrevê-lo e removê-lo pelo `rename` (coberto por INST-09).
- WHEN `HOME` contém espaços THEN hooks e unit SHALL citar o caminho com aspas, como já faz o instalador do MVP (INST-02).

**Dimensions sweep (Medium):** falha/parcial → INST-05, INST-08, INST-12, INST-14; idempotência → INST-03, INST-09; concorrência (binário em uso pelo daemon) → INST-04; ciclo de vida → INST-10, INST-11. Remaining dimensions N/A for this scope (sem rede, sem auth nova, sem dados expirando).

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| INST-01 | P1: Install copia o binário | T1 | Pending |
| INST-02 | P1: Install copia o binário | - | Pending |
| INST-03 | P1: Install copia o binário | - | Pending |
| INST-04 | P1: Install copia o binário | - | Pending |
| INST-05 | P1: Install copia o binário | - | Pending |
| INST-06 | P1: Install copia o binário | - | Pending |
| INST-07 | P1: Atualizar reinicia o daemon | - | Pending |
| INST-08 | P1: Atualizar reinicia o daemon | - | Pending |
| INST-09 | P1: Atualizar reinicia o daemon | - | Pending |
| INST-10 | P1: Uninstall remove o binário | - | Pending |
| INST-11 | P1: Uninstall remove o binário | - | Pending |
| INST-12 | P1: Uninstall remove o binário | - | Pending |
| INST-13 | P1: Um comando compila e instala | - | Pending |
| INST-14 | P1: Um comando compila e instala | - | Pending |
| INST-15 | P1: Um comando compila e instala | - | Pending |

**Coverage:** 15 total, 0 mapped to tasks, 15 unmapped ⚠️

---

## Sources

- Relatório desta conversa (2026-11-18) - opções A (install copia o binário) e B (script de build + install); usuário: "i want a spec from this, a+b options".
- `src/installer/mod.rs`, `src/installer/systemd.rs`, `src/main.rs` em d957dcd - comportamento atual: `current_exe` gravado nos hooks e `enable --now`.
- `.specs/STATE.md` AD-004 (binário único), AD-005 (build no Docker, glibc 2.36).
- `.specs/features/notificador-mvp/spec.md` P1 Instalação reversível - critérios do install/uninstall que continuam valendo.

---

## Success Criteria

- [ ] `cargo clean` depois do install não muda nada: a próxima notificação aparece.
- [ ] `./install.sh` numa versão nova deixa `systemctl --user status sentinel` com o processo iniciado depois do comando.
- [ ] Os testes existentes de `tests/install.rs` continuam passando.
