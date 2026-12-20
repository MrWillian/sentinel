# sentinel update Design

**Spec**: `.specs/features/sentinel-update/spec.md`
**Status**: Approved

---

## Architecture Overview

`sentinel update` é um módulo novo `src/update/` que fala https com a release, confere o SHA-256, extrai o pacote para uma pasta temporária e roda o `sentinel install` **do pacote**. Nada é gravado em `$HOME` antes da conferência; a troca atômica dos binários (cópia temporária + `rename`, `.prev` para desfazer) já é o `installer::binary::Placed` que esse `install` usa. O módulo só acrescenta o que o instalador não tem: resolver a versão, baixar, conferir, e o reinício condicional.

```mermaid
sequenceDiagram
    participant U as sentinel update
    participant R as release (https)
    participant P as pacote extraido (tmp 0700)
    participant S as systemd / processos
    U->>U: valida --version, plataforma
    U->>R: GET SHA256SUMS (latest ou download/vX.Y.Z)
    R-->>U: 200 / 404 / erro
    U->>U: compara com a instalada (ja esta / mais nova / segue)
    U->>R: GET tarball
    U->>U: SHA-256 confere? (se nao: para aqui)
    U->>U: so agora: trava update.lock (nunca em --check nem em ja esta)
    U->>P: extrai so sentinel e sentinel-widget
    U->>P: sentinel --version == vX.Y.Z?
    U->>S: daemon ativo? habilitado? widget rodando? (foto)
    U->>P: sentinel install (stdin fechado)
    P->>S: restart da unit, abre widget se ha display
    U->>S: se nao rodava: stop; se nao estava habilitada: disable; fecha o widget
    U->>U: apaga tmp, imprime Atualizado/Revertido
```

```mermaid
flowchart TD
    A[argumentos] -->|--check e --version| X[uso errado: saida 2]
    A --> B{versao valida?}
    B -->|nao| E1[erro, sem rede]
    B -->|sim| C[resolve SHA256SUMS]
    C -->|404| E2[versao nao existe]
    C -->|rede| E3[sem rede]
    C -->|ok| D{compara}
    D -->|igual| OK1[Ja esta na versao]
    D -->|instalada mais nova, sem --version| OK2[nada a fazer]
    D -->|--check| OK3[so informa]
    D -->|instalar| F[baixa, confere, extrai, instala, reconcilia]
```

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `Paths`, `bin_file()` | `src/config.rs` | destino `~/.local/bin`, pasta de estado da trava |
| `installer::System` | `src/installer/mod.rs` | ganha `daemon_active()` e `daemon_enabled()`; o `update` usa `systemctl`, `widget_running`, `stop_widget` |
| `installer::widget::{any_running, stop_any}` | `src/installer/widget.rs` | "widget rodando" e fechar o que o instalador abriu |
| `systemd::UNIT` | `src/installer/systemd.rs` | nome da unit |
| `Placed` + `place` (rename) | `src/installer/binary.rs` | a troca atômica; não é reimplementada |
| `version::is_newer` | `src/version.rs` | vira `pub(crate)` e ganha comparação completa (`Ordering`) |
| `ureq` | `Cargo.toml` | cliente https (rustls, TLS 1.2+), já dependência |
| Servidor TCP local de teste | `tests/version_cli.rs` | molde para o servidor de releases dos testes |
| Releases locais em contêiner | `dev/accept.sh` | ganha o caso `sentinel update` de ponta a ponta |
| Regras de parse | `install-release.sh` (`is_version`, `is_sha256`, laço do `SHA256SUMS`) | contrato copiado para Rust, com teste das mesmas entradas |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| GitHub releases | `GET <base>/latest/download/SHA256SUMS` ou `<base>/download/vX.Y.Z/SHA256SUMS`, depois `<base>/download/vX.Y.Z/<tarball>`; redirecionamentos seguidos à mão, cada salto https |
| `sentinel install` do pacote | subprocesso, stdin fechado, stdout/stderr herdados (os avisos do instalador chegam ao usuário) |
| systemd de usuário | `systemctl --user is-active/stop` via `System` |

---

## Components

### `update::release`

- **Purpose**: tipos e regras puras da release: `Version`, nome do pacote, leitura do `SHA256SUMS`.
- **Location**: `src/update/release.rs`
- **Interfaces**:
  - `Version::parse(&str) -> Result<Version, String>` (aceita `v` opcional; só `X.Y.Z` de dígitos) e `Ord`
  - `parse_sums(text, wanted: Option<&Version>) -> Option<Entry { version, tarball, sha256 }>` (primeira linha válida; com `wanted`, só a dele; remove o `*` do modo binário)
  - `sums_url(base, wanted)`, `tarball_url(base, version, name)`
- **Dependencies**: nenhuma
- **Reuses**: regras do `install-release.sh`

### `update::fetch`

