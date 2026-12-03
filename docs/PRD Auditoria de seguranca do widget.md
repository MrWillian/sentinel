# PRD: Auditoria de segurança do widget

Nov 29, 2026 · PM (bot) · Prioridade: **P0**

## Visão geral

**Problema.** O fluxo de permissão (notificação) já passou por duas rodadas de auditoria e correção (`endurecimento-aprovacao`, `aprovacao-sem-ocultos`), que acharam e corrigiram problemas reais: cliques forjados em pedidos antigos, token sem checagem de dono do processo, texto de comando com caracteres invisíveis/bidi escondendo o conteúdo real, regra de "Sempre permitir" gravando mais do que o botão dizia. O widget (`sentinel-widget`, fases 1–6, PR #10) é um cliente novo da mesma API, com uma API nova (`GET /v1/stream`, `POST /v1/requests/{id}/decision`), e nunca passou por esse processo. Hoje o widget é o caminho esperado para a maioria das decisões (a notificação vira reserva quando ele está conectado — D-1 da spec `widget-flutuante`), então qualquer furo nele tem o mesmo peso que um furo na notificação.

**Evidência de que vale a pena procurar:** a própria spec do widget já deixou pelo menos uma checagem de segurança como decisão **não confirmada**: "Checagem do dono da porta no widget" (o widget deveria repetir a checagem de AD-008 — `/proc/net/tcp`, uid do processo — antes de mandar o token; a spec assume que sim, mas isso não virou um AD nem foi verificado).

**Solução proposta.** Repetir, para o widget, o mesmo processo que gerou `endurecimento-aprovacao` e `aprovacao-sem-ocultos`: uma auditoria item a item das superfícies novas, cada achado virando uma pergunta ao dono (como AD-006 a AD-010) e, quando aprovado, uma correção com teste.

**Escopo deste documento.** Só o widget e os endpoints que ele introduziu (`/v1/stream`, `/v1/requests/{id}/decision`) e o arquivo de estado local (`widget.json`). Não cobre de novo o que já foi auditado na notificação.

## Objetivos e métricas

O objetivo é fechar esta auditoria antes de considerar o passo 3 (widget) validado para uso diário com confiança — isto é, antes de contar os clicks do widget como decisões "confiáveis" nas métricas de uso real de 2 semanas.

| Métrica | Meta | Como medir |
| --- | --- | --- |
| Itens da checklist abaixo revisados | 100% | Esta auditoria |
| Achados classificados (risco real vs. não aplica) | 100%, com decisão registrada (AD-0xx) | `.specs/STATE.md` |
| Achados de risco Alto corrigidos | 100% antes de encerrar | PR(s) de correção |
| Regressão nos testes existentes do widget | 0 | `dev/cargo test` |

## Usuário-alvo e cenários

Mesmo usuário do MVP e do widget: o dono, em uma máquina Linux onde outros processos locais (dele mesmo, de outro usuário do sistema, ou software malicioso instalado por acidente) podem tentar falar com o daemon.

**Cenários a cobrir na auditoria:**

1. Outro processo local abre `GET /v1/stream` sem ser o widget — ele vê os pedidos pendentes (comando, conteúdo) antes de decidir se tem o token certo?
2. Outro processo manda `POST /v1/requests/{id}/decision` para um pedido que o widget ainda não mostrou — ele consegue aprovar antes do widget renderizar o aviso (⚠ fora do sandbox, corte de texto)?
3. O conteúdo de um comando ou de um `Edit`/`Write` com caracteres invisíveis/bidi chega ao widget sem os escapes que a notificação já aplica (AD-006), e o dono aprova sem ver o conteúdo real?
4. O socket em `127.0.0.1:<porta>` pertence a outro uid (ex.: outro usuário na mesma máquina) e o widget ainda assim manda o token.
5. O arquivo `widget.json` (posição/modo da janela) é lido sem validação e usado para algo além de posição/modo.
6. Dois widgets conectados ao mesmo tempo — um decide, o outro mostra estado inconsistente por uma janela de tempo que poderia ser explorada (double-decision, race).

## Checklist da auditoria (requisitos funcionais)

| ID | Item | Prioridade |
| --- | --- | --- |
| AUD-01 | Confirmar se o widget repete a checagem de dono do socket (AD-008) antes de mandar o token em toda chamada, inclusive na abertura do stream — hoje é um "n" (não confirmado) na spec `widget-flutuante` | Alta |
| AUD-02 | Confirmar que `GET /v1/stream` exige o token antes de mandar qualquer evento (inclusive o `snapshot` inicial) — um 401 sem token nunca deve vazar conteúdo de pedido pendente | Alta |
| AUD-03 | Confirmar que o conteúdo mostrado no widget (comando, `Novo conteúdo:` de Edit/Write, trecho da última mensagem) passa pelas mesmas regras de escape e corte da notificação (AD-006, AD-009) e não um caminho de renderização separado que esqueceu delas | Alta |
| AUD-04 | Confirmar que `can_always` calculado pelo daemon (WID-12) realmente impede o botão "Sempre permitir" de aparecer quando `dangerouslyDisableSandbox` está ligado, e que o endpoint rejeita (`409`) uma tentativa de `always` mesmo que o widget tenha um bug de UI | Alta |
| AUD-05 | Confirmar que uma decisão só é aceita uma vez por pedido (`409` na segunda), e que não há janela de corrida entre dois clientes conectados decidindo o mesmo pedido ao mesmo tempo | Alta |
| AUD-06 | Revisar o arquivo `$XDG_STATE_HOME/sentinel/widget.json`: permissões do arquivo, validação ao ler (um arquivo corrompido ou editado à mão não pode travar o widget nem virar vetor de nada além de posição/tamanho de janela) | Média |
| AUD-07 | Confirmar que fechar, travar ou matar o widget nunca produz uma decisão (`allow`) — WID-18 já promete isso; validar com teste, não só leitura do código | Alta |
| AUD-08 | Confirmar que o keep-alive do stream (`: ping` a cada 15 s) não é usado como vetor de negação de serviço local (um cliente que nunca lê o stream, muitos clientes abertos) | Baixa |
| AUD-09 | Verificar se o `ldd` do binário de release realmente não carrega bibliotecas inesperadas além do esperado para GTK4/libadwaita (checagem já citada em `verification.md` da fase 6 — confirmar que continua assim após qualquer mudança) | Baixa |

## Requisitos não funcionais

| ID | Categoria | Requisito |
| --- | --- | --- |
| RNF-01 | Confiabilidade | Nenhuma correção desta auditoria pode enfraquecer RNF-01 do MVP: na dúvida, "sem decisão", nunca `allow` |
| RNF-02 | Não regressão | Toda correção vem com teste que falha sem ela e passa com ela, como nas auditorias anteriores |
| RNF-03 | Registro | Cada achado vira uma decisão em `.specs/STATE.md` (AD-0xx), mesmo quando a decisão é "não é risco, não muda nada" |

## Riscos, premissas e questões em aberto

**Premissa:** o processo de `endurecimento-aprovacao`/`aprovacao-sem-ocultos` (pergunta ao dono por achado, opção recomendada, registro como AD) funcionou bem e deve se repetir aqui, sem reinventar o formato.

**Risco:** achar um problema de risco Alto (ex.: AUD-01 confirmado como furo real) atrasa a validação do widget para uso diário — aceitável, é exatamente o que a auditoria existe para prevenir.

**Questão em aberto:** se o escopo desta auditoria deve incluir também uma nova rodada de "fuzz"/testes adversariais automatizados no contrato do stream, ou se a checklist acima, revisada manualmente, é suficiente para este ciclo (como foram as duas auditorias anteriores).

## Roadmap

Esta auditoria é um fechamento de pendência do passo 3, não um novo passo do roadmap do PRD MVP. Ao final, os achados entram como novos AD- em `.specs/STATE.md`, e correções de risco Alto viram tasks de uma spec própria (ex.: `endurecimento-widget`), seguindo o mesmo padrão das duas specs de hardening já existentes.
