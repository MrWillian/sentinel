# Sessões de outros agentes Specification

**Status**: Aprovado (dono, 2026-12-20); emendado com o resultado do spike (AD-065, dono, 2026-12-20)
**Approved**: 2026-12-20 - user: "Aprovo; você mergeia" (item 157, passado pelo coordenador)

## Problem Statement

O Sentinel só enxerga o Claude Code. Quem usa o opencode ou o Cursor CLI junto com o Claude olha um terminal por agente para saber quem terminou, quem espera e quem pede permissão, e o widget deixa de ser o painel único. O PRD "Sessões de outros agentes no Sentinel (0.5.0)", aprovado pelo dono em 20/12, pede sessões de mais de um agente no widget e nas notificações, cada uma com o nome do agente; aprovar e negar pelo Sentinel onde o agente deixa (opencode); só observar onde não deixa (Cursor CLI). O Claude não pode mudar de comportamento.

## Goals

- [ ] Um spike (T1) escreve o que o Cursor faz com o hook atual, como o servidor do opencode v2 autentica e qual o `comm` real dos processos, e termina em `Decisão: seguir` ou `Decisão: voltar ao dono`.
- [ ] O núcleo agnóstico de agente entra sem mudar o Claude: a suíte que existe hoje passa, e nenhum teste existente muda além de acrescentar o campo novo aos literais de struct que ele monta (regra checada por `dev/frozen-suite.sh`).
- [ ] No opencode o dono aprova, nega e "sempre permite" pelo widget e pela notificação, e as perguntas do agente aparecem como `Esperando você`.
- [ ] No Cursor CLI o dono vê `Rodando` e `Terminou`, consegue `Abrir` e nunca vê um botão que não funciona.
- [ ] `install` e `update` integram os agentes detectados sem perguntar, e nunca apagam nem reordenam hooks e plugins de terceiros.
- [ ] A memória do widget fica dentro da AD-032 com três agentes e dez sessões.

## Out of Scope

Explicitamente fora. Documentado para evitar crescimento do escopo.

| Feature | Reason |
| ------- | ------ |
| Aprovar e negar pelo Cursor (CLI e editor) | Decisão do dono (AD-057): o Cursor entra só observando. Só volta se o spike mostrar que dá para não pedir o que o Cursor já libera, e então por uma decisão nova do dono |
| Cursor editor (IDE) em qualquer modo | PRD, fora do escopo |
| Depender do Orca como fonte de eventos | O produto serve a quem não usa o Orca (PRD, premissa 3) |
| Aprovar em sessão cujo agente não aceita resposta de fora | PRD, fora do escopo |
| Outros agentes além de Claude, opencode e Cursor CLI | PRD, fora do escopo |
| opencode v1 | A integração cobre só a v2 (PRD) |
| Windows e macOS | O produto é Linux hoje |
| Mudar a política de permissão de qualquer agente | O Sentinel só repassa a resposta do usuário |
| Inferir `Esperando você` no Cursor a partir do texto do fim de turno | Decisão do dono (AD-057) |
| Renomear `claude_pid`, `claude_starttime` e `Session.claude` no código | O núcleo só acrescenta (design.md, Tech Decisions): renomear mudaria linhas de teste que não são só um campo acrescentado, e AGE-17 só aceita essa edição |
| Subir a versão para 0.5.0 | Fica para a release, fora desta spec |
| Implementar como parte desta spec | Esta spec só planeja; a implementação pode começar a partir de 2026-12-20 (AD-064, que substitui a janela de 24/12 do AD-057) |

---

## Assumptions & Open Questions

