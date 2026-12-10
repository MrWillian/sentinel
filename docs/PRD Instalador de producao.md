# PRD: Instalador de produção (standalone, 100% automatizado)

Nov 29, 2026 · PM (bot) · Prioridade: **P2**

## Visão geral

**Problema.** O instalador atual (PR #4, `./install.sh`) já automatizou bastante: clona o repo, builda em Docker (sem precisar de Rust no host), instala o binário em `~/.local/bin`, registra os hooks e sobe o serviço `systemd --user`. Mas ele assume um perfil de desenvolvedor dono do projeto: exige `git clone`, Docker instalado, e rodar um script a partir do checkout do repo. Isso é adequado para o próprio dono, mas não é "um instalador de produto" — alguém que só quer usar o Sentinel não deveria precisar de Docker, de clonar um repositório Rust, nem de saber o que é `dev/cargo`.

**Solução proposta.** Um instalador de distribuição: binários pré-compilados publicados em releases do GitHub (um release do Sentinel = binários prontos para as plataformas suportadas), baixados e instalados por um único comando, sem exigir Docker, Rust ou `git clone` na máquina de quem instala. O fluxo de build em Docker continua existindo — só passa a rodar uma vez em CI (GitHub Actions), não na máquina de cada pessoa.

**Escopo deste documento.** Só o caminho de instalação para quem não é o desenvolvedor do projeto. Não inclui empacotamento para gerenciadores de pacote de distribuição (`.deb`, `.rpm`, Flatpak, AUR) — fica como possível ciclo futuro, listado em Não objetivos.

## Objetivos e métricas

| Métrica | Meta | Como medir |
| --- | --- | --- |
| Passos manuais para instalar numa máquina limpa | 1 comando (ex.: `curl ... \| sh`) | Teste em VM/container limpo, sem Docker nem Rust pré-instalados |
| Dependências exigidas na máquina de quem instala | Nenhuma além do que o desktop Linux já tem (como RNF-07 do MVP já pedia) | Mesmo teste acima |
| Tempo do comando até daemon + widget rodando | < 1 minuto em conexão normal | Cronômetro no teste manual |
| Reversibilidade | `sentinel uninstall` continua deixando `~/.claude/settings.json` como estava (RNF-08 do MVP), e remove o binário baixado | Teste manual, como os walks já feitos |
| Build do release corresponde ao código auditado | Checksums publicados, build reprodutível a partir do Docker já existente | Pipeline de CI |

## Usuário-alvo e cenários

Dois perfis, porque este PRD serve a ambos de formas diferentes:

1. **O próprio dono, numa máquina nova** (reinstalação de SO, outra máquina pessoal) — hoje precisaria clonar o repo de novo; com este PRD, só roda o comando de instalação.
2. **Uma pessoa que não é o dono**, testando o Sentinel pela primeira vez — cenário que só se torna relevante se a questão de produto em aberto ("para quem é o Sentinel: pessoal, open source ou produto") apontar para abrir o projeto. Este PRD é o que torna essa opção viável sem reescrever o instalador depois.

**Cenários:**

1. Máquina limpa, sem Docker, sem Rust, com GNOME ou KDE: rodar um comando e ter o daemon + hooks + widget autostart funcionando.
2. Atualizar para uma versão nova sem perder configuração (regras de "Sempre permitir" já gravadas, posição do widget).
3. Desinstalar por completo, sem deixar lixo em `~/.claude/settings.json`, `~/.config/autostart`, `~/.local/bin`, nem no `systemd --user`.
4. A pessoa desconfia de rodar `curl | sh` às cegas — precisa conseguir ver o script antes de rodar, e idealmente conferir um checksum.

## Requisitos funcionais

| ID | Requisito | Prioridade |
| --- | --- | --- |
| INST-01 | CI (GitHub Actions) builda o `sentinel` e o `sentinel-widget` em release, usando a mesma imagem Docker já definida em `dev/Dockerfile`, e publica os binários como artefatos de um GitHub Release a cada versão marcada | Alta |
| INST-02 | Um script de instalação público (hospedado no repo, referenciável por URL estável) detecta a arquitetura da máquina, baixa o binário certo do último release (ou de uma versão pedida), e verifica o checksum antes de instalar | Alta |
| INST-03 | O script roda os mesmos passos que `install.sh` já faz hoje a partir do binário baixado (sem precisar buildar): copiar para `~/.local/bin`, registrar hooks, criar unit do `systemd --user`, registrar autostart do widget | Alta |
| INST-04 | O comando de instalação funciona sem Docker e sem toolchain Rust instalados na máquina de quem instala | Alta |
| INST-05 | `sentinel uninstall` remove também o binário baixado por este caminho, mantendo a garantia de RNF-08 do MVP | Alta |
| INST-06 | O script e os binários publicados são verificáveis: o script mostra de onde vem (URL do release) e o quê vai baixar antes de executar, e o checksum é publicado junto ao release | Média |
| INST-07 | Existe um comando para checar a versão instalada e comparar com a última disponível (`sentinel status` ganha essa informação, ou um novo subcomando), sem atualização automática silenciosa | Baixa |
| INST-08 | O `install.sh` atual (baseado em Docker/clone) continua funcionando para quem desenvolve o projeto — este PRD adiciona um caminho, não substitui o existente | Alta |

## Requisitos não funcionais

| ID | Categoria | Requisito |
| --- | --- | --- |
| RNF-01 | Segurança da cadeia de distribuição | Binários publicados com checksum (SHA-256) visível no release; o script de instalação confere o checksum antes de instalar |
| RNF-02 | Compatibilidade | O binário pré-compilado roda nas distribuições-alvo sem exigir uma versão de glibc mais nova que a do release usado para buildar — avaliar build estático (musl) para reduzir esse risco, dado que a decisão AD-005 já identificou isso como ponto de atenção |
| RNF-03 | Reversibilidade | Mesma garantia de RNF-08 do MVP: desinstalar devolve o sistema ao estado anterior |
| RNF-04 | Transparência | Nada de instalação silenciosa: o script informa cada passo que está fazendo no terminal |
| RNF-05 | Sem dependência de runtime nova | Mantém RNF-07 do MVP: nenhuma dependência além do que o desktop já tem |

## Arquitetura e contratos

Muda só a forma de obter o binário, não o binário em si nem o contrato do daemon:

- **Hoje:** `git clone` → `dev/cargo build --release` (Docker) → `target/release/sentinel install`.
- **Proposto:** CI builda com o mesmo `dev/cargo build --release` → publica em GitHub Releases com checksum → script de instalação baixa o artefato certo → roda `sentinel install` normalmente (o binário já sabe fazer isso, nada muda no subcomando `install`).

Isso significa que este PRD é majoritariamente infraestrutura de CI/release, não mudança no código do daemon, hook ou widget.

## Riscos, premissas e questões em aberto

| Risco | Impacto | Mitigação |
| --- | --- | --- |
| Binário pré-compilado não roda em distribuições com glibc mais antiga que a da imagem de build | Alto | Avaliar build estático (musl) ou documentar a versão mínima de glibc suportada |
| `curl \| sh` é um padrão que gera desconfiança (supply chain) | Médio | Checksum publicado, script legível e hospedado no próprio repo, versão pinável explicitamente |
| Manter dois caminhos de instalação (dev via Docker, produção via release) gera divergência com o tempo | Médio | Produção consome exatamente o artefato do CI, que usa a mesma imagem Docker do fluxo de dev — um único Dockerfile para os dois |
| Decisão de produto ainda em aberto ("para quem é o Sentinel") pode tornar parte deste trabalho prematuro | Médio | Priorizado como P2: a parte de CI/release (INST-01, INST-02) tem valor mesmo só para o dono (reinstalar em outra máquina); a parte voltada a terceiros pode esperar a decisão |

**Premissa:** o build em Docker (`dev/Dockerfile`, AD-005) continua sendo a fonte de verdade do binário — este PRD só move onde esse build roda (CI em vez da máquina de quem instala).

**Questões em aberto:**

- Vale publicar para mais de uma arquitetura (`x86_64` e `aarch64`) já neste ciclo, ou só `x86_64` por enquanto (máquina do dono)?
- O domínio/URL do script de instalação deve ser um link direto do GitHub (`raw.githubusercontent.com`) ou algo mais memorável — decisão que só importa se o Sentinel for mesmo distribuído a terceiros.

## Roadmap

Diferente dos outros três PRDs, este não é uma pendência de uso diário do dono — é um investimento que só paga por completo se a questão de produto em aberto ("para quem é o Sentinel: pessoal, open source ou produto") apontar para distribuição. Por isso fica em P2: a parte de CI/release (INST-01) tem valor isolado e barato de fazer agora; o resto pode esperar essa decisão sem custo de oportunidade alto.
