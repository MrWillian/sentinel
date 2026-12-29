# Origem da sessão no widget Specification

**Status**: Draft - aguarda a aprovação do dono no PR desta spec
**Approved**: 2026-12-24 - user: "Aprovo; ja mergeei"
**Versão alvo**: 0.6.0, depois da fase 5 da multiagente

## Problem Statement

Com Claude, opencode e Cursor na mesma lista, o cartão não diz de qual agente a sessão é sem o usuário ler um nome em texto, duas sessões do mesmo projeto ficam iguais e nenhum cartão diz há quanto tempo a sessão está no estado. O PRD "Origem da sessão no widget (0.6.0)" (decisões do dono de 23/12 e 24/12) pede o símbolo do agente em todo cartão e uma segunda linha com o workspace e o tempo no estado.

## Goals

- [ ] Com três agentes abertos, o dono aponta o agente de cada cartão sem ler o nome.
- [ ] Duas sessões do mesmo projeto em workspaces diferentes se distinguem pela segunda linha.
- [ ] Todo cartão mostra há quanto tempo a sessão está no estado atual.
- [ ] A memória do widget fica dentro da AD-032 com três agentes e dez sessões.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Símbolo para o ambiente (Orca ou outra ADE) | PRD, decisão 3 |
| Branch e modelo no cartão | PRD, decisão 6 |
| Outros agentes além de Claude, opencode e Cursor | PRD; um agente desconhecido cai no hexágono (ORI-04) |
| Logotipos oficiais dos agentes | Decisão do dono (24/12): símbolos neutros próprios |
| Campo novo de origem no contrato | NF-04 do PRD; o símbolo sai de `agent` |
| Mudar o rótulo nas notificações ou no `sentinel status` | O PRD só trata do widget |
| Personalizar símbolos ou cores | PRD, fora do escopo |
| Subir a versão para 0.6.0 | Fica para a release |

---

## Assumptions & Open Questions

As linhas com `n` são decisões tomadas nesta spec que o dono confirma ou troca ao aprovar o PR.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Fonte do símbolo | O campo `agent` de `SessionInfo`; nome em texto de uma tabela de agentes no widget | Tech Lead; NF-04 | y - Tech Lead |
| Origem do nome do workspace | Campo opcional `workspace` em `GET /v1/sessions`, resolvido pelo daemon com uma consulta ao CLI do Orca por sessão | Tech Lead | y - Tech Lead |
| Formato do tempo | O `format_elapsed` de hoje: `agora` abaixo de 1 min, `2 min`, `1 h`, `1 h 5 min` | Tech Lead pede o formato curto, e ele já existe no widget | y - Tech Lead |
| Tempo em `Terminou` | Conta desde `state_since` até o cartão expirar (2 min expandido, AD-043) e some junto | Proposta do PM no PRD | n - **a confirmar pelo dono no PR** |
| Posição do tempo | Na segunda linha, depois do workspace. O mockup "origem v2" o desenha à direita do nome | O ORI-06 pede o tempo na segunda linha e é posterior ao desenho | n - a confirmar pelo dono no PR |
| Posição do nome do agente em texto | Na linha do nome, como o rótulo de hoje. O mockup o desenha na segunda linha | O ORI-02 pede "junto ao símbolo", e a segunda linha fica livre para o workspace em 340 px | n - a confirmar pelo dono no PR |
| Onde o símbolo fica | No lugar do quadrado do ícone de estado, com um ponto na cor do estado no canto | Mockup "origem v2", aprovado pelo dono em 23/12 | n - a confirmar pelo dono no PR |
| Prefixo da segunda linha | `workspace <nome>` ou `projeto <nome>` | Mockup "origem v2" | n - a confirmar pelo dono no PR |
| Linha `<Estado> · <tempo>` dos cartões sem trecho de saída | Deixa de ser desenhada: o estado está no título do grupo e no ponto, e o tempo na segunda linha | Evita o mesmo tempo duas vezes no cartão | n - a confirmar pelo dono no PR |
| Cartão de pedido de permissão | Símbolo na faixa âmbar; na segunda linha só o workspace ou projeto; o tempo continua na faixa | A faixa já mostra o tempo, como no mockup | n - a confirmar pelo dono no PR |
| Atraso do tempo exibido | Até 59 s: um relógio de 60 s redesenha o widget | NF-02 limita a uma atualização por minuto | n - a confirmar pelo dono no PR |
| Workspace renomeado no Orca | O cartão mantém o nome lido até a sessão sair da lista | Uma consulta por sessão | y - Tech Lead |
| Sessão do opencode | Nunca tem workspace; mostra o projeto | A AD-067 diz que o opencode não manda origem | n - a confirmar pelo dono no PR |
| Pílula recolhida | Continua como no v3 (ícone do app, âmbar com pedido pendente), sem símbolo de agente | Decisão do dono em 24/12; substitui o texto do ORI-12 no PRD | y - dono, 2026-12-24 |

