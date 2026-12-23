# Abrir pela origem da sessão Specification

**Status**: Aprovado pelo dono em 21/12 (spec, as 9 premissas e o teste T12 na tela dele)
**Approved**: 2026-12-21 - user: "Aprovo tudo"
**Mudanças confirmadas pelo dono em 22/12** (AD-048, AD-067): texto do aviso nos testes de `focus`, `Abrir` sem origem só para Claude e Cursor (opencode pela AD-065 b), ABR-07, e a ordem: a feature entra depois da fase 2 da multiagente.

## Problem Statement

O `Abrir` decide como abrir olhando o processo do Claude só no clique. Quando o Claude já morreu, o daemon não lê mais o ambiente dele (`/proc/<pid>/environ`), perde o worktree do Orca e abre um terminal avulso com `claude --resume`. O dono quer que uma sessão do Orca abra sempre no Orca. Esta feature faz o hook gravar a origem da sessão a cada evento e muda a regra do `Abrir` para usá-la (AD-048, refina a AD-028).

## Goals

- [ ] Sessão do Orca abre no Orca em 100% dos cliques, com o Claude vivo ou morto, sem terminal avulso e sem foco de janela antes.
- [ ] Todo aviso de "não abriu" diz o motivo; nenhum aviso mostra só o caminho.
- [ ] A origem é genérica (tipo + identificador), com o Orca como único tipo implementado.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Botão novo para `claude --resume` | O cartão compacto do redesign v3 só tem `Abrir` e `×`; retomar é uma ação separada, para depois |
| Origem de outras IDEs (VS Code, JetBrains, terminais) | Só o tipo `orca` é implementado; o modelo deixa a porta aberta |
| Mudar a regra das sessões de fora do Orca | Seguem a AD-028 como hoje |
| Abrir terminal ou retomar a sessão quando o worktree do Orca não existe mais | Decisão do dono: só avisa o motivo |
| Mostrar a origem no widget, em `GET /v1/sessions` ou em `sentinel status` | Ninguém precisa dela fora do daemon |
| Focar o painel exato dentro de um terminal dividido | Só a aba do terminal; o painel não foi verificado (ver Assumptions) |

---

## Assumptions & Open Questions

Decisões do dono (18/12, via PM) não entram aqui: estão nos critérios. Aqui ficam os padrões escolhidos pelo agente, confirmados pelo dono em 21/12.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Sessão antiga, aberta antes desta versão, que ainda não mandou outro evento | Segue a regra de hoje (AD-028) até o próximo evento do hook; depois ganha a origem | O hook só grava a origem quando roda; não há como saber antes | y - dono, 2026-12-21 |
| Sessão de fora do Orca: o passo "casar o diretório com um worktree do Orca" da AD-028 | Continua valendo, como hoje | "Mantém a regra de hoje" lida literalmente; tirar o passo muda comportamento que ninguém pediu | y - dono, 2026-12-21 |
| Sessão do Orca sem `ORCA_WORKTREE_ID` no ambiente (chats de bots, workers: só têm `ORCA_AGENT_SESSION_ID` ou `ORCA_TERMINAL_HANDLE`) | A origem vem com o tipo `orca` e sem `id`; o daemon acha o worktree pelo diretório no clique (o mais profundo que contém o diretório) | O ambiente dessas sessões não traz o worktree, e o CLI do Orca é lento demais para rodar no hook | y - dono, 2026-12-21 |
| Terminal exato (ABR-20 a ABR-22) | Só entra se a T12 provar, no desktop do dono e com o OK dele, que `terminal switch` mostra o terminal certo com dois agentes no mesmo worktree; se não provar, a história cai e fica só o worktree | O CLI lista terminais com `tabId` e `leafId` iguais ao `ORCA_PANE_KEY`, mas ninguém trocou de aba para conferir o efeito; trocar a tela do dono exige o OK dele | y - dono, 2026-12-21 |
| Terminal da origem que não existe mais (aba fechada) | O worktree abre e nada mais acontece, sem aviso | O pedido do dono (abrir o Orca) foi atendido; só o refinamento falhou | y - dono, 2026-12-21 |
| Worktree arquivado no Orca | Conta como "não existe mais" | Arquivado sai da lista do Orca | y - dono, 2026-12-21 |
| Origem gravada | O último evento manda: um evento em que o hook achou o claude e nenhuma marca do Orca existe apaga a origem anterior; um evento em que o claude não foi achado a mantém | Uma sessão retomada fora do Orca deixa de ser do Orca | y - dono, 2026-12-21 |
| Onde a origem fica | Só na memória do daemon; fora de `GET /v1/sessions`, de `events.jsonl` e de `sentinel status` | O identificador do worktree inclui o caminho do dono | y - dono, 2026-12-21 |
| Textos dos motivos | Os da lista em ABR-40 a ABR-45, em português, sem jargão | Precisam ser aprovados pelo dono ao ler | y - dono, 2026-12-21 |