Todas as linhas estão confirmadas: vêm do PRD aprovado, das decisões do dono em 20/12 (AD-057 e AD-063), da revisão do Dev Sênior ou do código. As cinco que estavam abertas estão em "Decisões do dono", no fim.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Ordem das entregas | spike, núcleo, opencode, Cursor | Decisão do dono, 2026-12-20 (AD-057) | y - dono, 2026-12-20 |
| Cursor | Só observando; a frase `Só observação neste agente` sempre visível | Decisão do dono, 2026-12-20 (AD-057) | y - dono, 2026-12-20 |
| Fim de turno do Cursor | Sempre `Terminou`, qualquer que seja o `status` do `stop` (`completed`, `aborted`, `error`) | Decisão do dono, 2026-12-20 (AD-057) | y - dono, 2026-12-20 |
| Quando a implementação começa | A partir de 2026-12-20, sem janela de espera | Decisão do dono, 2026-12-20 (AD-064, substitui a janela de 24/12 do AD-057) | y - dono, 2026-12-20 (AD-064) |
| Rótulo do agente | Escondido enquanto as sessões listadas são de um agente só; aparece em todos os cartões a partir do segundo agente distinto na lista. `Claude Code` aparece como `Claude`, o opencode como `opencode`, o Cursor como `Cursor` | PRD, premissa 5; o PRD não nomeia o rótulo do Claude | y - PRD |
| `opencode2` | É o mesmo programa; o rótulo e o agente são `opencode` | PRD AGE-05; discovery (mesmo ELF, v2.6.5) | y - PRD |
| Estados do Claude | O hook do Claude e o modelo de estados (`Phase::after_event`) não mudam. Os adaptadores novos traduzem para o vocabulário de eventos de hoje (`Stop`, `UserPromptSubmit`, `Notification`, `PermissionRequest`) | Mantém o Claude igual e a suíte intacta (AD-058) | y - código |
| Comunicação | Só `127.0.0.1` com token, como hoje | PRD, NF-02; AD-004 | y - PRD |
| Escolha gravada do install | Guarda `include` (de `--agent`) e `skip` (de `--skip-agent`); o conjunto aplicado é detectados mais `include`, menos `skip` | O PRD pede "integra os detectados" e "o update reaplica a mesma escolha"; este é o único modelo que cumpre as duas frases | y - dono, 2026-12-20 (AD-063a) |
| `--agent` de agente não detectado | Integra mesmo assim, sem erro: o dono pediu | O PRD diz que o `install` não toca no agente não instalado só no caminho padrão | y - dono, 2026-12-20 (AD-063b) |
| `--skip-agent claude` | Rejeitado com erro de uso: o Claude é o produto base | O PRD só fala dos agentes novos | y - dono, 2026-12-20 (AD-063c) |
| Aviso de integração quebrada (AGE-13) | Uma linha no cabeçalho do widget expandido (`Integração <agente>: eventos não reconhecidos`) e o ícone da pílula inalterado | O PRD deixa "cabeçalho ou pílula"; o cabeçalho não mexe nos contadores nem na pílula (AD-051) | y - dono, 2026-12-20 (AD-063d) |
| Edição de testes existentes | Permitida só para acrescentar o campo novo a um literal de struct que o teste monta (`PermissionBody`, `EventBody`, `SessionInfo`, `PendingInfo`, `Target`) e, como exceção estreita da T2, os cinco testes de `tests/install.rs` da lista fechada caminho:fn aceitos somente quando o corpo é igual ao de referência em `ebe9101`; `dev/frozen-suite.sh` compara o corpo de cada teste e helper de teste por nome e só aceita essas duas formas | O acréscimo de um campo quebra a compilação dos literais de teste que listam todos os campos; a revisão do Dev Sênior pediu a regra escrita e checável; o PR 91 da main alterou cinco testes de `tests/install.rs` antes da fase 2 | y - revisão do Dev Sênior, 2026-12-20; ajuste do baseline em 2026-12-22 |
| Aprovação do opencode, quem responde ao servidor | O plugin responde pelo `ctx.permission.reply` dele (caminho A); o Sentinel nunca lê a senha do servidor | Resultado do T1 (AD-060, AD-065) | y - T1 |
| Opencode sem servidor acessível para responder | Se o T1 mostrar que não há caminho de resposta, o opencode entra só observando e o T1 termina em `Decisão: voltar ao dono` | Não prometer o que não dá para garantir | y - dono, 2026-12-20 (AD-063e) |
| Hook do Claude dentro do Cursor | O hook do Claude ignora o payload que traz `cursor_version` (o `session_id` também vem, então não serve de sinal) | T1; PRD, risco; AGE-19 | y - T1 |
| `node` na imagem de desenvolvimento | A T21 acrescenta o `node` a `dev/Dockerfile` para testar o plugin do opencode; a CI usa a mesma imagem. É dependência só de desenvolvimento e de CI: o binário do Sentinel e quem instala não precisam de `node`. Fica anotada no README | Revisão do Dev Sênior, 2026-12-20 | y - revisão do Dev Sênior |
| Processo do Cursor | Reconhecido pela `cmdline` (`…/cursor-agent/versions/<v>/index.js`) e pelo `starttime`; `comm`, `exe` e `environ` não servem | T1: o Cursor nega `exe` e `environ` (AD-065) | y - dono, 2026-12-20 |
| `Abrir` e vida da sessão no opencode | Worktree pelo diretório; fora do Orca, mostrar diretório e comando; o processo da sessão é o servidor compartilhado | T1: um servidor atende todos os terminais (AD-065) | y - dono, 2026-12-20 |
| Execução do opencode interrompida ou com falha | Aparece como `Terminou`, como o `stop` do Cursor com `aborted` e `error` | T1: negar um pedido termina em `session.execution.interrupted`; sem isso a sessão ficaria `Rodando` | y - default do autor, a confirmar no review |
| Aviso de integração, quando some | Some quando chega um evento reconhecido do mesmo agente depois do não reconhecido; sem isso fica até o daemon reiniciar. Um agente desconhecido aparece sempre como `desconhecido` | A revisão pediu a regra escrita; o evento reconhecido mostra que o formato voltou. O nome livre do corpo nunca chega ao widget | y - revisão do Dev Sênior pediu a regra; default do autor |
| Testes | Contratos com payloads reais por versão de agente, sem rede real (só um servidor falso em `127.0.0.1` dentro do teste) e nada na sessão gráfica do dono | Pedido do dono; NF-05 | y - pedido do dono, 2026-12-20 |
| Segredos | Fixtures sanitizadas: o valor de qualquer senha ou chave é trocado por `REDACTED` antes de entrar no repositório | NF-01; pedido do dono | y - pedido do dono, 2026-12-20 |

