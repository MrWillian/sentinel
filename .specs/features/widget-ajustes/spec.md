# Ajustes de uso do widget Specification

**Approved**: 2026-12-13 - user: "Aprovo, pode implementar"

## Problem Statement

No uso diário o cartão de sessão mostra cerca de três palavras da saída, a lista acumula sessões terminadas e a janela tem tamanho fixo. Esta feature põe `Abrir` embaixo e dá 2 linhas à saída, tira sozinha as sessões em `Terminou` e deixa o usuário redimensionar a janela. Nada muda no fluxo de aprovação.

## Goals

- [ ] Ler a saída da sessão no cartão em até 2 linhas, sem abrir o terminal.
- [ ] A lista guarda só o que ainda interessa: `Terminou` sai depois de 2 minutos vistos.
- [ ] O usuário escolhe o tamanho da janela e ele volta ao reabrir.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Botões do cartão de `Pede permissão` | Já ficam embaixo (PRD) |
| Mudar o que o daemon corta ou escapa na saída | AJU-NF-01 do PRD |
| Expirar sessões no daemon, no `sentinel status` ou na notificação | AJU-04 depende de o widget estar expandido, e só o widget sabe disso |
| Redimensionar a pílula recolhida | A pílula toma o tamanho do próprio texto (AD-036) |
| Tempo de expiração configurável, ou expirar outros estados | AJU-05 |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Onde a expiração acontece | Só no widget; o widget não manda `dismiss` | Só o widget sabe se está expandido (AJU-04). Decisão de design delegada pelo PRD e pelo handoff | y |
| Contagem dos 2 minutos | Soma o tempo em que a janela está expandida; recolher pausa, expandir continua | Texto do AJU-04: "os 2 minutos só contam com o widget expandido" | y |
| Widget fechado e reaberto | A contagem recomeça do zero e a sessão terminada reaparece por 2 minutos | O widget não grava sessões em disco (AD-016); o daemon esquece a sessão em 60 min Dono, 2026-12-13 (AD-043) | y |
| `×` em `Esperando você` | Continua sem `×` | AD-019; o mockup desenha o `×` nos dois cartões Dono, 2026-12-13 (AD-040) | y |
| Qual pedaço da saída aparece nas 2 linhas | O final, com `…` no começo | O daemon entrega os últimos 200 caracteres; cortar no fim mostraria um pedaço do meio da resposta Dono, 2026-12-13 (AD-041) | y |
| Tamanho mínimo da janela | 340 px de largura e 360 px de altura | 340 px é a largura em que o cabeçalho e os botões já cabem (AD-024) Dono, 2026-12-13 (AD-042) | y |
| Teste técnico de redimensionamento | É a primeira task da fase P3; se não passar, a fase para e o dono decide entre adiar e só alargar | PRD, riscos | y |
| Memória com a janela grande | A meta de AD-032 vale no tamanho inicial; o teste técnico mede a janela maximizada e reporta | O buffer de desenho cresce com a área da janela Dono, 2026-12-13 (AD-044) | y |

**Open questions:** none - all resolved above.

---

## User Stories

### P1: Ler a saída no cartão ⭐ MVP

**User Story**: Como dev com várias sessões, quero ver a saída em 2 linhas e o botão embaixo, para saber o que a sessão respondeu sem abrir o terminal.

**Why P1**: É o que o dono não consegue fazer hoje.

**Acceptance Criteria**:

1. WHEN uma sessão em `Terminou` aparece na lista THEN o widget SHALL desenhar o cartão como na coluna "Proposta" de `.specs/features/widget-ajustes/captures/cartao-botoes-embaixo.png`: ícone, nome e saída em cima, `×` no canto superior direito ao lado do nome, e `Abrir` numa linha própria abaixo, na largura do cartão (AJU-01).
2. WHEN uma sessão em `Esperando você` aparece na lista THEN o widget SHALL desenhar o mesmo cartão com `Abrir` abaixo e sem `×` (AJU-01).
3. WHEN o usuário clica em `Abrir` no cartão THEN o widget SHALL chamar `POST /v1/sessions/{id}/open` como hoje (AJU-01).
4. WHEN o usuário clica em `×` no cartão THEN o widget SHALL chamar `POST /v1/sessions/{id}/dismiss` como hoje (AJU-01).
5. The widget SHALL manter sem `Abrir` e sem `×` os cartões de sessão em `Rodando` e em `Pede permissão`, e os botões do pedido onde estão (AJU-01).
6. WHEN a saída da sessão não cabe em uma linha THEN o widget SHALL mostrá-la em 2 linhas na coluna de texto, quebrando entre palavras e, se a palavra não couber, entre caracteres (AJU-02).
7. WHEN a saída não cabe em 2 linhas THEN o widget SHALL mostrar o final dela, com `…` no começo (AJU-02).
8. WHEN a saída cabe em uma linha THEN o widget SHALL mostrá-la em 1 linha, sem `…`, dentro das **duas** linhas reservadas para o trecho (AJU-02, AD-045).
9. WHEN a sessão em `Esperando você` ou `Terminou` não tem saída THEN o widget SHALL mostrar `<Estado> · <tempo>` em 1 linha, como hoje (AJU-02).
10. IF a saída tem 200 caracteres sem nenhum espaço THEN a janela SHALL continuar com a mesma largura (AJU-02).
11. The widget SHALL mostrar a saída como texto puro, com os escapes que o daemon entrega, sem interpretar marcação (AJU-08).

**Independent Test**: Encerrar um turno com resposta de várias frases: o cartão mostra 2 linhas com o fim da resposta, `Abrir` embaixo e `×` ao lado do nome.

---

### P2: Sessões terminadas somem

**User Story**: Como dev, quero que as sessões terminadas saiam sozinhas, para a lista mostrar só o que ainda interessa.

**Why P2**: Limpa a lista; o `×` já resolve à mão.

**Acceptance Criteria**:

1. WHEN uma sessão soma 120 segundos em `Terminou` com o widget expandido THEN o widget SHALL tirá-la da lista em até 1 segundo (AJU-03).
2. WHILE uma sessão está expirada o widget SHALL deixá-la fora da contagem do cabeçalho e da pílula (AJU-03).
3. WHEN a última sessão visível expira THEN o widget SHALL mostrar `Nenhuma sessão ativa` (AJU-03).
4. WHILE o widget está recolhido o widget SHALL parar a contagem dos 120 segundos e manter a sessão na contagem da pílula (AJU-04).
5. WHEN o usuário expande o widget THEN o widget SHALL continuar a contagem de cada sessão de onde parou (AJU-04).
6. WHEN uma sessão expirada recebe um evento novo que muda o estado ou o `state_since` THEN o widget SHALL mostrá-la de novo e zerar a contagem (AJU-03).
7. WHEN o stream reconecta e manda a mesma sessão com o mesmo `state_since` THEN o widget SHALL manter a contagem acumulada (AJU-03).
8. The widget SHALL manter na lista, sem prazo, as sessões em `Esperando você`, `Pede permissão` e `Rodando` (AJU-05).
9. The widget SHALL expirar sem mandar nada ao daemon: `sentinel status` e a notificação de status continuam como hoje (AJU-03).
10. The widget SHALL contar os 120 segundos com relógio monotônico (`CLOCK_MONOTONIC`), de modo que o tempo com o PC suspenso não conte (AJU-04).

**Independent Test**: Com o widget expandido, encerrar um turno: a sessão some em 2 minutos. Repetir recolhido por 3 minutos: a pílula ainda conta `1 terminou`; expandir e ela some 2 minutos depois.

---

### P2: Redimensionar a janela

**User Story**: Como dev, quero escolher o tamanho da janela, para o widget caber ao lado do que estou fazendo.

**Why P2**: Depende do teste técnico.

**Acceptance Criteria**:

1. WHILE o Pin está desligado e o widget está expandido, WHEN o usuário arrasta uma borda ou um canto THEN a janela SHALL acompanhar o ponteiro em largura, altura ou nas duas (AJU-06).
2. WHILE o Pin está ligado o widget SHALL manter tamanho e posição ao arrastar qualquer borda, canto ou o cabeçalho do widget, e publicar tamanho mínimo igual ao máximo, de modo que o redimensionamento do gerenciador de janelas (Alt+F8 no GNOME) não mude o tamanho (AJU-06).
3. WHEN o usuário liga ou desliga o Pin THEN o widget SHALL travar ou liberar o redimensionamento na hora, sem mudar o tamanho atual (AJU-06).
4. WHEN não há tamanho salvo THEN o widget SHALL abrir com 340 × 620 px (AJU-06).
5. IF o usuário arrasta abaixo de 340 px de largura ou de 360 px de altura THEN a janela SHALL parar nesse mínimo (AJU-10).
6. WHILE a janela está no tamanho mínimo o widget SHALL mostrar `Aprovar`, `Negar`, `Sempre`, `Abrir` e `×` sem corte horizontal, alcançáveis pela rolagem vertical (AJU-10).
7. WHEN o usuário expande o widget depois de recolher THEN a janela SHALL voltar ao tamanho escolhido (AJU-07).
8. WHEN o tamanho para de mudar THEN o widget SHALL gravar largura e altura no `widget.json` em até 1 segundo (AJU-07).
9. WHEN o widget é reaberto THEN a janela SHALL abrir com o tamanho salvo (AJU-07).
10. IF o tamanho salvo não existe ou não pode ser lido THEN o widget SHALL usar 340 × 620 px e manter `x`, `y`, `collapsed` e `pinned` (AJU-07).
11. IF o tamanho salvo é menor que o mínimo ou maior que a área útil THEN o widget SHALL limitá-lo a esses valores, usando a área útil do monitor que contém o ponto `(x, y)` salvo ou, se nenhum contém, a do monitor primário (AJU-07).
12. The widget SHALL manter no modo leve, no tamanho 340 × 620 px e com até 3 sessões, memória anônima de até 25 MB e RSS de até 80 MB, medidas com saídas reais de várias linhas (AJU-09).
13. WHILE o widget está recolhido o widget SHALL não gravar largura e altura; o tamanho salvo é sempre o da janela expandida (AJU-07).
14. IF um widget de versão anterior lê os arquivos gravados por esta versão THEN ele SHALL manter `x`, `y`, `collapsed` e `pinned` (AJU-07).

**Independent Test**: Desligar o Pin, arrastar o canto até cerca de 500 × 800, fechar e reabrir: a janela volta com o mesmo tamanho. Ligar o Pin: as bordas não respondem.

---

## Edge Cases

- WHEN uma sessão em `Terminou` recebe um pedido de permissão THEN o widget SHALL tratá-la como `Pede permissão`, sem prazo.
- WHEN o daemon está parado e o widget segue expandido THEN a contagem dos 120 segundos SHALL continuar.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| AJU-01 | P1: Ler a saída no cartão | Design | Pending |
| AJU-02 | P1: Ler a saída no cartão | Design | Pending |
| AJU-03 | P2: Sessões terminadas somem | - | Pending |
| AJU-04 | P2: Sessões terminadas somem | - | Pending |
| AJU-05 | P2: Sessões terminadas somem | - | Pending |
| AJU-06 | P2: Redimensionar a janela | - | Pending |
| AJU-07 | P2: Redimensionar a janela | - | Pending |
| AJU-08 | P1: Ler a saída no cartão (AJU-NF-01) | Design | Pending |
| AJU-09 | P2: Redimensionar a janela (AJU-NF-02) | - | Pending |
| AJU-10 | P2: Redimensionar a janela (AJU-NF-03) | - | Pending |

**Coverage:** 10 total, 0 mapped to tasks, 10 unmapped.

---

## Differences from the source

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| `×` no cartão de `Esperando você` | Sem `×` (AD-019) | y - AD-040 |
| Cores e fonte próprias do mockup | Tema GTK do sistema, claro ou escuro, como hoje | y - AD-040 |

## Sources

- `docs/PRD Ajustes de uso do widget.md` - requisitos, prioridades e ordem.
- ![cartao-botoes-embaixo](captures/cartao-botoes-embaixo.png) - binding - coluna "Proposta": cartões de `Esperando você` e `Terminou` com o botão embaixo (mockup: https://claude.ai/artifact/DW3zgVRSFjFKdxqJPeuFCL).
- `.specs/STATE.md` - AD-016, AD-019, AD-029, AD-032, AD-036, AD-040 a AD-044 (AD-042 substitui AD-024).

---

## Success Criteria

- [ ] O dono lê no cartão o final da resposta sem abrir o terminal.
- [ ] Depois de um dia de uso, a lista não acumula sessões terminadas já vistas.
- [ ] O tamanho escolhido sobrevive a fechar e reabrir o widget.