**Open questions:** none - as linhas `n` têm um default escrito e são confirmadas na aprovação.

---

## User Stories

As provas com `::tests::` rodam em `dev/cargo test --workspace --all-targets`. `walk` é a conferência da captura gerada por `--capture`, sem usar a tela do dono.

### P1: Símbolo do agente ⭐ MVP

**User Story**: Como dev com mais de um agente, quero reconhecer o agente de cada cartão pelo símbolo.

**Why P1**: É o problema central do PRD.

**Acceptance Criteria**:

1. WHILE uma sessão está listada THEN o cartão dela SHALL mostrar o símbolo do agente na frente do nome, também quando há um agente só (ORI-01). Prova: `model::tests::every_card_has_a_symbol_even_with_one_agent`.
2. WHILE a lista tem dois ou mais agentes distintos THEN o cartão SHALL mostrar o nome do agente em texto junto ao símbolo (ORI-02). Prova: `model::tests::label_shows_with_two_agents` (existente).
3. WHILE a lista tem um agente conhecido só THEN o cartão SHALL NOT mostrar o nome do agente em texto (ORI-02). Prova: `model::tests::label_hidden_with_one_agent` (existente).
4. The símbolo SHALL depender só do agente: a mesma sessão com e sem workspace do Orca tem o mesmo símbolo (ORI-03). Prova: `model::tests::symbol_depends_only_on_the_agent`.
5. The widget SHALL desenhar anel para `claude`, triângulo para `cursor` e colchetes para `opencode` (ORI-04). Prova: `agents::tests::each_known_agent_has_its_shape`.
6. IF o `agent` da sessão não está na tabela do widget THEN o cartão SHALL mostrar o hexágono e o valor de `agent` em texto, mesmo com um agente só (ORI-04). Prova: `model::tests::unknown_agent_shows_the_hexagon_and_its_name`.
7. The símbolo SHALL ter como nome acessível e como dica o nome do agente, por exemplo `opencode` (ORI-05). Prova: `model::tests::symbol_name_is_the_agent_name`; walk da dica.
8. The widget SHALL distinguir os agentes pela forma além da cor (ORI-05). Prova: `agents::tests::each_known_agent_has_its_shape`; walk em escala de cinza.
9. The widget SHALL desenhar o símbolo a partir do SVG do tema em uso, claro ou escuro, para os quatro símbolos (NF-03). Prova: `agents::tests::every_symbol_decodes_in_both_themes`; walk nos dois temas.
10. WHEN o tema do sistema muda com o widget aberto THEN o widget SHALL redesenhar os símbolos no tema novo (NF-03). Prova: walk.
11. The símbolo SHALL manter contraste de pelo menos 3:1 (WCAG 1.4.11) com a faixa em que é desenhado, nos dois temas, sem mudar o desenho (ORINF-05). Prova: `agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes`; `agents::tests::the_dark_band_variant_keeps_the_drawing`.

**Independent Test**: Gerar `--capture origem-expandido-escuro` e `origem-expandido-claro`: três agentes, três formas, nome em texto em cada cartão.

---

### P1: Segunda linha: workspace ou projeto e tempo ⭐ MVP

**User Story**: Como dev, quero ver onde a sessão roda e há quanto tempo ela está no estado, para escolher qual atender primeiro.

**Why P1**: Separa duas sessões do mesmo projeto.

**Acceptance Criteria**:

1. WHILE uma sessão fora de um pedido de permissão está listada THEN o cartão SHALL ter uma segunda linha com o workspace ou projeto e o tempo no estado, no formato `<lugar> · <tempo>` (ORI-06). Prova: `model::tests::second_line_has_place_and_time`.
2. WHERE a resposta traz `workspace` THEN a segunda linha SHALL mostrar `workspace <nome>` (ORI-07). Prova: `model::tests::place_is_the_orca_workspace`.
3. IF a resposta não traz `workspace` THEN a segunda linha SHALL mostrar `projeto <basename do cwd>` (ORI-07). Prova: `model::tests::place_falls_back_to_the_cwd_basename`.
4. IF não há `workspace` e o `cwd` é vazio THEN a segunda linha SHALL mostrar só o tempo (ORI-07). Prova: `model::tests::second_line_without_cwd_is_only_the_time`.
5. The tempo SHALL ser contado desde `state_since` e mostrado como `agora`, `2 min`, `1 h` ou `1 h 5 min` (ORI-08). Prova: `model::tests::elapsed_uses_the_short_format`.
6. WHEN o estado da sessão muda THEN o tempo SHALL recomeçar do novo `state_since` (ORI-08). Prova: `model::tests::elapsed_restarts_when_the_state_changes`.
7. WHILE um cartão de `Terminou` está listado THEN o tempo SHALL continuar contando, e WHEN o cartão expira THEN o tempo SHALL sair junto com ele (ORI-08). Prova: `model::tests::done_time_counts_until_the_card_expires`.
8. The segunda linha SHALL NOT trazer branch nem modelo (ORI-09). Prova: `model::tests::second_line_is_only_place_and_time`.
9. IF o nome do workspace, do projeto ou da sessão não cabe THEN o widget SHALL cortá-lo com `…` numa linha só, sem cortar o tempo (ORI-10). Prova: walk de `origem-nome-longo`.
10. The cartão com a segunda linha SHALL caber nos 340 px de largura do widget (ORI-10). Prova: `view::tests::cards_with_long_names_stay_within_340_px` (`--ignored`, no host); walk de `origem-nome-longo`.
11. WHILE uma sessão está em `Terminou` THEN o cartão compacto SHALL mostrar o símbolo e a segunda linha (ORI-11). Prova: `model::tests::done_card_has_symbol_and_second_line`; walk.
12. WHILE uma sessão pede permissão THEN o cartão de pedido SHALL mostrar o símbolo na faixa e `<lugar>` sob o nome da sessão, mantendo o tempo na faixa (ORI-01, ORI-06). Prova: `model::tests::request_card_has_symbol_and_place`; walk.

**Independent Test**: Duas sessões do mesmo projeto em workspaces diferentes aparecem com segundas linhas diferentes; uma sessão de fora do Orca aparece com `projeto <nome>`.

---

### P1: Nome do workspace no contrato ⭐ MVP

**User Story**: Como widget, preciso do nome legível do workspace sem chamar o Orca eu mesmo.

**Why P1**: Sem ele o ORI-07 não se cumpre.

**Acceptance Criteria**:

1. WHERE a sessão tem origem `orca` e o CLI do Orca responde THEN `GET /v1/sessions` SHALL trazer `workspace` com o `displayName` do worktree (ORI-07). Prova: `workspace_is_listed_from_the_orca_origin` (`tests/workspace.rs`).
2. WHEN a mesma sessão manda vários eventos com o mesmo `ORCA_WORKTREE_ID` THEN o daemon SHALL chamar o CLI do Orca uma vez só (ORI-07, NF-01). Prova: `several_events_query_orca_once`.
3. IF a sessão não tem origem THEN o daemon SHALL NOT chamar o CLI do Orca, e a resposta SHALL NOT ter o campo `workspace` (ORI-07). Prova: `session_without_origin_has_no_workspace_and_no_query`.
4. IF o CLI do Orca não existe, falha, passa de 5 s ou não devolve `displayName` THEN a resposta SHALL NOT ter o campo `workspace`, e o daemon SHALL NOT repetir a consulta para essa sessão e esse worktree (ORI-07). Prova: `failed_lookup_leaves_the_field_absent_and_is_not_retried`.
5. WHILE o CLI do Orca não respondeu THEN o daemon SHALL responder ao evento do hook sem esperar por ele (ORI-07). Prova: `events_do_not_wait_for_the_orca_cli`.
6. WHEN o nome do workspace chega depois do primeiro cartão THEN o daemon SHALL publicar a sessão atualizada no stream (ORI-07). Prova: `stream_publishes_the_workspace_when_it_arrives`.
7. WHEN o `ORCA_WORKTREE_ID` da sessão muda THEN o daemon SHALL descartar o nome antigo e consultar o novo uma vez (ORI-07). Prova: `changed_worktree_is_queried_again`.
8. IF o widget recebe uma resposta sem `workspace` THEN ele SHALL aceitá-la (ORI-07). Prova: `protocol::tests::sessions_json_without_workspace_still_parses`.
9. The contrato SHALL ganhar só o campo opcional `workspace`, sem campo de origem (NF-04). Prova: `protocol::tests::sessions_json_adds_only_the_workspace_field`.
10. WHEN o daemon recebe SIGINT/SIGTERM durante uma consulta travada ao CLI do Orca THEN ele SHALL encerrar em menos de 1 s, cancelar a consulta e matar o grupo de processos do filho (ORINF-06). Prova: `tests/orca_query_shutdown.rs` `ctrl_c_during_a_hung_orca_query_exits_under_one_second_and_kills_the_group`; `focus::tests::a_cancelled_workspace_query_kills_the_process_group`.
11. The consulta ao CLI do Orca SHALL matar o grupo de processos do filho no timeout e no encerramento, sem deixar filho em segundo plano (ORINF-06). Prova: `focus::tests::a_workspace_query_past_its_limit_leaves_no_process_behind`; `focus::tests::a_cancelled_workspace_query_kills_the_process_group`.