**Open questions:** none - all resolved.

---

## User Stories

### P1: Spike da etapa 0 ⭐ MVP

**User Story**: Como dono, quero saber antes de qualquer implementação o que o Cursor faz com o hook atual, como o servidor do opencode v2 autentica e qual o `comm` real dos processos, para decidir se a feature segue.

**Why P1**: O PRD põe a etapa 0 como gate: as premissas do Cursor e do opencode vêm de leitura de docs e de inferência, e o design depende delas.

**Acceptance Criteria**:

1. WHEN o spike roda THEN `spike.md` SHALL registrar o payload que o hook atual `sentinel hook` recebe quando roda dentro do Cursor CLI (nomes dos campos, se `session_id` vem, qual evento) e o que o hook faz com ele hoje (AGE-15).
2. WHEN o spike roda THEN `spike.md` SHALL registrar o esquema de autenticação do servidor do opencode v2 (tipo e nome do cabeçalho, onde a credencial vive, sem o valor) e qual cliente consegue responder a uma permissão: o plugin ou só o processo de fora (AGE-15).
3. WHEN o spike roda THEN `spike.md` SHALL registrar o `comm` real, lido em `/proc/<pid>/comm`, e o caminho do executável, lido em `/proc/<pid>/exe`, dos processos de `claude`, `opencode`, `opencode2`, `cursor-agent` e `agent` (AGE-15).
4. WHEN o spike roda THEN `spike.md` SHALL registrar se o Cursor CLI evita pedir aprovação do que ele já libera sozinho, para o dono decidir sobre aprovar pelo Cursor depois (AGE-15).
5. The `spike.md` SHALL terminar com exatamente uma linha `Decisão: seguir` ou `Decisão: voltar ao dono` (AGE-15).
6. IF `spike.md` não termina em `Decisão: seguir` THEN nenhuma task depois da T1 SHALL começar (AGE-15).
7. IF o spike precisa do display real, do ponteiro do dono, de rede além de `127.0.0.1` ou de abrir uma sessão do agente no Orca do dono THEN o worker SHALL parar e pedir o OK antes de seguir (AGE-16).
8. The `spike.md` SHALL NOT conter o valor de nenhuma senha, chave ou token (AGE-16, AGENF-01).

**Independent Test**: Abrir `spike.md`: as três respostas, a observação sobre a aprovação do Cursor, a linha de decisão e nenhum segredo.

---

### P1: Núcleo agnóstico de agente ⭐ MVP

**User Story**: Como dono, quero que cada sessão saiba de qual agente é e que o widget e as notificações mostrem isso, sem mudar nada para quem só usa o Claude.

**Why P1**: É a base das duas integrações e o maior risco de regressão (PRD, etapa 1).

**Acceptance Criteria**:

