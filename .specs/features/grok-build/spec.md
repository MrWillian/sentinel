# Grok Build como agente Specification

**Status**: Draft - aguarda a aprovação do dono no PR desta spec
**Versão alvo**: 0.6.0 se o spike (T1) terminar a tempo; senão 0.7.0

## Problem Statement

O Cursor CLI passou a se chamar Grok Build. Quem atualiza fica com sessões que o Sentinel não mostra, e o painel deixa de ser único. O PRD "Grok Build como agente do Sentinel (depois do 0.5.0)", aprovado pelo dono em 26/12 (GRK-01 a GRK-12), pede o Grok como agente próprio, só de observação, ao lado do Claude, do opencode e do Cursor antigo.

## Goals

- [ ] Com Claude, opencode e Grok abertos, o widget lista as sessões dos três, cada uma com o seu agente.
- [ ] Um turno do Grok gera um só `Terminou`, e o relato atrasado de um turno cancelado não derruba o `Rodando` do turno seguinte.
- [ ] `install`, `uninstall` e a volta de versão não alteram nenhum hook de terceiro em `~/.grok/hooks/`, e nunca deixam o Grok bloqueado por um hook do Sentinel.
- [ ] A memória do widget fica dentro da AD-032 com quatro agentes e dez sessões.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Aprovar e negar pelo Grok, `Pede permissão`, `Esperando você` | PRD e Tech Lead: só observação. O Grok tem `PreToolUse` e `Notification` `permission_prompt`; usá-los é PRD à parte |
| Assinar `Notification`, `SessionStart`, `SessionEnd`, eventos de ferramenta e de subagente | Tech Lead: só os quatro eventos de turno |
| Ligar `cursor_hook_entries` ou mudar `config.toml`, `trusted_folders.toml` ou qualquer configuração do usuário | Tech Lead |
| Remover o suporte ao Cursor antigo | Dono (26/12): segue suportado, sem prazo |
| Logotipo do Grok ou da xAI; o desenho do símbolo próprio | Dono (26/12): hexágono neutro até o desenho do PD sair |
| Conta, nuvem ou API da xAI; Windows e macOS | PRD |
| Texto novo no cartão para turno com erro ou cancelado | Ver Assumptions |
| Subir a versão | Fica para a release |

---

## Assumptions & Open Questions

As linhas com `n` são decisões desta spec que o dono confirma ou troca ao aprovar o PR.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Rótulo e símbolo | `Grok` no cartão, `Grok Build` na dica do símbolo e na documentação; hexágono neutro | Dono, 26/12 (PRD, pergunta 1) | y - dono, 2026-12-26 |
| Cursor antigo | Segue suportado, sem prazo de remoção | Dono, 26/12 | y - dono, 2026-12-26 |
| Página pública | O FAQ só cita o Grok no release em que ele entra, em texto e sem logotipo | Dono, 26/12 | y - dono, 2026-12-26 |
| Versão | 0.6.0 se o spike der tempo, senão 0.7.0 | Dono, 26/12 | y - dono, 2026-12-26 |
| Agente e eventos | `Agent::Grok` próprio (`grok`), hooks nativos, quatro eventos de turno, fim de turno pela regra do Cursor com `promptId` | Tech Lead | y - Tech Lead |
| Turno substituído | Um `UserPromptSubmit` com `promptId` novo dá por encerrado o anterior da sessão; o relato atrasado dele é ignorado | A documentação do Grok 2.0.25 avisa que o `StopCancelled` pode chegar depois do próximo `UserPromptSubmit` | n |
| `Stop` sem `reason` | Tratado como formato não reconhecido, não como fim de turno | A regra filtra `reason` diferente de `end_turn`; ausente é mudança de formato e tem de aparecer (GRK-08) | n |
| Comando do hook | Termina em `\|\| true` | No Grok, saída 2 de um hook bloqueia o pedido do usuário, e um binário antigo sai com 2 ao receber `--agent grok` | n |
| Hook do Cursor dentro do Grok | `sentinel hook --agent cursor` sai sem fazer nada quando `GROK_HOOK_EVENT` está no ambiente | Quem ligou `cursor_hook_entries` teria um cartão `Cursor` duplicado para cada sessão do Grok | n |
| Texto do motivo | `o Sentinel só observa o Grok; a permissão é respondida no terminal` | O Grok avisa sobre pedido de permissão (`permission_prompt`), então o texto do Cursor ("não avisa") seria falso | n |
| Turno com erro ou cancelado | `Terminou`, sem texto próprio; o resumo é o `lastAssistantMessage`, e sem ele `Turno encerrado.` | Não acrescenta campo ao contrato. O PRD delega o texto à spec | n |
| Líder compartilhado (`--leader`) | Sem `agent_pid` e sem origem; `Abrir` procura o worktree do Orca pelo `cwd` e, sem ele, mostra a pasta e o comando | `spike.md`: pid e ambiente são do primeiro terminal | y - dono, 2027-01-01 |
| `GROK_HOME` | Quando definido e absoluto, é a pasta do Grok no lugar de `~/.grok` | É a variável documentada do Grok; gravar em `~/.grok` não teria efeito | n |
| `Abrir` do Cursor antigo em máquina com Grok | Usa o `cursor-agent` de `~/.local/share/cursor-agent/versions/<mais nova>/`, nunca o `agent` do `PATH` quando há essa pasta | Com o Grok instalado, `agent` no `PATH` é o Grok | n |
| Sessão do Grok sem relato de fim | Fica `Rodando` até o próximo turno ou o prazo de inatividade | A documentação lista turnos sem relato (rewind, turno substituído, saída da sessão). Assinar `idle_prompt` fica fora dos quatro eventos | n |