**Independent Test**: Com um CLI falso no `ORCA_CLI_BIN_DIR`, cinco eventos de uma sessão geram uma linha no log do CLI e o `GET /v1/sessions` traz o nome.

---

### P1: Atualização do tempo sem acordar à toa ⭐ MVP

**User Story**: Como dono, quero o tempo certo sem o widget gastar CPU.

**Why P1**: NF-02 e AD-032.

**Acceptance Criteria**:

1. WHILE o widget está expandido com ao menos um cartão THEN o tempo SHALL ser atualizado por um relógio de 60 s, no máximo uma vez por minuto (NF-02). Prova: `model::tests::clock_ticks_once_a_minute_with_a_visible_card`; walk do log.
2. WHILE o widget está recolhido THEN o widget SHALL NOT ter relógio de tempo armado (NF-02). Prova: `model::tests::clock_stops_when_collapsed`.
3. IF não há cartão visível THEN o widget SHALL NOT ter relógio de tempo armado (NF-02). Prova: `model::tests::clock_stops_without_cards`.
4. WHEN a consulta de integrações de 30 s devolve a mesma lista THEN o widget SHALL NOT redesenhar (NF-02). Prova: `model::tests::unchanged_integrations_ask_no_redraw`.

**Independent Test**: Expandido e parado por 3 minutos, o tempo avança e o log de redesenho tem no máximo 3 linhas; recolhido, nenhuma.

---

### P1: Pílula recolhida sem mudança ⭐ MVP

**User Story**: Como dono, quero a pílula recolhida como está.

**Why P1**: Decisão do dono em 24/12: o símbolo do agente fica só nas linhas das sessões.

**Acceptance Criteria**:

1. The pílula recolhida SHALL continuar como no v3, com o ícone do app e âmbar só com pedido pendente (ORI-12). Prova: `model::tests::pill_is_amber_only_with_a_pending_request` e `style_tests::style_css_has_the_v3_classes_and_request_glow` (existentes).
2. The pílula recolhida SHALL NOT mostrar o símbolo de agente nenhum: com três agentes ela é igual à de um agente só nos mesmos estados (ORI-12). Prova: `model::tests::pill_does_not_change_with_the_agent`.

**Independent Test**: Recolher o widget com três agentes: a pílula é a de hoje.

---

### P2: Memória dentro da AD-032

**User Story**: Como dono, quero o widget leve com símbolos e segunda linha.

**Why P2**: É gate da release, não muda o que se vê.

**Acceptance Criteria**:

1. WHEN o widget roda no modo leve (cairo), no tamanho inicial, com dez sessões de três agentes THEN `measurements.md` SHALL registrar a mediana de 5 rodadas com Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB (NF-01). Prova: walk de `measurements.md`.

**Independent Test**: Abrir `measurements.md`.

---

## Edge Cases