1. The system SHALL passar a suíte de testes que existe em `f5a276e` ao fim da fase do núcleo e ao fim de cada fase depois dela, sem remover nem renomear nenhum teste e sem alterar o corpo de nenhum teste ou helper de teste em `tests/`, `src/**` e `widget/src/**`, com duas únicas exceções: uma linha acrescentada que só dá valor a um campo novo de um literal de struct (`agent`, `agent_pid`, `agent_starttime`, `can_decide`, `observe_only`, `observe_reason`; e `generation_id`, este só como a linha `generation_id: None,` nos literais antigos de `src/eventlog.rs` e `src/render.rs`, exceção registrada em 2026-12-24 por decisão do Tech Lead para o dedup do `Stop` do Cursor por `generation_id`, com o campo `Option`, omitido no JSON quando `None`, para o contrato e o log do Claude e do opencode ficarem iguais) e a exceção estreita caminho:fn da lista fechada da T2 (os cinco testes de `tests/install.rs`), aceita somente quando o corpo no HEAD for igual ao corpo de referência em `ebe9101` (AGE-17).
2. WHEN o corpo de `POST /v1/permission` ou de `POST /v1/event` chega sem o campo `agent` THEN o daemon SHALL tratar a sessão como do agente `claude` (AGE-02).
3. WHEN o corpo traz `agent` com um agente conhecido THEN `GET /v1/sessions` SHALL listar esse valor em `agent` na sessão (AGE-01).
4. IF o corpo traz um `agent` desconhecido THEN o daemon SHALL responder `400`, não criar sessão e registrar o evento como não reconhecido sob o nome fixo `desconhecido`, sem gravar o texto que veio no corpo em `/v1/integrations`, no `status` nem no widget (AGE-13).
5. WHEN o corpo traz `agent_pid` ou `claude_pid` THEN o daemon SHALL guardar o pid e o `starttime` da sessão, preferindo `agent_pid` quando os dois vêm (AGE-02).
6. WHILE o processo do agente de uma sessão não existe mais no `/proc` ou o `starttime` mudou THEN o daemon SHALL expirar a sessão no prazo de hoje, para qualquer agente; no opencode o processo é o servidor, compartilhado entre terminais, e a sessão de um terminal fechado SHALL expirar pelo prazo de inatividade (AGE-18).
7. WHERE o agente da sessão não aceita resposta de fora THEN `GET /v1/sessions` SHALL trazer `observe_only: true` e `observe_reason` com o motivo em linguagem simples (AGE-03).
8. IF um agente que não aceita resposta de fora envia um pedido de permissão THEN o daemon SHALL responder sem decisão, não criar pendência e não mudar o estado da sessão para `pede_permissao` (AGE-04).
9. WHILE as sessões listadas são de dois ou mais agentes distintos THEN o widget SHALL mostrar o rótulo do agente em cada cartão e em cada linha de `Terminou` (AGE-01).
10. WHILE as sessões listadas são de um agente só THEN o widget SHALL esconder o rótulo do agente (AGE-01).
11. WHILE as sessões listadas são de dois ou mais agentes distintos THEN o título e o corpo da notificação de um pedido ou de um `Terminou` SHALL incluir o nome do agente (AGE-01).
12. WHILE uma sessão é `observe_only` THEN o cartão dela SHALL mostrar a linha `Só observação neste agente` e SHALL NOT mostrar os botões `Aprovar` e `Negar` (AGE-03).
13. WHEN o ponteiro para sobre o rótulo do agente de uma sessão `observe_only` THEN o widget SHALL mostrar o `observe_reason` dela (AGE-03).
14. WHILE há sessões `observe_only` THEN o contador `Rodando` e o `Terminou` SHALL incluí-las, e o contador âmbar SHALL NOT contá-las (AGE-04).
15. WHEN o agente de uma sessão passa a aceitar resposta de fora (`observe_only` vira `false` num `GET /v1/sessions` seguinte) THEN o cartão SHALL deixar de mostrar a linha e passar a mostrar os botões quando houver pedido, sem ação do usuário (AGE-03).
16. WHEN `Abrir` é usado numa sessão do Claude ou do Cursor THEN o daemon SHALL retomar com o comando do agente da sessão (`claude --resume <id>` ou `agent --resume <id>`), seguindo a regra de origem de hoje: sessão do Orca abre no Orca, sessão de fora como hoje; a sessão do opencode segue o critério 12 da história dele (AGE-09).
17. The resumo da sessão de qualquer agente SHALL seguir a regra de `PRD Resumo da sessao limpo`: sem `NO_REPLY` e sem quebras de linha cruas, e sem resumo quando o agente não fornece texto (AGE-12). Decisão do Tech Lead (PR 105): um `Terminou` sem texto notifica `Turno encerrado.` em qualquer agente, com o mesmo título e as mesmas regras de supressão e agrupamento; o cartão do opencode e do Cursor continua sem resumo.
18. IF um adaptador de agente recebe um evento que não reconhece THEN o daemon SHALL registrar o agente e a hora do primeiro evento não reconhecido, e `GET /v1/integrations` SHALL listá-lo, sem criar um cartão por sessão (AGE-13).
19. WHILE um agente tem eventos não reconhecidos THEN `sentinel status` SHALL imprimir `integração <agente>: eventos não reconhecidos desde <data/hora>` e o widget expandido SHALL mostrar um aviso no cabeçalho, uma linha por agente (AGE-13).
20. IF o evento não reconhecido traz uma sessão identificável THEN o cartão dela SHALL manter o último estado conhecido (AGE-13).
21. IF o daemon está fora do ar THEN `sentinel hook` de qualquer agente SHALL sair com código 0 e sem escrever na saída, e o agente SHALL seguir o fluxo próprio dele (AGE-14).
22. The daemon SHALL NOT escrever no log, no `events.jsonl`, na pílula ou num cartão o valor de uma credencial de agente (AGENF-01).
23. IF uma rota de agente é chamada sem o token THEN o daemon SHALL responder `401` (AGENF-02).
24. WHEN o daemon ou o hook procura o processo do Cursor THEN o `procinfo` SHALL aceitar só o processo que tem na `cmdline` um argumento terminado em `/cursor-agent/versions/<v>/index.js`, com o `starttime` de `/proc/<pid>/stat`, sem ler `environ` e sem exigir variável de ambiente; um processo de outro programa SHALL NOT ser tomado pelo agente da sessão (AGE-18).
25. WHEN um evento reconhecido do mesmo agente chega depois de um não reconhecido THEN o daemon SHALL apagar o aviso de integração desse agente; sem esse evento o aviso SHALL ficar até o daemon reiniciar (AGE-13).