**Open questions:** none - as linhas `n` têm um default escrito e são confirmadas na aprovação.

---

## User Stories

### P1: Spike do Grok ⭐ MVP

**User Story**: Como dono, quero medir o Grok real sem tocar a minha conta antes de qualquer implementação.

**Why P1**: O marcador de processo, o payload real e a rota de execução dos hooks decidem o design.

**Acceptance Criteria**:

1. WHEN o spike roda THEN `spike.md` SHALL registrar `cmdline`, `/proc/<pid>/comm`, `/proc/<pid>/exe` e a leitura de `environ` do processo do Grok e da cadeia de pais de um hook, na TUI, em `grok -p` e na rota com `grok host-server` (GRK-13).
2. WHEN o spike roda THEN `spike.md` SHALL registrar o payload real de `UserPromptSubmit`, `Stop`, `StopFailure` e `StopCancelled`, mais o `Stop` de fim de sessão, um turno de subagente e um turno cancelado seguido de outro, com as fixtures em `tests/fixtures/agents/grok/<versão>/` (GRK-13).
3. WHEN o spike roda THEN `spike.md` SHALL registrar o que roda dos hooks de `~/.claude/settings.json`, de `~/.cursor/hooks.json` com `cursor_hook_entries` desligado e ligado, e de um `sentinel.json` numa pasta sem confiança (GRK-13).
4. The spike SHALL rodar em contêiner sem rede além de `127.0.0.1`, com `HOME` e `GROK_HOME` temporários, sem a conta nem a credencial do dono, com API falsa quando o Grok pedir uma (GRKNF-01).
5. The `spike.md` SHALL NOT conter o valor de nenhuma senha, chave, token, e-mail ou caminho do `HOME` do dono (GRKNF-01).
6. The `spike.md` SHALL terminar com exatamente uma linha `Marcador: <regra>` e uma linha `Decisão: seguir` ou `Decisão: voltar ao dono` (GRK-13).
7. IF `spike.md` não termina em `Decisão: seguir` THEN nenhuma task depois da T1 SHALL começar (GRK-13).

**Independent Test**: Abrir `spike.md`: os três blocos, o marcador, a decisão e nenhum segredo.

---

### P1: Sessão do Grok no painel ⭐ MVP

**User Story**: Como dev, quero ver o início e o fim de cada turno do Grok, com o nome dele e sem botão que não funciona.

**Why P1**: É o problema do PRD.

**Acceptance Criteria**:

1. The system SHALL tratar o Grok como o agente `grok`, rótulo `Grok`, sem passar pelo adaptador do Claude nem pelo do Cursor (GRK-01).
2. WHEN chega `UserPromptSubmit` do Grok THEN o daemon SHALL pôr a sessão `sessionId` em `Rodando`, com o diretório `cwd` e, sem `cwd`, `workspaceRoot` (GRK-02).
3. WHEN chega `Stop` com `reason` `end_turn`, `StopFailure` ou `StopCancelled` THEN o daemon SHALL pôr a sessão em `Terminou` (GRK-02).
4. IF chega `Stop` com `reason` diferente de `end_turn` THEN o hook SHALL ignorá-lo sem mudar estado nem notificar (GRK-02).
5. IF o evento traz `subagentType` THEN o hook SHALL ignorá-lo sem mudar estado nem notificar (GRK-02).
6. WHEN um fim de turno traz um `promptId` já encerrado na sessão THEN o daemon SHALL ignorá-lo por inteiro (GRK-03).
7. WHEN um fim de turno não traz `promptId` THEN o daemon SHALL aplicá-lo e notificar (GRK-03).
8. The daemon SHALL guardar no máximo 8 `promptId` encerrados por sessão do Grok (GRK-03).
9. WHEN um `UserPromptSubmit` traz um `promptId` diferente do turno aberto da sessão THEN o daemon SHALL dar o anterior por encerrado, de modo que o fim atrasado dele não tire a sessão de `Rodando` (GRK-03).
10. WHEN um fim de turno traz `lastAssistantMessage` THEN o resumo SHALL seguir a regra do resumo limpo da AD-047, inclusive `NO_REPLY` (GRK-10).
11. IF um fim de turno não traz texto THEN a notificação SHALL dizer `Turno encerrado.` e o cartão SHALL ficar sem resumo (GRK-10).
12. The hook do Grok SHALL NOT enviar ao daemon o `prompt`, o `transcript_path` nem campo nenhum que o Sentinel não usa, e o daemon SHALL NOT ler arquivo de sessão do Grok (GRKNF-01).
13. The sessão do Grok SHALL NOT entrar em `Pede permissão` nem `Esperando você` e SHALL NOT contar no contador âmbar (GRK-04).
14. WHILE a sessão é do Grok THEN o cartão SHALL mostrar `Só observação neste agente`, sem `Aprovar` nem `Negar`, e o rótulo SHALL ter como dica `o Sentinel só observa o Grok; a permissão é respondida no terminal` (GRK-04).
15. WHILE a sessão é do Grok THEN o cartão SHALL mostrar o hexágono neutro com o nome acessível `Grok` e a dica `Grok Build` (GRK-01).
16. The `sentinel hook --agent grok` SHALL sair com código 0 e sem escrever na saída em todos os casos, inclusive payload ilegível e daemon fora do ar (GRK-09).
17. IF o payload do Grok não tem `sessionId` ou `hookEventName`, ou é um `Stop` sem `reason` THEN o daemon SHALL registrar `integração grok: eventos não reconhecidos` sem criar cartão (GRK-08).
18. WHEN o hook do Claude recebe um payload nativo do Grok THEN ele SHALL sair sem saída e sem criar sessão, com o Grok integrado ou não (GRK-11).
19. IF `GROK_HOOK_EVENT` está no ambiente THEN `sentinel hook --agent cursor` SHALL sair com código 0 sem enviar evento (GRK-11).
20. WHEN duas sessões do Grok têm o mesmo nome THEN o sufixo SHALL sair do fim do id, como no opencode; o `sessionId` é um UUID v4 (GRK-01).

**Independent Test**: Alimentar `sentinel hook --agent grok` com as fixtures: o cartão vai de `Rodando` a `Terminou`, com `Grok`, hexágono e sem botões.

---

### P1: Instalar, desinstalar e voltar de versão ⭐ MVP

**User Story**: Como dev com Orca, quero que o Sentinel entre e saia do Grok sem tocar nos hooks dos outros.

**Why P1**: Um hook apagado quebra o Orca; um hook que falha trava o Grok.

**Acceptance Criteria**:

1. WHEN o `install` integra o Grok THEN ele SHALL gravar só `~/.grok/hooks/sentinel.json`, com um comando `"<exe>" hook --agent grok || true` para `UserPromptSubmit`, `Stop`, `StopFailure` e `StopCancelled`, com `timeout` 5 (GRK-07).
2. WHERE `GROK_HOME` é um caminho absoluto THEN o instalador SHALL usar `$GROK_HOME/hooks/sentinel.json` e gravar o caminho no registro de instalação (GRK-07).
3. The instalador SHALL NOT alterar, renomear nem apagar outro arquivo da pasta de hooks do Grok, inclusive `orca-status.json`, nem `~/.cursor/hooks.json` por causa do Grok (GRK-07).
4. IF `sentinel.json` é um link simbólico, mesmo quebrado THEN o `install` e o `uninstall` SHALL NOT segui-lo, substituí-lo nem removê-lo, e SHALL avisar qual arquivo e como resolver (GRK-07).
5. IF `sentinel.json` existe e tem handler que não é do Sentinel THEN o `install` SHALL guardá-lo em `sentinel.json.sentinel-bak-<data>` antes de gravar, e o `uninstall` SHALL mantê-lo e avisar (GRK-07).
6. WHEN o `install` roda duas vezes THEN o segundo SHALL deixar o arquivo idêntico (GRK-06).
7. WHEN o Grok é detectado e não está em `--skip-agent` THEN o `install` SHALL integrá-lo sem perguntar e imprimir o que gravou e que o Grok só roda hooks em pasta confiável (GRK-06).
8. The instalador SHALL detectar o Grok pela pasta do Grok ou por um `grok`, `agent` ou `cursor-agent` do `PATH` que resolve para o Grok Build, e SHALL NOT tomar outro programa chamado `grok` por ele (GRK-06).
9. The instalador SHALL detectar o Cursor antigo por `~/.local/share/cursor-agent/versions` com ao menos uma versão, por um `agent` ou `cursor-agent` do `PATH` que não é o Grok, ou por `~/.cursor` sem Grok presente (GRK-06).
10. WHEN o usuário passa `--agent grok` THEN o instalador SHALL integrar o Grok mesmo sem detectá-lo e gravar a escolha (GRK-06).
11. WHEN o usuário passa `--skip-agent grok` THEN o instalador SHALL remover o `sentinel.json` do Sentinel, gravar a escolha e não tocar nos outros agentes (GRK-06).
12. The resumo do `install` SHALL NOT dizer que o Grok Build ainda não é suportado (GRK-12).
13. WHEN o `uninstall` roda THEN o instalador SHALL remover o `sentinel.json` do Sentinel e manter os outros arquivos com o mesmo conteúdo (GRK-07).
14. WHEN `sentinel update --version` instala um destino que não conhece o Grok THEN o update SHALL remover o `sentinel.json` do Sentinel antes de rodar o `install` antigo e dizer que removeu (GRK-07).
15. IF essa remoção falha THEN o update SHALL parar antes de trocar o binário (GRK-07).

**Independent Test**: Num HOME de teste com `orca-status.json`: `install` duas vezes, `update --version v0.5.0`, `uninstall`; o arquivo do Orca fica byte a byte igual.

---

### P1: Abrir ⭐ MVP

**User Story**: Como dev, quero voltar a uma sessão do Grok pelo cartão.

**Why P1**: GRK-05.

**Acceptance Criteria**:

1. WHEN o hook do Grok acha o processo do Grok pela regra `Marcador` do spike THEN ele SHALL enviar `agent_pid`, `agent_starttime` e a origem do Orca (GRK-05).
2. IF o hook não acha o processo THEN ele SHALL enviar o evento sem `agent_pid` e sem origem (GRK-05).
3. WHEN `Abrir` é usado numa sessão do Grok de fora do Orca cujo processo morreu THEN o daemon SHALL abrir um terminal no diretório dela com `grok --resume <id>` (GRK-05).
4. WHEN `Abrir` é usado numa sessão do Grok com origem Orca THEN o daemon SHALL seguir a regra da AD-048 (GRK-05).
5. WHEN `Abrir` retoma uma sessão do Cursor e `~/.local/share/cursor-agent/versions/<v>/cursor-agent` existe THEN o daemon SHALL usar o da versão mais nova com `--resume <id>` (GRK-05).
6. IF não há Cursor antigo nessa pasta e o Grok está instalado THEN `Abrir` de uma sessão do Cursor SHALL mostrar o aviso com o diretório, sem retomar (GRK-05).
7. IF os argumentos de qualquer ancestral do hook têm `agent leader` THEN o hook SHALL enviar o evento sem `agent_pid` e sem origem, qualquer que seja o nome do executável (GRK-05).
8. WHEN `Abrir` é usado numa sessão do Grok sem `agent_pid` e sem origem THEN o daemon SHALL ativar o worktree do Orca que contém o `cwd` da sessão e, sem ele, mostrar o diretório e `grok --resume <id>`, sem abrir terminal e sem usar pid nem ambiente de processo (GRK-05).

