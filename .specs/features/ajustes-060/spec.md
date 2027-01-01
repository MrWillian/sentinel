# Ajustes menores da 0.6.0 Specification

## Problem Statement

Alguns pontos do Sentinel mostram menos do que o pedido contém, nomeiam o agente errado ou se comportam de formas diferentes conforme o programa que lê a configuração. Os testes de janela também não passam quando rodam num único processo. Esta feature (versão alvo 0.6.0) ajusta esses pontos.

Base do código: `main` em `4fdd49c`.

## Goals

- [ ] O pedido de aprovação do Claude mostra o caminho inteiro e os campos que mudam o alcance da chamada.
- [ ] O aviso do `Abrir` nomeia o agente da sessão.
- [ ] Daemon, hooks, `status`, plugin e widget nunca assumem portas diferentes por causa de um `config.json` inválido.
- [ ] Os testes de janela e os testes de porta passam de forma repetível.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| O que está em `widget-uso-060` (teclado, clique, sinal de aperto ignorado, textos de "Sempre permitir", motivo do Negar) | Já especificado lá |
| `Abrir` focar a janela e o painel de uma sessão em tmux ou GNU screen | Conserto grande; ver "Abrir com tmux ou screen" |
| Campos de `Grep` e `Glob` além da pasta (`glob`, `type`, `output_mode`) e `pages` do `Read` | Não pedidos |
| Campos novos do pedido no opencode | O opencode manda `resources` e `metadata`, com regra própria na AD-072 |
| Mostrar o `old_string` do Edit | AD-009 e AD-072 continuam valendo |
| `config.json` válido com a porta trocada sem reiniciar o daemon | Não é configuração inválida |
| Rodar os testes de janela no CI | Não pedido |
| Falhas de teste já corrigidas: porta tomada em `hook_cli`, porta reusada em `update_cli`, prazos de `widget_fallback`, `ETXTBSY` em `focus` e `install` | Resolvidas na `main` |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| P1: o que fazer com um `config.json` inválido | Ninguém assume porta padrão: o daemon não sobe e os clientes não se conectam, com mensagem | Recomendação; é decisão de produto | n - pergunta P1 |
| P2: as linhas novas contam para os limites de 200 e 4.000 | Contam | A AD-072 conta todo o texto que a pessoa precisa ler | n - pergunta P2 |
| P3: textos das linhas novas | Os citados nos critérios AJM-03 a AJM-06 | Recomendação | n - pergunta P3 |
| P4: `replace_all` passa a aparecer, o que muda a AD-009, a AD-072 e um teste da suíte congelada | Aparece | Está no escopo pedido; falta a exceção no `dev/frozen-suite.sh` | n - pergunta P4 |
| P5: exceção na suíte congelada para os testes de porta | Só a troca que tira a dependência da porta liberada | Há precedente em `FLAKE_EXCEPTIONS` | n - pergunta P5 |
| O que conta como "caminho" no Write e no Edit | O `file_path` mostrado; o novo conteúdo continua com o corte da AD-009 e não conta | O pedido fala do caminho | y - pedido |
| Aviso de notificação cortada com caminho longo | O texto atual, `Veja o comando inteiro no widget ou no terminal.` | É o mesmo aviso para toda ferramenta desde a AD-072 | y - código |
| `path` ausente ou vazio no Grep e no Glob | Nenhuma linha | A busca usa a pasta da sessão, que o cartão já identifica | y - código |
| Nome do agente no aviso | `Claude` ou `Cursor`, o rótulo de `Agent::label` | O opencode tem aviso próprio e não usa esses textos | y - código |

**Open questions:** P1 a P5, na seção "Perguntas em aberto".

---

## Perguntas em aberto

Nenhuma é decisão do dono. Os critérios seguem a recomendação e mudam se a resposta for outra.

**P1. O que o Sentinel faz com um `config.json` que existe e é inválido?**
- A (recomendada): ninguém assume porta padrão. O daemon não sobe, os hooks e o plugin não fazem nada (o agente pergunta no terminal), e `status`, `install` e widget dizem o que está errado.
- B: cada programa aproveita os campos válidos e usa o padrão só nos inválidos, com aviso. Continua funcionando, mas um erro de sintaxe ainda leva à porta padrão.
- C: manter o padrão para o arquivo inteiro e só avisar. Não resolve o daemon já em execução em outra porta.