**Independent Test**: Com a suíte antiga verde, enviar à mão um `POST /v1/event` com `agent: "opencode"` e outro sem `agent`: `GET /v1/sessions` lista os dois, o widget mostra o rótulo nos dois cartões, e o cartão de `Cursor` de teste mostra `Só observação neste agente`.

---

### P1: Instalação por agente ⭐ MVP

**User Story**: Como dev, quero que `sentinel install` e `sentinel update` integrem os agentes que tenho sem me perguntar nada e sem apagar o que outras ferramentas puseram nos arquivos dos agentes.

**Why P1**: O `sentinel update` roda o `install` sem terminal (AD-056); uma pergunta travaria o update. E um hook de terceiro apagado quebra o Orca ou o rtk do dono.

**Acceptance Criteria**:

1. WHEN `sentinel install` roda sem flags e sem terminal THEN o instalador SHALL integrar o Claude e cada agente detectado sem ler a entrada padrão nem perguntar nada (AGE-10).
2. WHERE `--agent <nome>` é passado THEN o instalador SHALL integrar esse agente, detectado ou não, e gravar a escolha (AGE-10).
3. WHERE `--skip-agent <nome>` é passado THEN o instalador SHALL deixar esse agente de fora, remover o que o Sentinel tinha acrescentado nele e gravar a escolha, sem tocar nos outros agentes (AGE-10, AGENF-04).
4. IF `--skip-agent claude` é passado THEN o instalador SHALL sair com erro de uso e não mudar nada.
5. WHEN `sentinel update` roda o `install` do pacote novo THEN o instalador SHALL reaplicar a escolha gravada, sem flags (AGE-10).
6. WHEN o `install` termina THEN o resumo SHALL listar, por agente integrado, o que foi acrescentado e onde, e o que o `uninstall` remove, e SHALL NOT mencionar agente não detectado nem pulado (AGE-10).
7. WHEN `sentinel uninstall` roda THEN o instalador SHALL remover só as entradas e arquivos que o Sentinel acrescentou, em todos os agentes (AGE-10).
8. WHEN o `install` roda sobre um `~/.cursor/hooks.json` com entradas de terceiros (Orca e rtk) THEN o instalador SHALL manter cada entrada de terceiro, com o mesmo conteúdo e na mesma ordem relativa, e acrescentar as do Sentinel depois delas (AGE-11).
9. WHEN o `install` roda sobre um diretório de plugins do opencode com plugins de terceiros (o do Orca) THEN o instalador SHALL manter cada arquivo e diretório de terceiro como está e acrescentar só o plugin do Sentinel (AGE-11).
10. WHEN o `uninstall` roda sobre esses mesmos arquivos THEN cada entrada ou plugin de terceiro SHALL continuar com o mesmo conteúdo e na mesma ordem relativa (AGE-11).
11. WHEN o `install` roda duas vezes seguidas THEN o segundo SHALL NOT duplicar nenhuma entrada nem plugin e SHALL terminar com os arquivos iguais aos da primeira (AGE-10).
12. IF o arquivo de configuração de um agente não é JSON válido THEN o instalador SHALL NOT escrever nesse arquivo, SHALL dizer qual e por quê, e SHALL integrar os outros agentes (AGENF-04).
13. IF o agente não está instalado e não foi pedido com `--agent` THEN o instalador SHALL NOT criar nem alterar arquivo nenhum dele (AGE-10).
14. The instalador SHALL manter o comportamento atual para o Claude: os testes de `tests/install.rs` e `tests/update_cli.rs` de `f5a276e` passam sem alteração, exceto os cinco testes da lista fechada da T2 em `tests/install.rs` que seguem a referência `ebe9101` (AGE-17).

**Independent Test**: Num HOME de teste com `~/.cursor/hooks.json` do Orca e do rtk, rodar `sentinel install` duas vezes, depois `uninstall`: os arquivos voltam ao conteúdo e à ordem de antes, e o resumo diz o que foi feito.

---

### P1: opencode, observando e aprovando ⭐ MVP