- **Purpose**: GET https com prazo, sem redirecionamento automático, classificando o erro.
- **Location**: `src/update/fetch.rs`
- **Interfaces**:
  - `get(url, policy: Scheme, timeouts: Timeouts, interrupted: &AtomicBool, sink: impl Write) -> Result<(), FetchError>`; `Timeouts { connect: Duration, read: Duration }`; `FetchError::Interrupted` quando a flag sobe entre dois blocos
  - `FetchError::{Network(url), Status(url, u16), NotFound(url), InsecureScheme}`
- **Dependencies**: `ureq` (`redirects(0)`, `timeout_connect` e `timeout_read` vêm de `Timeouts`; o padrão é 10 s e 30 s)
- **Reuses**: `ureq::AgentBuilder` como em `version.rs`

### `update::package`

- **Purpose**: SHA-256 do arquivo e extração restrita do `.tar.gz`.
- **Location**: `src/update/package.rs`
- **Interfaces**:
  - `sha256_hex(path) -> io::Result<String>`
  - `extract(tarball, dest) -> Result<(), String>`: só `sentinel` e `sentinel-widget`, arquivos regulares na raiz, modo `0755`; qualquer outra entrada é erro com o nome dela
- **Dependencies**: `sha2`, `flate2`, `tar`

### `update::run`

- **Purpose**: o fluxo, sem tocar `std::env` nem a rede real: recebe tudo por parâmetro.
- **Location**: `src/update/mod.rs`
- **Interfaces**:
  - `struct Options { check: bool, version: Option<String> }`
  - `struct Env { base: String, insecure_http: bool, installed: Version, platform: (String, String), timeouts: Timeouts }` (o teste passa `read` de 300 ms)
  - `run(opts, env, paths, sys: &dyn System, interrupted: &AtomicBool, out, err) -> i32` (130 quando a flag sobe)
  - `signals::install() -> &'static AtomicBool`: `libc::sigaction` para SIGINT, SIGTERM e SIGHUP, que só marca a flag (async-signal-safe); chamada pelo `main`, nunca pelos testes
  - `Env::from_process()`: lê `SENTINEL_RELEASE_BASE` e `SENTINEL_INSECURE_TEST` (os nomes do script)
- **Dependencies**: os três acima, `installer::System`, `Paths`
- **Reuses**: `System`, `widget`, `systemd`

### `System::daemon_active` (extensão)

- **Purpose**: `daemon_active()` (`systemctl --user is-active sentinel.service`) e `daemon_enabled()` (`is-enabled`) → `bool`.
- **Location**: `src/installer/mod.rs` (`RealSystem` roda o comando; o `FakeSystem` de `tests/install.rs` ganha o campo)
- **Interfaces**: `fn daemon_active(&self) -> bool`, `fn daemon_enabled(&self) -> bool`

### CLI

- **Location**: `src/main.rs`: `Command::Update { #[arg(long)] check: bool, #[arg(long, conflicts_with = "check")] version: Option<String> }`; sai com o código de `update::run`.

---

## Data Models