- IF duas sessões têm o mesmo nome de projeto THEN o nome do cartão SHALL continuar com o sufixo de hoje, e a segunda linha SHALL mostrar o workspace de cada uma. Prova: `model::tests::same_project_sessions_keep_the_suffix_and_show_each_workspace`.
- IF o `displayName` traz caracteres de controle ou invisíveis THEN o daemon SHALL escapá-los com `render::visible`, como faz com o nome da sessão. Prova: `workspace_name_is_escaped_like_the_session_name`.
- IF o `displayName` passa de 120 caracteres visíveis THEN o daemon SHALL cortá-lo em até 120, sem partir um escape. Prova: `workspace_name_is_capped_at_120_visible_chars`.
- IF o `displayName` é vazio ou só espaços THEN o daemon SHALL tratá-lo como ausente. Prova: `blank_workspace_name_is_absent`.
- IF a sessão sai da lista antes de o CLI responder THEN o daemon SHALL descartar o resultado. Prova: `workspace_of_a_gone_session_is_discarded`.
- IF `agent` chega vazio THEN o widget SHALL tratá-lo como `claude`. Prova: `agents::tests::empty_agent_is_claude`.

---

## Requirement Traceability

`ORI-01` a `ORI-12` são os do PRD. `ORINF-01` a `ORINF-04` são os `NF-01` a `NF-04` do PRD, com prefixo como na multiagente; `ORINF-05` e `ORINF-06` vêm das revisões do Tech Lead de 2026-12-26.

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| ORI-01 | P1: Símbolo; P1: Segunda linha | Tasks | Done |
| ORI-02 | P1: Símbolo | Tasks | Done |
| ORI-03 | P1: Símbolo | Tasks | Done |
| ORI-04 | P1: Símbolo | Tasks | Done |
| ORI-05 | P1: Símbolo | Tasks | Done |
| ORI-06 | P1: Segunda linha | Tasks | Done |
| ORI-07 | P1: Segunda linha; P1: Contrato | Tasks | Done |
| ORI-08 | P1: Segunda linha | Tasks | Done |
| ORI-09 | P1: Segunda linha | Tasks | Done |
| ORI-10 | P1: Segunda linha | Tasks | Done |
| ORI-11 | P1: Segunda linha | Tasks | Done |
| ORI-12 | P1: Pílula | Tasks | Done |
| ORINF-01 | P2: Memória; P1: Contrato | Tasks | Done |
| ORINF-02 | P1: Atualização do tempo | Tasks | Done |
| ORINF-03 | P1: Símbolo | Tasks | Done |
| ORINF-04 | P1: Contrato | Tasks | Done |
| ORINF-05 | P1: Símbolo | Tasks | Done |
| ORINF-06 | P1: Contrato | Tasks | Done |

**Coverage:** 18 total, 18 mapped to tasks, 0 unmapped.

---

## Differences from the source

O desenho "origem v2" do PD (aprovado em 23/12) e a prévia dos símbolos ficam fora do repositório. O que a implementação precisa deles está em `design.md`.

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| Tempo à direita do nome | Tempo na segunda linha (ORI-06) | n - a confirmar no PR |
| Nome do agente na segunda linha | Nome do agente na linha do nome (ORI-02) | n - a confirmar no PR |
| Símbolo de 34 px | Símbolo de 32 px, na grade de 4 px do `style.css` | n - a confirmar no PR |
| Símbolos provisórios (letra, triângulo, colchetes) | Os SVGs neutros finais do PD | y - PRD, decisão 7 |
| Pílula com o avatar do agente | O ícone do app, como no v3, sem símbolo de agente (ORI-12) | y - dono, 2026-12-24 |

## Sources

- PRD "Origem da sessão no widget (0.6.0)", local, fora do git - requisitos ORI-01 a ORI-12, NF-01 a NF-04 e decisões do dono.
- Mockup "origem v2" do PD, fora do git, não vinculante nos pontos da tabela acima.
- Os oito SVGs em `widget/assets/simbolo-<agente>-<tema>.svg`, do PD.
- `.specs/features/multiagente/{spec,design,tasks}.md` - o contrato `SessionInfo`.
- `.specs/STATE.md` - AD-032, AD-043, AD-048, AD-051, AD-058, AD-067, AD-068.

---

## Success Criteria

- [ ] Teste manual do dono com três agentes: aponta o agente de cada cartão sem ler o nome.
- [ ] Duas sessões do mesmo projeto se distinguem pela segunda linha.
- [ ] Nenhum cartão sem tempo no estado.
- [ ] `measurements.md` dentro da AD-032.