**Open questions:** none - all resolved or logged above (required before the spec is confirmed).

---

## User Stories

### P1: O hook grava a origem da sessão ⭐ MVP

**User Story**: Como dono, quero que o Sentinel saiba de onde cada sessão veio, no momento em que ela fala, para abrir do jeito certo mesmo depois que o Claude morrer.

**Why P1**: sem isso o `Abrir` repete a leitura tardia que falha.

**Acceptance Criteria**:

1. WHEN the hook forwards an event and the `claude` process or one of its up to 15 ancestors (16 processes in total, `procinfo::MAX_DEPTH`) has `ORCA_WORKTREE_ID`, `ORCA_PANE_KEY`, `ORCA_TERMINAL_HANDLE` or `ORCA_AGENT_SESSION_ID` in its environment THEN the hook SHALL send `origin` with `kind` `orca`, `id` equal to `ORCA_WORKTREE_ID` (absent when it is not set) and `target` equal to `ORCA_PANE_KEY` (absent when it is not set). <!-- ABR-01 -->
2. WHEN the hook forwards an event and none of those four variables is set in the chain, or no `claude` process is found THEN the hook SHALL send no `origin`; WHEN the `claude` process is found, THEN the event body SHALL carry `claude_pid`, and that is how the daemon tells "claude found with no Orca markers" from "claude not found". <!-- ABR-02 -->
3. IF the hook cannot read the environment of a process in the chain THEN the hook SHALL skip that process, deliver the event as today and exit with the same code as today. <!-- ABR-03 -->
4. WHEN the daemon receives an event or a permission request THEN the daemon SHALL replace the session's stored origin with the one received; WHEN the body has no `origin` but has `claude_pid` (claude found, no Orca marker in the chain) THEN the daemon SHALL clear the stored origin; WHEN the body has neither (the hook did not find claude) THEN the daemon SHALL keep the stored origin. <!-- ABR-04 -->
5. IF the origin received has an unknown `kind`, an `id` longer than 512 bytes or with a control character, or a `target` that is longer than 128 bytes or has a character outside `0-9`, `a-f`, `-` and `:` THEN the daemon SHALL store no origin for that event and answer the event as it would without one. <!-- ABR-05 -->
6. The daemon SHALL NOT include the origin in `GET /v1/sessions`, in the stream, in `events.jsonl` or in `sentinel status`. <!-- ABR-06 -->
7. WHEN the hook runs for the Cursor (`--agent cursor`) THEN it SHALL read the origin from the chain of the Cursor process, with the same rules as ABR-01 to ABR-03, and the daemon SHALL apply ABR-04 using the agent pid in place of `claude_pid`; a Cursor session in an Orca worktree SHALL NOT resume in a loose terminal. <!-- ABR-07 -->

**Independent Test**: um evento com e outro sem `ORCA_PANE_KEY` no ambiente do `claude` falso, e a sessão do daemon troca de origem entre os dois.

---

### P1: Sessão do Orca abre no Orca ⭐ MVP

**User Story**: Como dono, quero que o `Abrir` de uma sessão do Orca leve ao Orca, sempre, para não ganhar um terminal avulso nem uma janela de outro programa.

**Why P1**: é o pedido do dono.

**Acceptance Criteria**:

1. WHEN the owner uses `Abrir` on a session whose origin has `kind` `orca` THEN the daemon SHALL NOT focus an X11 window, SHALL NOT open `gnome-terminal` and SHALL NOT run `claude --resume`, whether the `claude` process is alive or not. <!-- ABR-10 -->
2. WHEN the session's origin has an `id` and `worktree show --worktree id:<id>` answers `ok: true` for a worktree that is not archived THEN the daemon SHALL run `worktree activate --worktree id:<id>` and, when it answers `ok: true`, SHALL show no notice. <!-- ABR-11 -->
3. WHEN the session's origin has no `id` THEN the daemon SHALL take the worktree id from `worktree ps --json`, as the AD-028 does: the worktree whose `path` contains the session directory, the deepest one when several do. <!-- ABR-12 -->
4. WHILE the `claude` process of an Orca session is dead the daemon SHALL open only the worktree, with no terminal action. <!-- ABR-13 -->
5. The daemon SHALL pass the worktree id to the Orca CLI only as a separate argument after the fixed text `id:`, never inside a shell script. <!-- ABR-14 -->
6. IF the worktree does not exist in Orca or is archived THEN the daemon SHALL open nothing and show a notice that says so (ABR-40), with no terminal and no resume. <!-- ABR-15 -->

**Independent Test**: com um CLI do Orca falso e uma sessão com origem `orca`, o clique chama `worktree show` e `worktree activate` com o id certo, e não chama nada de X11 nem de terminal.

---

### P1: O aviso sempre diz o motivo ⭐ MVP

**User Story**: Como dono, quero saber por que o `Abrir` não abriu, para decidir o que fazer sem adivinhar.

**Why P1**: o aviso de hoje só mostra o caminho.

**Acceptance Criteria**:

1. IF the worktree does not exist or is archived THEN the notice SHALL say `O worktree desta sessão não existe mais no Orca.` followed by the session directory. <!-- ABR-40 -->
2. IF the Orca CLI is not found THEN the notice SHALL say `Não achei o CLI do Orca.` followed by the session directory. <!-- ABR-41 -->
3. IF the Orca CLI does not answer in 5 seconds or answers something that is not JSON THEN the notice SHALL say `O Orca não respondeu.` followed by the session directory. <!-- ABR-42 -->
4. IF `worktree activate` answers `ok: false` THEN the notice SHALL say `O Orca recusou abrir o worktree.` followed by the session directory. <!-- ABR-43 -->
5. IF no worktree contains the session directory, or the origin `id` is invalid for the CLI THEN the notice SHALL say `Não achei o worktree desta sessão no Orca.` followed by the session directory. <!-- ABR-44 -->
6. WHEN a session of the Claude or the Cursor without origin does not open THEN the notice SHALL say why, in one of these ways: `O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela.`; `Não sei se o Claude ainda está rodando, então não retomo a sessão.`; `Não achei o gnome-terminal para retomar a sessão.`; `O terminal para retomar a sessão não abriu.` <!-- ABR-45 -->
7. The notice SHALL keep copying the directory to the clipboard when a clipboard tool exists, as today. <!-- ABR-46 -->

**Regra do CLI do Orca (decisão do Tech Lead, fecha o QA):** com origem, o resultado do CLI do Orca vale pelo JSON: `ok: true` conta como sucesso mesmo com saída diferente de 0; `ok: false`, saída vazia ou não-JSON seguem ABR-42/43. Sem origem, vale a base (AD-028).

**Independent Test**: cada falha do CLI falso produz o texto da lista, e nenhum caminho de falha termina num aviso sem motivo.

---

### P1: Sessão de fora do Orca e sessão antiga seguem a regra de hoje ⭐ MVP

**User Story**: Como dono, quero que o que já funciona fora do Orca continue igual.

**Why P1**: evita regressão.

**Acceptance Criteria**:

1. WHEN the owner uses `Abrir` on a session of the Claude or the Cursor with no stored origin THEN the daemon SHALL follow the order of the AD-028: X11 window, Orca worktree by `ORCA_WORKTREE_ID` or by directory, `claude --resume` only when the `claude` process is known and dead, notice. <!-- ABR-30 -->
2. WHEN a session that has no stored origin sends its next event with Orca markers THEN the daemon SHALL store the origin, and the next `Abrir` SHALL follow the Orca rule. <!-- ABR-31 -->

Uma sessão do opencode não segue ABR-30 nem ABR-45: o `Abrir` dela é o da AD-065 (b), pelo diretório e sem terminal, na feature multiagente. O opencode nunca manda `origin`: o plugin não a envia, porque o ambiente dele é o do servidor compartilhado por todos os terminais (AD-065).

**Independent Test**: os testes de `focus` de hoje passam para uma sessão sem origem; a única edição permitida neles é o texto esperado do aviso (ABR-45), nas asserções que comparam o texto exato (`src/focus.rs`, testes de `Shown` e `Copied`).

---

### P2: O terminal exato da sessão (depende da T12)