Sem dados persistentes novos. `update.lock` em `paths.state_dir` é um arquivo vazio com `flock(LOCK_EX | LOCK_NB)`, tomado só depois de o SHA-256 do pacote conferir, já decidido que se instala (desvio da primeira versão do design, que o tomava antes do download: UPD-04 exige a pasta de estado intocada até a conferência; o custo é que dois `update` simultâneos podem baixar ao mesmo tempo, e só um instala) (`--check` e "Já está" não criam nem o arquivo: UPD-21 é "não escreve nada"); a trava some com o processo, então não há trava velha.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `--version` mal formada | recusa antes de abrir conexão | `versão inválida: use vX.Y.Z`, saída 1 |
| 404 no `SHA256SUMS` | `NotFound` | `a versão vX.Y.Z não existe nas releases` |
| Sem conexão / prazo | `Network` | `sem rede: não foi possível baixar <url>` |
| 403, 429, 5xx | `Status` | `o servidor respondeu <status> para <url>` |
| Redirecionamento para http | `InsecureScheme` | `só https` |
| SHA-256 difere | para antes de extrair | `SHA-256 não confere ...; nada foi alterado` |
| Pacote com entrada estranha / versão errada | recusa antes do install | `conteúdo inesperado` / `não é da versão` |
| `sentinel install` do pacote falha | repassa o erro e o código 1; o `Placed` do instalador já desfez a troca | `a instalação de vB falhou; a vA continua instalada` |
| `stop` do daemon/widget falha na reconciliação | aviso em stderr, saída continua 0 (o pacote já está instalado) | `aviso: ...` |
| SIGINT, SIGTERM, SIGHUP | O handler só sobe a flag; o fluxo a lê entre blocos e etapas, espera o `install` do pacote se já roda, reconcilia, remove a pasta e sai com 130 (`Drop` serve para erros e retornos normais, não para sinais) | nada em `~/.local/bin` muda além do que o `install` do pacote já desfaz |
| SIGKILL, queda de energia | sem caminho | a pasta em `/tmp` pode sobrar e a reconciliação pode ficar sem rodar; dito na spec |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| `sentinel install` religa o daemon e abre o widget sempre; para tags antigas não há flag para impedir | `src/installer/mod.rs` (`systemd::install`, `open_widget`) | o daemon parado do dono sobe por um instante durante o update | reconciliação depois do install (`stop`); ver Tech Decisions; o instalador não muda (fora do escopo) |
| Rollback para tag antiga roda o `install` antigo, com o comportamento daquela versão | `src/installer/mod.rs` | settings/unit refletem aquela versão, que é o que "voltar" significa | aceito; documentado na spec (Pergunta 3 trata do aviso) |
| `SENTINEL_RELEASE_BASE` desvia o download; o checksum vem do mesmo servidor e não prova autenticidade | `src/update/mod.rs` (`Env::from_process`) | quem controla o ambiente do usuário já controla o `PATH` e o `$HOME` | mesmo modelo do script; `http://` exige `SENTINEL_INSECURE_TEST=1`; o README diz que é só para teste |
| Redirecionamento do GitHub sai de `github.com` para `objects.githubusercontent.com`; `ureq` seguiria para http | `src/update/fetch.rs` | rebaixar para http | `redirects(0)` e laço próprio de até 5 saltos, cada um checado |
| Tarball malicioso com caminho `..`, link ou arquivo enorme (depois do SHA-256, mas o checksum vem do mesmo servidor) | `src/update/package.rs` | escrita fora da pasta temporária | `extract` não usa `unpack` de pasta: lê entrada a entrada, aceita só dois nomes exatos, tipo regular, e limita cada arquivo a 100 MiB |
| `is_newer` só diz maior que; o fluxo precisa de três casos | `src/version.rs:34` | duplicar o parse | extrair `Version` para `update::release` e fazer `version.rs` usá-lo |
| `RealSystem::widget_running` casa qualquer `sentinel-widget` do usuário | `src/installer/widget.rs:146` | teste local mexeria no widget do dono | testes do `update` usam `FakeSystem`; o real só roda em contêiner (`dev/accept.sh`) |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Baixar e rodar o `install-release.sh` da tag, ou reimplementar em Rust | **Rust**, reusando o `sentinel install` do pacote | (1) O script não separa "sem rede" de "versão não existe": os dois viram `download falhou: <url>`, e o pedido exige mensagens distintas; sabê-lo exige o GET do `SHA256SUMS` em Rust de qualquer jeito. (2) O `install` que ele roda religa o daemon e abre o widget sempre; o reinício condicional só é possível com o `update` no controle antes e depois. (3) Executar um script baixado, que o `SHA256SUMS` não cobre (só o pacote é conferido), contradiz "verificar antes de trocar qualquer coisa"; baixar só dados e executar só o pacote conferido é mais forte. (4) Para um rollback, o script da tag antiga congela os defeitos dela. (5) Exigiria `curl` ou `wget` e `tar`; o binário é estático e já tem `ureq`. (6) O teste do script usa `curl`/`wget` de mentira e uma variável que aponta para código; o do Rust aponta para dados. O custo é manter dois leitores do `SHA256SUMS`: o teste de `release.rs` usa as mesmas entradas do `tests/install_release_sh.rs` |
| Reiniciar só o que roda | foto antes (ativo, habilitado, widget), `install` do pacote inteiro, desfazer o que não estava (`stop`, `disable`, fechar o widget); só quando a unit já existia | funciona em qualquer tag; alternativa (`--keep-stopped` no `install`) não existe nas tags antigas, e mexer no `install` está fora do escopo |
| "Última" sem a API do GitHub | `latest/download/SHA256SUMS` e o nome do pacote dá a versão | igual ao script; sem limite de 60/h; `--check` e `update` enxergam o mesmo arquivo, então não divergem |
| Dependências novas | `sha2`, `flate2` (miniz_oxide), `tar` | SHA-256 e `.tar.gz` sem depender de `sha256sum`/`tar` do host; só Rust puro, o binário continua estático (musl). `ring` já está na árvore, mas só como transitiva do `ureq` |
| Seam de teste | `SENTINEL_RELEASE_BASE` + `SENTINEL_INSECURE_TEST=1` | permite o `dev/accept.sh` em contêiner e os testes de processo; os testes unitários/de integração passam `Env` direto, sem variável |
| Onde roda a regra | `update::run` na biblioteca, `main` só liga | como `version::run`; os testes alcançam todos os ramos |

> **Project-level:** o escopo (sem atualização automática nem checagem em segundo plano) e a escolha de Rust entram em `.specs/STATE.md` como AD-056.

---
