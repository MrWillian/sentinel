# Ajustes menores da 0.6.0 Design

**Spec**: `.specs/features/ajustes-060/spec.md`
**Status**: Draft

## Dependência do PR 129

AJM-01, AJM-03 a AJM-08 e AJM-14 mudam o que o cartão do widget mostra, nas mesmas telas de `widget-uso-060`. A implementação deles começa depois que o código daquela feature entrar na `main`: as linhas a mais aumentam a altura do cartão, e a AD-073 e o WUSO-02 dependem dela.

O `**Run janela**` de `widget-uso-060` roda todo o widget num processo, o que inclui `x11::tests`. Depois da T1 daqui, use `sh dev/window-tests.sh`.

## Pedido de aprovação (`src/render.rs`)

- `subject()` não muda; os testes antigos dele continuam valendo.
- As linhas novas saem de uma função única por ferramenta, só para `Agent::Claude`, usada por `content_lines`, `excerpt_lines` e pela conta de `reads_more_than`. Assim notificação, widget, POST de decisão e "Sempre permitir" usam a mesma regra.
- A conta soma os valores mostrados, sem os rótulos, como já faz com patches e argumentos.
- `Write` e `Edit` do Claude: `reads_more_than` passa a contar o assunto mostrado, seja qual for o texto dele (`subject()` devolve o caminho ou o `input` inteiro), e o widget o mostra inteiro até 4.000. O corte do novo conteúdo continua. `excerpt_lines` passa a incluir `Novo conteúdo:`, que hoje só `content_lines` tem.
- O teste `claude_write_and_edit_keep_their_excerpt_and_buttons` é posterior à base da suíte congelada e é atualizado direto. `edit_replace_all_not_shown` é da base; ganha exceção restrita à função e às linhas trocadas, com teste de aceitação e de recusa.

## `config.json` (AJM-09 a AJM-15)

Quando cada programa lê o arquivo: o daemon ao subir, os hooks e o `status` a cada execução, o widget ao abrir e o plugin do opencode a cada envio. A regra passa a ser uma só.

- `Config::try_load` lê os bytes, exige UTF-8, analisa como `serde_json::Value` e valida campo a campo, sem o serde do struct. Um número vale como inteiro quando a parte fracionária é zero. Só `NotFound` conta como arquivo ausente.
- `Config::load` mantém a assinatura e, com arquivo válido, devolve os mesmos valores que `try_load` (para `9000.0`, 9000). O struct não ganha campo.
- O plugin lê os bytes e decodifica com `TextDecoder("utf-8", { fatal: true, ignoreBOM: true })`: `readFileSync(..., "utf8")` troca bytes inválidos em silêncio, e sem `ignoreBOM` o BOM seria descartado. Só `ENOENT` conta como ausente.
- A tabela de casos da spec é um arquivo de fixtures usado pelo teste de Rust e pelo do plugin (AJM-15). O caso sem permissão de leitura é montado pelo próprio teste.
- O daemon sai com o código 78. A unidade ganha `RestartPreventExitStatus=78`, para o systemd não reiniciar um erro que só a edição do arquivo resolve; as outras falhas continuam com `Restart=on-failure`.
- Programas já em execução mantêm a configuração lida ao subir.

## Testes de janela (AJM-16)

Causa, por leitura do código: `gtk4::init` (0.8.2) adquire o `MainContext` padrão e não o solta. A thread de `gtk_test::with_gtk` fica dona dele até o processo acabar. Os quatro testes `#[ignore]` de `x11::tests` rodam fora dessa thread e chamam `watch_state`, que usa `unix_fd_add_local`, e este falha quando o contexto tem outro dono. Por processo separado eles passam.

O arranjo é separado por processo, no script, sem mudar o corpo dos testes, que são da base da suíte congelada. Um processo por teste também evita que uma fonte deixada no contexto por um teste rode na thread do seguinte.

A medir na T1 (nada foi executado para esta spec):

- a mensagem da falha com todos juntos;
- se os quatro sozinhos passam num processo com `--test-threads=1`;
- 20 rodadas do script sem falha.

## Testes com falha rara

| Teste | O que foi verificado no código | Tarefa |
| ----- | ------------------------------ | ------ |
| `bind_uses_loopback_and_configured_port` (`tests/server_api.rs`) | Reserva uma porta, solta e faz `bind` de novo: outro processo pode tomá-la no meio | T2 |
| `daemon_listens_on_loopback_only` (`tests/widget_stream.rs`) | Mesmo padrão | T3 |
| `the_port_stays_reserved_until_the_hook_is_spawned` (`tests/hook_cli.rs`) | A última asserção faz `bind` numa porta já solta | T4 |
| Seis de `hook::tests` (`src/hook.rs`) | `EVENT_TIMEOUT` de 80 ms e `HEALTH_TIMEOUT` de 200 ms também valem nos testes; registrado em `multiagente/tasks.md` (20 de 20 falhas com 0,2 CPU) | T5 |
| `owner_change_close_does_not_dismiss_new_request` | Uma falha registrada no PR 128; usa `sleep` de 50 ms antes da asserção. Causa não confirmada | T6 |
| `hook_malformed_user_prompt_submit_is_silent` | 1 em 33 em `widget-interface/verification.md`; prazo de 2 s. Causa não investigada | T6 |
| `update_installed_newer_than_latest_does_nothing` (`tests/update_cli.rs`) | Falhas registradas nos PRs 123 e 125; o PR 117 deu diretório próprio ao teste. Medir se voltou | T6 |
| `plugin_connection_lost_closes_the_pending` (`tests/agent_opencode.rs`) | 1 falha em 2 rodadas completas; 20 de 20 isolado. Causa não investigada | T6 |

Testes que soltam uma porta e esperam conexão recusada (`agent_cursor`, `status_cli`, `version_cli`, `update_cli`, `agent_opencode_plugin`) têm a mesma janela, sem falha registrada. A T6 mede; `refusing_base()` de `update_cli` é o modelo se algum falhar.

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| Testes da base da suíte congelada não podem mudar de corpo | `dev/frozen-suite.sh` | T2, T3, T4 e T16 reprovam o gate | Exceção restrita às funções e linhas trocadas, com teste de aceitação e de recusa em `tests/frozen_suite_sh.rs` (testes de porta: decisão do Tech Lead; T16: spec aprovada) |
| Cartão mais alto | `widget/src/view.rs` | Mais rolagem e espera da AD-073 | Implementar depois do PR do widget |
| `sentinel update` roda `install` | `src/update/mod.rs` | Um erro no `config.json` não pode impedir atualizar | AJM-13 avisa e segue |

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Onde separar os testes de janela | Script em `dev/` | Não muda teste congelado |
| Exceção na suíte congelada | Restrita às funções e linhas trocadas, com teste de aceitação e de recusa | Decisão técnica do Tech Lead |
| Registro de decisão | AD a numerar na implementação, com o que a spec aprovada fixa e a decisão da exceção | Outro PR em aberto também vai numerar ADs |