**User Story**: Como dono, com dois agentes no mesmo worktree, quero ver o terminal da sessão em que cliquei.

**Why P2**: refina o pedido; só vale se o CLI do Orca fizer o que a documentação diz.

**Acceptance Criteria**:

1. WHEN the owner uses `Abrir` on an Orca session whose origin has a `target` and whose `claude` process is alive and the worktree opened THEN the daemon SHALL find, in `terminal list --worktree id:<id> --json`, the terminal whose `tabId:leafId` equals `target` and SHALL run `terminal switch --terminal <handle>`. <!-- ABR-20 -->
2. IF no terminal has that `tabId:leafId` THEN the daemon SHALL do nothing more and SHALL show no notice. <!-- ABR-21 -->
3. WHILE the `claude` process is dead the daemon SHALL NOT run `terminal switch`. <!-- ABR-22 -->

**Independent Test**: com dois terminais falsos no mesmo worktree, o clique chama `terminal switch` com o handle do terminal da origem.

---

## Edge Cases

- IF `worktree show` or `worktree ps` fails for a reason other than a missing worktree THEN the daemon SHALL show `O Orca não respondeu.` (ABR-42).
- WHEN two sessions of the same worktree are open THEN each SHALL keep its own origin, since the origin is stored per session.
- IF the origin `id` is valid but starts with `-` THEN the daemon SHALL still pass it as `id:<id>` in one argument, so the CLI never reads it as a flag (ABR-14).

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| ABR-01 | P1: O hook grava a origem | Tasks | Pending |
| ABR-02 | P1: O hook grava a origem | Tasks | Pending |
| ABR-03 | P1: O hook grava a origem | Tasks | Pending |
| ABR-04 | P1: O hook grava a origem | Tasks | Pending |
| ABR-05 | P1: O hook grava a origem | Tasks | Pending |
| ABR-06 | P1: O hook grava a origem | Tasks | Pending |
| ABR-07 | P1: O hook grava a origem | Tasks (multiagente T26) | Pending |
| ABR-10 | P1: Sessão do Orca abre no Orca | Tasks | Pending |
| ABR-11 | P1: Sessão do Orca abre no Orca | Tasks | Pending |
| ABR-12 | P1: Sessão do Orca abre no Orca | Tasks | Pending |
| ABR-13 | P1: Sessão do Orca abre no Orca | Tasks | Pending |
| ABR-14 | P1: Sessão do Orca abre no Orca | Tasks | Pending |
| ABR-15 | P1: Sessão do Orca abre no Orca | Tasks | Pending |
| ABR-20 | P2: O terminal exato | Tasks | Pending |
| ABR-21 | P2: O terminal exato | Tasks | Pending |
| ABR-22 | P2: O terminal exato | Tasks | Pending |
| ABR-30 | P1: De fora e antiga | Tasks | Pending |
| ABR-31 | P1: De fora e antiga | Tasks | Pending |
| ABR-40 | P1: O aviso diz o motivo | Tasks | Pending |
| ABR-41 | P1: O aviso diz o motivo | Tasks | Pending |
| ABR-42 | P1: O aviso diz o motivo | Tasks | Pending |
| ABR-43 | P1: O aviso diz o motivo | Tasks | Pending |
| ABR-44 | P1: O aviso diz o motivo | Tasks | Pending |
| ABR-45 | P1: O aviso diz o motivo | Tasks | Pending |
| ABR-46 | P1: O aviso diz o motivo | Tasks | Pending |

**Coverage:** 25 total, 25 mapped to tasks, 0 unmapped.

---

## Sources

- Pedido do PM, 18/12 (decisão do dono): regra do `Abrir` pela origem da sessão.
- AD-028 (`.specs/STATE.md`): a ordem do `Abrir` de hoje.
- `src/focus.rs`, `src/hook.rs`, `src/daemon/state.rs`: o código que muda.
- `orca terminal list --json` e o ambiente de um terminal do Orca, lidos em 18/12: `ORCA_PANE_KEY` é `tabId:leafId`, o mesmo par que `terminal list` devolve com o handle.

---

## Success Criteria

- [ ] Nenhuma sessão do Orca abre `gnome-terminal` nem `claude --resume`.
- [ ] Nenhum caminho de falha do `Abrir` termina num aviso sem motivo.
- [ ] Os testes de `focus` das sessões sem origem passam; só o texto esperado do aviso muda (ABR-45), e nenhuma outra linha de teste.
