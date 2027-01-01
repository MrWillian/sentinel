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
- `Write` e `Edit` do Claude: `reads_more_than` passa a contar o assunto, e o widget mostra o assunto inteiro até 4.000. O corte do novo conteúdo continua. `excerpt_lines` passa a incluir `Novo conteúdo:`, que hoje só `content_lines` tem.
- O teste `claude_write_and_edit_keep_their_excerpt_and_buttons` é posterior à base da suíte congelada e é atualizado direto. `edit_replace_all_not_shown` é da base e precisa de exceção (P4).

## `config.json` (AJM-09 a AJM-15)

Hoje:

| Programa | Lê | Com arquivo inválido |
| -------- | -- | -------------------- |
| Daemon | uma vez, ao subir | padrões para tudo (7777) |
| Hooks e `status` | a cada execução | padrões para tudo (7777) |
| Widget | uma vez, ao abrir | padrões para tudo (7777) |
| Plugin do opencode | a cada envio | JSON quebrado: 7777. JSON válido: usa `port` como vier, mesmo com outro campo errado |

- `Config::try_load` devolve o motivo; `Config::load` fica como está para não mudar os testes antigos. O struct não ganha campo.
- O plugin repete a mesma regra. Uma tabela de casos única é usada pelo teste de Rust e pelo do plugin (AJM-15).
- O daemon sai com erro. A unidade systemd tem `Restart=on-failure`; a T8 mede o que o `systemctl --user status` mostra depois do limite de reinícios.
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

Testes que soltam uma porta e esperam conexão recusada (`agent_cursor`, `status_cli`, `version_cli`, `update_cli`, `agent_opencode_plugin`) têm a mesma janela, sem falha registrada. A T6 mede; `refusing_base()` de `update_cli` é o modelo se algum falhar.

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| Testes da base da suíte congelada não podem mudar de corpo | `dev/frozen-suite.sh` | T2, T3, T4 e T16 reprovam o gate | Exceção por função e linha, com teste em `tests/frozen_suite_sh.rs` (P4 e P5) |
| Cartão mais alto | `widget/src/view.rs` | Mais rolagem e espera da AD-073 | Implementar depois do PR do widget |
| `sentinel update` roda `install` | `src/update/mod.rs` | Um erro no `config.json` não pode impedir atualizar | AJM-13 avisa e segue |

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Onde separar os testes de janela | Script em `dev/` | Não muda teste congelado |
| Registro de decisão | AD a numerar na implementação, com as respostas de P1 a P5 | Outro PR em aberto também vai numerar ADs |