**User Story**: Como dev, quero ver as sessões do opencode no widget e aprovar, negar e "sempre permitir" pelo Sentinel, como faço com o Claude.

**Why P1**: É o caso completo com um segundo agente (PRD, etapa 2) e vem antes do Cursor (AD-057).

**Acceptance Criteria**:

1. WHEN o opencode começa a executar uma sessão THEN o widget SHALL mostrar a sessão como `Rodando` com o agente `opencode` (AGE-01, AGE-05).
2. WHEN o opencode termina a execução de uma sessão, com sucesso, interrompida ou com falha, THEN o widget SHALL mostrar a sessão como `Terminou` (AGE-05).
3. WHEN o opencode cria um formulário de pergunta ao usuário THEN o widget SHALL mostrar a sessão como `Esperando você` (AGE-07).
4. WHEN o opencode pede uma permissão THEN o daemon SHALL criar o pedido com a ferramenta e o assunto vindos de `action` e `resources`, `can_always: true` e `can_decide: true`, e o widget e a notificação SHALL mostrá-lo como os do Claude (AGE-06).
5. WHEN o usuário aprova uma vez um pedido do opencode THEN o servidor do opencode SHALL receber a resposta `once` e a sessão SHALL voltar a `Rodando` (AGE-06).
6. WHEN o usuário usa "sempre permitir" num pedido do opencode THEN o servidor SHALL receber `always` (AGE-06).
7. WHEN o usuário nega um pedido do opencode THEN o servidor SHALL receber `reject` (AGE-06).
8. WHEN o opencode registra a resposta de uma permissão dada fora do Sentinel (no terminal) THEN o daemon SHALL fechar o pedido pendente dele (AGE-06).
9. WHEN o plugin se reconecta ao stream de eventos do opencode THEN ele SHALL listar as permissões pendentes e enviar ao daemon as que o daemon ainda não tem, sem duplicar as que ele tem (AGE-06).
10. IF o daemon está fora do ar THEN o plugin SHALL descartar o evento sem erro visível e o opencode SHALL seguir o fluxo próprio dele (AGE-14).
11. WHEN a sessão é do binário `opencode` ou do `opencode2` THEN o agente SHALL ser `opencode` e o rótulo SHALL ser `opencode` (AGE-05).
12. WHEN `Abrir` é usado numa sessão do opencode THEN o daemon SHALL abrir o worktree do Orca que contém o diretório da sessão, sem ler o ambiente nem usar o pid do processo; IF nenhum worktree contém o diretório THEN SHALL mostrar o diretório e o comando `opencode -s <id>` e SHALL NOT abrir um terminal (AGE-09).
13. IF o texto do evento do opencode traz `NO_REPLY` ou quebras de linha cruas THEN o resumo SHALL aparecer limpo (AGE-12).
14. The Sentinel SHALL NOT ler nem copiar a credencial do servidor do opencode: quem responde à permissão é o plugin, pelo cliente dele (AGENF-01).
15. WHEN o `install` integra o opencode THEN ele SHALL gravar o plugin do Sentinel no diretório de plugins do opencode, e o `uninstall` SHALL removê-lo (AGE-10).
16. The adaptador do opencode SHALL ser coberto por testes de contrato com payloads reais da v2.6.5, e cada versão nova ganha o seu conjunto de payloads (AGENF-05).
17. IF um evento do opencode tem formato não reconhecido THEN o adaptador SHALL tratá-lo como o critério 18 do núcleo e SHALL manter as outras sessões funcionando (AGE-13).
18. IF o pedido do opencode passa `timeout_secs` (o prazo de hoje dos pedidos) sem decisão, ou a conexão do plugin com o pedido cai (o plugin morreu ou o opencode fechou) THEN o daemon SHALL fechar o pedido sem decisão, como fecha o do Claude, e a sessão SHALL ir a `Esperando você` (AGE-06, AGE-14).
19. IF o opencode recusa a resposta a um pedido que continua aberto THEN o cartão SHALL voltar a `Pede permissão` sem os botões `Aprovar` e `Negar` (AGE-06, design: falha do `permission.reply`).

**Independent Test**: Com o servidor falso do teste de contrato, enviar `permission.asked`: o daemon lista o pedido; aprovar pelo `POST /v1/requests/{id}/decision` faz o servidor falso receber `once`.

---

### P2: Cursor CLI, só observando

**User Story**: Como dev, quero ver as sessões do Cursor CLI no mesmo widget, com início e fim corretos e sem botão que não funciona.

**Why P2**: Fecha o painel único, mas só observa e depende do que o spike confirmar (PRD, etapa 3).

**Acceptance Criteria**:

1. WHEN o Cursor envia `beforeSubmitPrompt` THEN o widget SHALL mostrar a sessão como `Rodando` com o rótulo `Cursor` (AGE-08).
2. WHEN o Cursor envia `stop`, com `status` `completed`, `aborted` ou `error`, THEN o widget SHALL mostrar a sessão como `Terminou` (AGE-08). Cada `generation_id` do Cursor conta como um só fim: um `stop` com um `generation_id` já visto na sessão é ignorado, um novo sempre notifica, e sem `generation_id` notifica. O daemon guarda os 8 últimos `generation_id` de cada sessão (decisão do Tech Lead, PR 105).
3. The sessão do Cursor SHALL NOT entrar em `Esperando você` nem `Pede permissão` (AGE-04).
4. WHILE a sessão é do Cursor THEN o cartão SHALL mostrar `Só observação neste agente` e o motivo `o Cursor não avisa o Sentinel quando pede permissão` ao passar o mouse sobre o rótulo (AGE-03).
5. WHEN `Abrir` é usado numa sessão do Cursor THEN o daemon SHALL retomar com `agent --resume <id>` no diretório da sessão (AGE-08, AGE-09).
6. The `sentinel hook --agent cursor` SHALL sair sempre com código 0 e sem escrever na saída, para o Cursor não receber `allow`, `deny` nem `ask` do Sentinel (AGE-14, AGE-04).
7. IF o payload do Cursor tem formato não reconhecido THEN o hook SHALL sair com código 0 sem saída e o daemon SHALL registrar o agente como o critério 18 do núcleo (AGE-13).
8. IF o hook atual do Claude recebe o payload do Cursor importado de `~/.claude/settings.json` (o formato registrado no spike) THEN ele SHALL NOT criar uma sessão `claude` (AGE-19).
9. WHEN o `install` integra o Cursor THEN ele SHALL acrescentar as entradas do Sentinel em `~/.cursor/hooks.json` para os eventos que a spec usa e SHALL NOT assinar `beforeShellExecution`, `beforeMCPExecution`, `preToolUse`, `beforeReadFile` nem `subagentStart`, os que podem bloquear a ação (AGE-10, AGE-04).
10. The adaptador do Cursor SHALL ser coberto por testes de contrato com payloads reais de cada versão do `cursor-agent` testada, e cada versão nova ganha o seu conjunto (AGENF-05).

**Independent Test**: Alimentar o hook com os payloads reais de `beforeSubmitPrompt` e `stop`: o cartão do `Cursor` vai de `Rodando` a `Terminou`, com `Só observação neste agente` e sem botões.

---

### P2: Memória dentro da AD-032

**User Story**: Como dono, quero que o widget continue leve com três agentes.

**Why P2**: A AD-032 foi apertada duas vezes; o rótulo e a linha nova de observação não podem estourar a meta.

**Acceptance Criteria**:

1. WHEN o widget roda no modo leve (`GSK_RENDERER=cairo`) no tamanho inicial com dez sessões de três agentes THEN `measurements.md` SHALL registrar a mediana de 5 rodadas de Anonymous + Swap e de RSS, e a Anonymous + Swap SHALL ficar em 25 MB ou menos e o RSS em 80 MB ou menos (AGENF-03).

**Independent Test**: Abrir `measurements.md`: a tabela das cinco rodadas com a mediana e a comparação com 25 MB e 80 MB.

---

## Edge Cases

- IF dois agentes usam o mesmo id de sessão THEN o daemon SHALL tratar como sessões diferentes, porque a chave da sessão inclui o agente.
- IF o opencode envia `permission.asked` duas vezes para o mesmo pedido (reconexão) THEN o daemon SHALL manter um pedido só.
- IF o opencode envia o evento de resposta de um pedido que o daemon não conhece THEN o daemon SHALL ignorá-lo sem erro.
- IF `ctx.permission.reply` falha porque o pedido já foi respondido THEN o plugin SHALL ignorar o erro, e o `permission.replied` SHALL fechar o pedido no daemon.
- IF o daemon responde `{decision: null}` ao plugin THEN o plugin SHALL NOT chamar `ctx.permission.reply`.
- WHEN o `Stop` do Cursor chega para uma sessão que o daemon já tinha dispensado THEN o daemon SHALL tratá-la como a mesma regra de hoje para `Stop` de sessão dispensada.
- IF o `~/.cursor/hooks.json` não existe THEN o instalador SHALL criá-lo só com as entradas do Sentinel, quando o agente está integrado.
- IF o `hooks.json` do Cursor já tem uma entrada do Sentinel feita por uma versão anterior THEN o instalador SHALL substituí-la no mesmo lugar, sem mexer na ordem.

---

## Requirement Traceability