**P2. O prompt do WebFetch e as outras linhas novas contam para 200 e 4.000?**
Recomendação: sim. Consequência: a notificação de um WebFetch com prompt longo perde "Aprovar" e "Sempre permitir".

**P3. Os textos das linhas novas servem?**
Recomendação: `Pasta da busca: <caminho>`, `Substitui todas as ocorrências`, `Instrução: <prompt>`, `Trecho: a partir da linha <offset>, no máximo <limit> linhas`.

**P4. O `replace_all` do Edit passa a aparecer?**
Hoje a AD-072 o mantém oculto e o teste `edit_replace_all_not_shown` fixa isso. Recomendação: mostrar, registrar a decisão nova e abrir a exceção desse teste.

**P5. A suíte congelada ganha exceção para os testes de porta?**
Recomendação: sim, restrita às funções e às linhas trocadas.

---

## User Stories

### P1: Caminho longo no Write e no Edit ⭐ MVP

**User Story**: Como dev que aprova uma escrita, quero ver o caminho inteiro do arquivo, para saber o que vai mudar.

**Why P1**: Hoje o caminho com mais de 200 caracteres aparece cortado no widget e a notificação ainda aprova.

**Acceptance Criteria**:

1. WHEN um Write ou Edit do Claude tem caminho entre 201 e 4.000 caracteres visíveis THEN o widget SHALL mostrar o caminho inteiro (AJM-01).
2. WHEN esse caminho passa de 200 caracteres visíveis THEN a notificação SHALL mostrar o caminho cortado, o aviso de corte e, dos botões de decisão, só "Negar" (AJM-01).
3. IF o caminho passa de 4.000 caracteres visíveis THEN o Sentinel SHALL aceitar só "Negar" fora do terminal, na notificação, no widget e no POST de decisão (AJM-01).
4. IF o caminho passa de 4.000 caracteres visíveis THEN o widget SHALL mostrar o caminho cortado, a linha `Novo conteúdo:` e `Para aprovar, responda no terminal.` (AJM-01).
5. WHEN o caminho tem até 200 caracteres visíveis THEN o Sentinel SHALL oferecer os botões de hoje, qualquer que seja o tamanho do novo conteúdo (AJM-01).

**Independent Test**: Pedir um Write num caminho de 300 caracteres: a notificação só nega e o widget mostra o caminho inteiro.

### P1: Aviso do Abrir com o nome do agente ⭐ MVP

**User Story**: Como dev com sessões de agentes diferentes, quero que o aviso diga qual agente está rodando.

**Why P1**: Numa sessão do Cursor o aviso fala do Claude.

**Acceptance Criteria**:

1. WHEN o `Abrir` de uma sessão do Cursor não consegue focar e o processo está vivo THEN o aviso SHALL começar com `O Cursor ainda está rodando fora do Orca` (AJM-02).
2. WHEN o `Abrir` de uma sessão do Cursor não conhece o processo THEN o aviso SHALL começar com `Não sei se o Cursor ainda está rodando` (AJM-02).
3. The aviso de uma sessão do Claude SHALL manter os textos de hoje (AJM-02).

**Independent Test**: Acionar `Abrir` numa sessão do Cursor fora do Orca e ler o aviso.

### P2: Pedido de aprovação mais completo

**User Story**: Como dev, quero ver no pedido os campos que mudam o alcance da chamada.

**Why P2**: O pedido já identifica a chamada; os campos completam a leitura.

**Acceptance Criteria**:

1. WHEN um Grep ou Glob do Claude traz `path` não vazio THEN o pedido SHALL mostrar `Pasta da busca: <caminho>` depois do padrão (AJM-03).
2. WHEN um Edit do Claude traz `replace_all` verdadeiro THEN o pedido SHALL mostrar `Substitui todas as ocorrências` antes do novo conteúdo (AJM-04).
3. IF `replace_all` está ausente, é nulo ou falso THEN o pedido SHALL ficar como hoje (AJM-04).
4. WHEN um WebFetch do Claude traz `prompt` não vazio THEN o pedido SHALL mostrar `Instrução: <prompt>` depois da URL (AJM-05).
5. WHEN um Read do Claude traz `offset` e `limit` THEN o pedido SHALL mostrar `Trecho: a partir da linha <offset>, no máximo <limit> linhas` (AJM-06).
6. WHEN um Read do Claude traz só `offset` THEN o pedido SHALL mostrar `Trecho: a partir da linha <offset>` (AJM-06).
7. WHEN um Read do Claude traz só `limit` THEN o pedido SHALL mostrar `Trecho: primeiras <limit> linhas` (AJM-06).
8. IF um desses campos vem com tipo diferente do esperado THEN o pedido SHALL mostrar o valor recebido em JSON depois do rótulo (AJM-07).
9. The pedido SHALL mostrar as linhas novas com os mesmos escapes do assunto, no widget e na notificação (AJM-07).
10. WHEN o assunto somado às linhas novas passa de 200 caracteres visíveis THEN a notificação SHALL cortar cada parte pela regra da AD-006, sem "Aprovar" nem "Sempre permitir" (AJM-08).
11. WHEN essa soma fica entre 201 e 4.000 caracteres visíveis THEN o widget SHALL mostrar cada parte inteira (AJM-08).
12. IF essa soma passa de 4.000 caracteres visíveis THEN o widget SHALL mostrar cada linha nova cortada e aceitar só "Negar" (AJM-08).

**Independent Test**: Pedir um Grep numa pasta, um Edit com `replace_all`, um WebFetch e um Read com `offset`, e ler os quatro pedidos no widget.

### P1: Uma porta só com `config.json` inválido ⭐ MVP

**User Story**: Como dev que edita o `config.json`, quero saber que ele está errado, em vez de ter partes do Sentinel falando em portas diferentes.

**Why P1**: Hoje um campo com tipo errado faz os programas em Rust usarem a porta padrão e o plugin do opencode usar a porta do arquivo.

Inválido: o arquivo existe e não pode ser lido, não é um objeto JSON, ou tem `port` fora de 1 a 65535, `timeout_secs` ou `session_ttl_mins` que não sejam inteiros sem sinal. Chave desconhecida não invalida. `widget_renderer` mantém a regra atual. Arquivo ausente usa os padrões.

**Acceptance Criteria**:

1. IF o `config.json` é inválido THEN o daemon SHALL sair com erro sem abrir porta, escrevendo `config.json inválido: <motivo>. Corrija <caminho> e reinicie o Sentinel.` (AJM-09).
2. IF o `config.json` é inválido THEN o hook do Claude e o do Cursor SHALL sair com código 0, sem saída e sem abrir conexão (AJM-10).
3. IF o `config.json` é inválido THEN `sentinel status` SHALL escrever a mensagem de AJM-09 e sair com código 1 (AJM-11).
4. IF o `config.json` é inválido THEN o plugin do opencode SHALL não abrir conexão (AJM-12).
5. IF o `config.json` é inválido THEN `sentinel install` SHALL concluir a instalação com o aviso `aviso: config.json inválido: <motivo>; o daemon não sobe até o arquivo ser corrigido` (AJM-13).
6. IF o widget abre com o `config.json` inválido THEN o widget SHALL mostrar `config.json inválido` no lugar do estado desconectado e não abrir conexão (AJM-14).
7. The daemon, os hooks, o `status`, o plugin e o widget SHALL classificar o mesmo arquivo como válido ou inválido do mesmo jeito (AJM-15).

**Independent Test**: Pôr `"timeout_secs": "30"` junto de `"port": 9000` e rodar `sentinel status`, o daemon e um pedido do opencode: nenhum se conecta à porta 7777 nem à 9000.

### P2: Testes repetíveis

**User Story**: Como dev do Sentinel, quero que uma falha de teste signifique um defeito.

**Why P2**: Não muda o produto.

**Acceptance Criteria**:

1. WHEN o comando dos testes de janela roda sob Xvfb THEN o comando SHALL executar cada teste de `x11::tests` em processo próprio e os demais testes de janela sem os de `x11::tests` (AJM-16).
2. IF qualquer um desses processos falha THEN o comando SHALL terminar com código diferente de 0 (AJM-16).
3. IF outro processo toma uma porta que o teste liberou THEN os testes de porta SHALL repetir com outra porta, sem falhar (AJM-17).
4. WHEN os testes de `hook::tests` rodam com pouca CPU THEN os testes SHALL esperar o daemon falso sem mudar os prazos do binário publicado (AJM-18).
5. The tarefa de medição SHALL registrar, para cada teste com falha rara sem causa conhecida, a contagem de rodadas, de falhas e a causa ou a falta dela (AJM-19).

**Independent Test**: Rodar o comando dos testes de janela 20 vezes seguidas sem falha.

---

## Abrir com tmux ou screen

Medido por leitura do código; `tmux` e `screen` não estão instalados na máquina usada, então nada foi executado.

- O processo do agente é filho do servidor do tmux ou do screen, que roda como daemon, fora da cadeia de processos da janela do terminal. `x11_focus` sobe pelos pais e não acha janela.
- No Wayland o foco por janela não é tentado em nenhum terminal.
- Sem worktree do Orca, o `Abrir` cai no aviso de processo vivo, com o diretório. Não há retomada em duplicidade.
- Um servidor iniciado dentro do Orca passa `ORCA_WORKTREE_ID` aos painéis, e o `Abrir` segue a regra do Orca mesmo com o cliente anexado em outro terminal.

Fica fora: focar a sessão exige achar o cliente anexado, a janela do terminal dele, selecionar janela e painel, e repetir isso para dois programas, no X11 e no Wayland.

---

## Implicit-Requirement Dimensions

Validação e limites: AJM-01, AJM-08, AJM-09. Falha parcial: AJM-10 a AJM-14. Dependência externa: AJM-12. Observabilidade: AJM-09, AJM-11, AJM-13. Concorrência: AJM-17. Autenticação, dados, repetição e transições de estado: N/A, a feature não muda credencial, armazenamento nem o ciclo do pedido.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| AJM-01 | P1: Caminho longo | Tasks | In Tasks |
| AJM-02 | P1: Aviso do Abrir | Tasks | In Tasks |
| AJM-03 | P2: Pedido completo | Tasks | In Tasks |
| AJM-04 | P2: Pedido completo | Tasks | In Tasks |
| AJM-05 | P2: Pedido completo | Tasks | In Tasks |
| AJM-06 | P2: Pedido completo | Tasks | In Tasks |
| AJM-07 | P2: Pedido completo | Tasks | In Tasks |
| AJM-08 | P2: Pedido completo | Tasks | In Tasks |
| AJM-09 | P1: Uma porta só | Tasks | In Tasks |
| AJM-10 | P1: Uma porta só | Tasks | In Tasks |
| AJM-11 | P1: Uma porta só | Tasks | In Tasks |
| AJM-12 | P1: Uma porta só | Tasks | In Tasks |
| AJM-13 | P1: Uma porta só | Tasks | In Tasks |
| AJM-14 | P1: Uma porta só | Tasks | In Tasks |
| AJM-15 | P1: Uma porta só | Tasks | In Tasks |
| AJM-16 | P2: Testes repetíveis | Tasks | In Tasks |
| AJM-17 | P2: Testes repetíveis | Tasks | In Tasks |
| AJM-18 | P2: Testes repetíveis | Tasks | In Tasks |
| AJM-19 | P2: Testes repetíveis | Tasks | In Tasks |

**Coverage:** 19 total, 19 mapped to tasks, 0 unmapped.

---

## Sources

- Pedido com o escopo em seis itens.
- AD-006, AD-009, AD-028, AD-058, AD-070, AD-072 e AD-073 em `.specs/STATE.md`.
- `.specs/features/widget-uso-060/` (PR 129).
- `.specs/features/abrir-origem/spec.md`, ABR-45.

## Success Criteria

- [ ] Um pedido com caminho, pasta, instrução ou trecho é aprovado com tudo à vista ou só no terminal.
- [ ] Com `config.json` inválido, nenhum programa do Sentinel abre conexão.
- [ ] 20 rodadas seguidas dos testes de janela sem falha.
