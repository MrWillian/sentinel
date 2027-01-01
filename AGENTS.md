# AGENTS.md

Sentinel: daemon, hook e CLI (`src/`), widget GTK4 (`widget/`) e página pública (`site/`).

## Comandos

Rode na raiz do repositório. Precisam de Docker; `cargo` roda só por `dev/cargo`, nunca no host (AD-005).

| Comando | O que faz |
| --- | --- |
| `dev/cargo build --workspace --all-targets --locked` | build |
| `dev/cargo test --workspace --all-targets --locked` | testes |
| `dev/cargo clippy --workspace --all-targets --locked -- -D warnings` | lint |
| `dev/cargo fmt --all --check` | formatação |
| `dev/icons.sh --check` | confere os ícones com os SVGs |
| `sh dev/window-tests.sh` | testes de janela do widget (`#[ignore]`) sob Xvfb |
| `sh dev/frozen-suite.sh [base]` | confere que os testes da base (padrão `f5a276e`) não mudaram |
| `dev/package.sh` | gera o pacote de release em `dist/` |
| `dev/accept.sh` | instala o pacote de `dist/` em contêineres limpos |

Gates do CI ([`ci.yml`](.github/workflows/ci.yml)): build, clippy, fmt, ícones, testes, `package.sh` e `accept.sh`. PR que só muda `docs/`, `.specs/`, `site/` ou `RELEASING.md` pula o build ([`dev/ci-scope.sh`](dev/ci-scope.sh)). O CI não chama `window-tests.sh` nem `frozen-suite.sh`.

`accept.sh` usa o `dist/` que existir: depois de mudar código, rode `package.sh` antes.

## Fluxo

- Um PR por fase.
- Merge com merge commit, nunca squash nem rebase.
- A suíte congelada passa ao fim de cada task (AD-058). Um teste existente só muda pelas exceções escritas em [`dev/frozen-suite.sh`](dev/frozen-suite.sh), como um campo novo em literal de struct. Uma exceção nova precisa de aprovação registrada na decisão.
- PR de código passa por QA antes do merge.
- PR só de documentação dispensa QA; a review continua.
- Quem mergeia apaga o workspace e a branch.
- O repositório é público: texto neutro em código, docs, commits e PRs, sem descrever falhas de segurança e sem caminho pessoal.

## Onde ler

- [`.specs/STATE.md`](.specs/STATE.md): índice das decisões e handoff.
- [`.specs/decisions/`](.specs/decisions/): uma decisão por arquivo. Uma nova ganha o arquivo e a linha no índice.
- [`.specs/features/`](.specs/features/): specs, tasks e verificações por feature.
- [`.specs/LESSONS.md`](.specs/LESSONS.md): lições de execução.
- [`docs/`](docs/): PRDs, [o widget](docs/widget.md) e arquitetura.
- [`README.md`](README.md), [`RELEASING.md`](RELEASING.md) e [`site/README.md`](site/README.md).