**Independent Test**: Com um terminal falso, `Abrir` numa sessão do Grok morta registra `grok --resume <id>`.

---

### P2: Memória e documentação

**User Story**: Como dono, quero o widget leve e a documentação dizendo o que existe.

**Why P2**: Fecha a release.

**Acceptance Criteria**:

1. WHEN o widget roda no modo leve no tamanho inicial com dez sessões de quatro agentes THEN `measurements.md` SHALL registrar a mediana de 5 rodadas, com Anonymous + Swap em 25 MB ou menos e RSS em 80 MB ou menos (GRKNF-03).
2. The README SHALL listar o Grok Build como agente só de observação, o arquivo de hooks, a exigência de pasta confiável e `--skip-agent grok` (GRKNF-04).
3. WHEN o release com o Grok sai THEN o FAQ em português e em inglês SHALL listar o Grok Build como suportado, só em texto, sem data futura e sem logotipo (GRK-12).

**Independent Test**: Abrir `measurements.md`, o README e a página construída.

---

## Edge Cases

- IF o Grok e o Claude usam o mesmo id de sessão THEN o daemon SHALL tratá-las como sessões diferentes (chave `grok:<id>`).
- WHEN um `Stop` que rodou é seguido de `StopCancelled` do mesmo `promptId` THEN o daemon SHALL notificar uma vez só.
- WHEN chega um fim de turno de um `promptId` que nunca teve início THEN o daemon SHALL aplicá-lo (`Terminou`).
- IF um hook de `Stop` de terceiro mantém o Grok trabalhando THEN o cartão SHALL ficar `Terminou` até o próximo `UserPromptSubmit` (limite conhecido, sem código).

---

## Requirement Traceability

IDs `GRK-01` a `GRK-12` são os do PRD; `GRK-13` é o spike. `GRKNF-01` a `GRKNF-05` são `NF-01` a `NF-05` do PRD.

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| GRK-01 | Sessão no painel | Tasks | Pending |
| GRK-02 | Sessão no painel | Tasks | Pending |
| GRK-03 | Sessão no painel | Tasks | Pending |
| GRK-04 | Sessão no painel | Tasks | Pending |
| GRK-05 | Abrir | Tasks | Pending |
| GRK-06 | Instalar | Tasks | Pending |
| GRK-07 | Instalar | Tasks | Pending |
| GRK-08 | Sessão no painel | Tasks | Pending |
| GRK-09 | Sessão no painel | Tasks | Pending |
| GRK-10 | Sessão no painel | Tasks | Pending |
| GRK-11 | Sessão no painel | Tasks | Pending |
| GRK-12 | Instalar; Documentação | Tasks | Pending |
| GRK-13 | Spike | Tasks | Pending |
| GRKNF-01 | Spike; Sessão no painel | Tasks | Pending |
| GRKNF-02 | Sessão no painel (rotas e token de hoje) | Tasks | Pending |
| GRKNF-03 | Memória | Tasks | Pending |
| GRKNF-04 | Documentação | Tasks | Pending |
| GRKNF-05 | Sessão no painel (fixtures por versão) | Tasks | Pending |

---

## Sources

- `docs/PRD Grok Build como agente (depois do 0.5.0).md` - fora do git; aprovado pelo dono em 26/12.
- Decisões do dono e do Tech Lead de 26/12, passadas pelo coordenador; AD-071 em `.specs/STATE.md`.
- Guia `10-hooks.md` e `17-sessions.md` que acompanha o Grok Build 2.0.25 (`~/.grok/docs/user-guide/`), lido sem executar o Grok. Tudo que vem dele é confirmado no spike.
- `.specs/features/multiagente/` (AD-057, AD-058, AD-061, AD-065) e o PR 112.
- O levantamento `/tmp/opencode/sentinel-0.5.0-riscos.md` não existe mais; nada daqui depende dele.

---

## Success Criteria

- [ ] `spike.md` com payload real, marcador e decisão.
- [ ] O dono usa o Grok junto com o Claude por alguns dias: início e fim corretos, sem botão sem efeito.
- [ ] `install`, `uninstall` e a volta de versão deixam os hooks de terceiros idênticos.
- [ ] Memória medida dentro da AD-032 com quatro agentes.
- [ ] Quem não usa o Grok não percebe diferença.