IDs `AGE-01` a `AGE-14` são os do PRD; `AGE-15` a `AGE-19` são novos desta spec. `AGENF-01` a `AGENF-05` são `NF-01` a `NF-05` do PRD, com o prefixo `AGENF` por causa do formato de ID dos scripts.

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| AGE-15 | P1: Spike | Tasks | Verified |
| AGE-16 | P1: Spike | Tasks | Verified |
| AGE-17 | P1: Núcleo; P1: Instalação | Tasks | Verified |
| AGE-01 | P1: Núcleo; P1: opencode | Tasks | Verified |
| AGE-02 | P1: Núcleo | Tasks | Verified |
| AGE-03 | P1: Núcleo; P2: Cursor | Tasks | Verified |
| AGE-04 | P1: Núcleo; P2: Cursor | Tasks | Verified |
| AGE-05 | P1: opencode | Tasks | Verified |
| AGE-06 | P1: opencode | Tasks | Verified |
| AGE-07 | P1: opencode | Tasks | Verified |
| AGE-08 | P2: Cursor | Tasks | Verified |
| AGE-09 | P1: Núcleo; P1: opencode; P2: Cursor | Tasks | Verified |
| AGE-10 | P1: Instalação; P1: opencode; P2: Cursor | Tasks | Verified |
| AGE-11 | P1: Instalação | Tasks | Verified |
| AGE-12 | P1: Núcleo; P1: opencode | Tasks | Verified |
| AGE-13 | P1: Núcleo; P1: opencode; P2: Cursor | Tasks | Verified |
| AGE-14 | P1: Núcleo; P1: opencode; P2: Cursor | Tasks | Verified |
| AGE-18 | P1: Núcleo | Tasks | Verified |
| AGE-19 | P2: Cursor | Tasks | Verified |
| AGENF-01 | P1: Spike; P1: Núcleo; P1: opencode | Tasks | Verified |
| AGENF-02 | P1: Núcleo | Tasks | Verified |
| AGENF-03 | P2: Memória | Tasks | Verified |
| AGENF-04 | P1: Instalação | Tasks | Verified |
| AGENF-05 | P1: opencode; P2: Cursor | Tasks | Verified |

`AGE-18` é "sessão que morreu sai da lista no prazo de hoje" (objetivo "Nenhuma sessão fantasma" do PRD). `AGE-19` é "o hook do Claude não cria sessão com o payload do Cursor" (risco do PRD). `AGE-17` é "o Claude sem regressão" (objetivo do PRD).

**Coverage:** 24 total, 24 mapped to tasks, 0 unmapped.

---

## Sources

- `docs/PRD Sessoes de outros agentes (0.5.0).md` - aprovado pelo dono em 20/12; requisitos AGE-01 a AGE-14, NF-01 a NF-05, o que fica fora e as quatro decisões do dono (AD-057).
- Discovery técnico do Tech Lead (20/12, `arquivo:linha` de cada acoplamento ao Claude) - fora do repositório; o que o design usa dele está citado em `design.md`.
- `.specs/STATE.md` - AD-004, AD-028, AD-032, AD-035, AD-046, AD-051, AD-056 e as novas AD-057 a AD-063.
- `docs/PRD Resumo da sessao limpo.md` - regra do resumo (AGE-12); `docs/PRD Redesign do widget (v3).md` e `.specs/features/widget-redesign-v3/` - os contadores e a pílula que o rótulo não pode mexer.
- Regra de origem do `Abrir`: a spec `abrir-origem` (AD-048), citada nas specs do widget v3.

---

## Success Criteria

- [ ] Os três resultados do spike estão escritos e o dono decidiu o que fazer com o Cursor.
- [ ] A suíte de `f5a276e` passa sem nenhum teste alterado ao fim de cada fase, com a exceção estreita da T2 (cinco testes de `tests/install.rs` que igualam a referência `ebe9101`).
- [ ] O dono usa Claude e opencode por uma semana e aprova os pedidos do opencode pelo widget sem voltar ao terminal.
- [ ] O dono usa o Cursor CLI junto e o cartão mostra início e fim corretos, sem botão que não funciona.
- [ ] `install` e `uninstall` numa máquina com Orca e rtk deixam as entradas deles com o mesmo conteúdo e na mesma ordem.
- [ ] A memória medida com três agentes e dez sessões está dentro da AD-032.

---

## Decisões do dono

Respondidas em 2026-12-20, na aprovação da spec, com o default de cada pergunta (AD-063).

a. **Agente instalado depois do `install`.** Entra no próximo `sentinel update`, salvo se o dono o excluiu com `--skip-agent`.
b. **`--agent` de um agente que não está instalado.** Integra mesmo assim, sem erro.
c. **`--skip-agent claude`.** É recusado com erro de uso.
d. **Aviso de integração quebrada (AGE-13).** Vai no cabeçalho do widget expandido; a pílula não muda.
e. **opencode sem caminho para aprovar.** O opencode entra só observando e a decisão volta ao dono (o spike termina em `Decisão: voltar ao dono`).
