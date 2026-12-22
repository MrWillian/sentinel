# PRD: Sessões de outros agentes no Sentinel (0.5.0)

**Status: Aprovado pelo dono em 20/12** · Dez 20, 2026 · PM (bot) · Spec em `.specs/features/multiagente/` · A implementação pode começar a partir de 20/12 (AD-064)

Base técnica: discovery do Tech Lead (custos, riscos e `arquivo:linha`). Este PRD não repete o discovery; decide o que o usuário vê e o que fica de fora.

## Visão geral

**Problema.** O Sentinel só enxerga o Claude Code. Quem usa Cursor CLI ou opencode junto com o Claude tem de olhar vários terminais para saber qual agente terminou, qual espera resposta e qual pede permissão. O widget resolve isso só para uma parte das sessões, então perde o sentido de "painel único".

**Solução.** O widget e as notificações passam a mostrar sessões de mais de um agente, cada uma com o nome do agente. Onde o agente permite, o usuário aprova e nega pelo Sentinel como já faz hoje. Onde não permite, o cartão deixa claro que a sessão só pode ser observada.

**Por que agora.** Quem usa vários agentes ao mesmo tempo precisa de um painel único: sem ele, cada agente exige um terminal olhado à parte e o Sentinel só serve a quem usa o Claude.

**Premissas já decididas pelo Tech Lead** (o PRD as respeita):

1. A entrega vem em etapas: (0) dois testes curtos, (1) núcleo agnóstico de agente, (2) opencode e opencode2 observando e aprovando, (3) Cursor CLI só observando.
2. Aprovar pelo Cursor e o editor do Cursor ficam fora desta versão. Só entram se o teste da etapa 0 mostrar que dá para não pedir aprovação do que o Cursor já libera sozinho.
3. O Sentinel não depende do Orca como fonte dos eventos, porque o produto é para quem não usa o Orca.
4. A integração é opt-in por agente instalado, por flag e por escolha gravada, sem pergunta. O `sentinel install` acrescenta hooks e plugin sem apagar os de terceiros.
5. O rótulo do agente fica escondido enquanto há um agente só na lista e aparece a partir do segundo. O rótulo do Cursor é `Cursor`.

## Objetivos e métricas

| Objetivo | Meta | Como medir |
| --- | --- | --- |
| Uma visão única das sessões | Com Claude, opencode e Cursor abertos, o widget lista as sessões dos três | Teste manual com os três agentes ao mesmo tempo |
| Claude sem regressão | Nenhuma mudança de comportamento para quem só usa Claude | Testes existentes passam; uso diário do dono sem diferença |
| opencode igual ao Claude | Aprovar, negar e "sempre permitir" funcionam pelo widget e pela notificação | Passeio manual por tipo de pedido (comando, escrita, pergunta) |
| Cursor honesto | Estado correto de rodando e terminou; nenhum botão que não funciona | Passeio manual; nenhum caso de botão sem efeito |
| Nenhuma sessão fantasma | Sessão que terminou ou morreu sai da lista no mesmo prazo de hoje | Mesma regra de expiração atual |
| Instalação segura | `install` e `uninstall` não apagam hooks de terceiros (Orca, rtk) | Comparar os arquivos antes e depois |
| Custo do widget mantido | Continua dentro do AD-032 (Anonymous ≤25 MB, RSS ≤80 MB) com três agentes | Medição como em `measurements.md` |

## Usuário-alvo e cenários

**Público.** Devs que usam mais de um agente de IA no terminal no mesmo dia, no Linux. Primeiro o dono (Claude + opencode + Cursor CLI, com Orca). Depois quem não usa o Orca: por isso nada pode depender dele.

**Cenários.**

1. *Três agentes, uma tela.* O dev deixa o Claude refatorando, o opencode rodando testes e o Cursor CLI escrevendo docs. Olha o widget e vê quem roda, quem terminou e quem espera.
2. *Aprovar sem trocar de terminal (opencode).* O opencode pede permissão para um comando. A notificação e o cartão aparecem como os do Claude. O dev aprova e o agente segue.
3. *Só observar (Cursor).* O Cursor CLI termina um turno. O cartão mostra `Terminou`, com o nome do agente e o botão `Abrir`. Não há `Aprovar` nem `Negar`, e o cartão diz por quê.
4. *Quem só usa Claude.* Nada muda, exceto o nome do agente no cartão, que pode ficar discreto (ver premissa 5).

## O que o usuário vê, por agente

Regra geral: o cartão é o mesmo de hoje. Mudam o rótulo do agente e o que está disponível.

| | Claude Code | opencode / opencode2 | Cursor CLI |
| --- | --- | --- | --- |
| Aparece no widget e na pílula | Sim | Sim | Sim |
| Rótulo do agente no cartão | Sim | Sim | Sim |
| `Rodando` / `Terminou` | Sim | Sim | Sim |
| `Esperando você` | Sim | Sim (perguntas do agente) | Aproximado: fim de turno vira `Terminou`, não `Esperando você` (ver pergunta 3) |
| `Pede permissão` | Sim | Sim | Não aparece como pedido |
| `Aprovar` / `Negar` | Sim | Sim | Não, só observar |
| "Sempre permitir" | Sim | Sim | Não |
| `Abrir` | Foco, Orca ou retomada | Foco, Orca ou retomada (`opencode -s <sessão>`) | Foco, Orca ou retomada (`agent --resume <sessão>`) |

**Rótulo do agente.** Nome curto do agente no cartão, ao lado do nome da sessão (por exemplo `opencode`). Vale também nas notificações. O `opencode2` aparece como `opencode`, porque é o mesmo programa.

**Como o widget mostra que uma sessão só pode ser observada.**

- Em vez dos botões `Aprovar`/`Negar`, o cartão mostra uma linha curta no lugar: `Só observação neste agente`.
- O cartão de observação nunca usa o estado `Pede permissão` nem o contador âmbar de pendências (V3): ele não pode gerar uma pendência que o usuário não consegue resolver.
- O contador de `Rodando` e o de `Terminou` incluem as sessões de observação normalmente.
- Se o agente passa a aceitar resposta de fora (por exemplo, o dono ativa o modo no futuro), o cartão passa a mostrar os botões sem ação do usuário.
- A frase aparece também ao passar o mouse sobre o rótulo do agente, com o motivo em linguagem simples ("o Cursor não avisa o Sentinel quando pede permissão").

**Instalação e primeiro uso.**

- `sentinel install` não faz perguntas, porque o `sentinel update` o roda sem terminal. Ele integra por padrão os agentes detectados.
- `--agent <nome>` escolhe um agente e `--skip-agent <nome>` o deixa de fora. A escolha fica gravada e o `update` reaplica a mesma escolha.
- O resumo impresso no fim lista, por agente, o que foi acrescentado e onde, e o que o `uninstall` remove.
- Se o agente não está instalado, o `install` não menciona nem toca nele.
- Hooks e plugins de terceiros (Orca, rtk) permanecem como estão.

## Requisitos funcionais

| ID | Requisito |
| --- | --- |
| AGE-01 | Cada sessão sabe de qual agente é e o widget mostra o nome do agente no cartão e na notificação. |
| AGE-02 | Os eventos dos agentes chegam ao daemon num formato único. Sessões antigas e o hook atual do Claude continuam aceitos sem mudança de comportamento. |
| AGE-03 | Cada agente declara se permite aprovar de fora. Quando não permite, o cartão não mostra `Aprovar`/`Negar` e mostra `Só observação neste agente`. |
| AGE-04 | Uma sessão que só pode ser observada nunca entra em `Pede permissão` e não soma no contador âmbar. |
| AGE-05 | opencode e opencode2 aparecem como um agente só, `opencode`. |
| AGE-06 | No opencode, o usuário aprova uma vez, aprova sempre ou nega pelo widget e pela notificação, e o agente reage. |
| AGE-07 | No opencode, perguntas do agente ao usuário aparecem como `Esperando você`. |
| AGE-08 | No Cursor CLI, o usuário vê `Rodando` e `Terminou` de cada sessão e consegue `Abrir`. |
| AGE-09 | `Abrir` retoma a sessão com o comando do próprio agente, seguindo a regra de origem da spec `abrir-origem` (sessão do Orca abre no Orca; sessão de fora, como hoje). |
| AGE-10 | A integração é opt-in por agente, por `--agent`/`--skip-agent` e pela escolha gravada, sem pergunta interativa. O `install` integra os agentes detectados e imprime o que acrescentou. O `update` reaplica a mesma escolha. O `uninstall` desfaz só o que o Sentinel acrescentou. |
| AGE-11 | A instalação nunca apaga nem reordena hooks e plugins de terceiros. |
| AGE-12 | O resumo da sessão de cada agente segue a regra de `PRD Resumo da sessao limpo` (sem `NO_REPLY` e sem quebras de linha cruas). Se o agente não fornece texto, o cartão aparece sem resumo. |
| AGE-13 | Evento de formato não reconhecido (versão nova, campo renomeado) nunca quebra o agente. Ele aparece no `sentinel status` como "integração <agente>: eventos não reconhecidos desde <data/hora>", e o widget mostra um aviso discreto por agente, no cabeçalho ou na pílula, não um cartão por sessão. Quando a sessão é identificável, o cartão dela continua com o último estado conhecido. |
| AGE-14 | Com o daemon fora do ar, o agente segue com o fluxo próprio dele (nenhum agente fica travado esperando o Sentinel). |

## Requisitos não funcionais

| ID | Requisito |
| --- | --- |
| NF-01 | Segredos nunca são gravados em log, evento ou cartão. O Sentinel lê credenciais de cada agente só no momento de usar. |
| NF-02 | Comunicação continua só em `127.0.0.1` com token. Nenhuma credencial de agente sai da máquina. |
| NF-03 | Memória do widget dentro do AD-032, medida com três agentes e dez sessões, no modo leve (cairo) e no tamanho inicial. |
| NF-04 | Cada integração pode ser desligada sem afetar as outras. |
| NF-05 | Mudanças de API dos agentes (opencode v2 é marcado como experimental; os docs do Cursor mudam de nome e estrutura) são cobertas por testes de contrato com exemplos reais de cada versão. |

## Critérios de sucesso (para dizer que a 0.5.0 está pronta)

1. Os dois testes da etapa 0 têm resultado escrito e o dono decidiu o que fazer com o Cursor (aprovar, só observar ou fora).
2. O dono usa por uma semana Claude + opencode juntos e aprova pedidos do opencode pelo widget sem voltar ao terminal.
3. O dono usa o Cursor CLI junto e o cartão mostra início e fim corretos, sem nenhum botão que não funciona.
4. Quem só usa Claude não percebe diferença, exceto o rótulo.
5. `install` e `uninstall` em uma máquina com Orca e rtk deixam os arquivos dessas ferramentas idênticos aos de antes.
6. Memória medida e dentro do AD-032.

## Fora do escopo (0.5.0)

- Aprovar e negar pelo Cursor (CLI e editor), a menos que o teste da etapa 0 mostre que dá para não pedir o que o Cursor já libera sozinho.
- Cursor editor (IDE) em qualquer modo.
- Depender do Orca como fonte de eventos.
- Aprovar em sessões que o Sentinel não iniciou e cujo agente não aceita resposta de fora.
- Outros agentes além de Claude, opencode e Cursor CLI.
- Versão 1 do opencode (a integração cobre só a v2).
- Windows e macOS (o produto é Linux hoje).
- Mudar a política de permissão de qualquer agente (o Sentinel só repassa a resposta do usuário).
- Contas e nuvem.

## Riscos e questões em aberto

**Riscos.**

| Risco | Impacto | Mitigação |
| --- | --- | --- |
| API v2 do opencode é experimental e o stream de eventos é volátil | Pedidos perdidos, aprovação que não chega | Reconectar e conferir os pedidos pendentes de tempos em tempos; teste de contrato (NF-05) |
| Documentação do Cursor instável (nomes e superfícies mudando) | Integração quebra em silêncio | AGE-13 torna a quebra visível; exemplos reais por versão |
| Cursor importa hooks do Claude e o hook atual pode disparar dentro dele | Eventos duplicados ou ignorados | Teste da etapa 0 antes de projetar |
| Usuário acha que o Cursor está protegido pelo Sentinel | Falsa sensação de controle | Frase fixa `Só observação neste agente` e nenhum estado de permissão |
| Núcleo agnóstico toca muita coisa (protocolo, foco, estados, widget) | Regressão no Claude | Etapa 1 só entra com os testes atuais verdes e sem mudar o fluxo do Claude |
| Credenciais de agentes (chave de provedor, senha do servidor) lidas do disco | Vazamento em log | NF-01; revisão específica na spec |
| Escopo cresce antes da validação do widget terminar (24/12) | Distrai da validação real | Risco aceito pelo dono em 20/12: a implementação não espera mais a janela (AD-064) |
| Evento não reconhecido sem sessão identificável | Usuário não percebe que a integração quebrou | AGE-13: aviso por agente e linha no `sentinel status` |

**Decisões do dono (20/12).** As quatro perguntas do PRD foram respondidas conforme as propostas. Viram as AD-057 em `.specs/STATE.md`.

1. *Ordem.* O opencode vem antes do Cursor, porque entrega o caso completo (observar e aprovar).
2. *Cursor sem aprovar.* O Cursor é lançado só observando, mesmo com o Sentinel sem proteger as ações dele, com a frase `Só observação neste agente` sempre visível.
3. *`Esperando você` no Cursor.* O fim de turno do Cursor aparece sempre como `Terminou`. O Sentinel não infere `Esperando você` a partir do texto.
4. *Janela de início.* A resposta original era começar depois de 24/12, depois da janela de validação do widget. Mais tarde, no mesmo dia, o dono retirou a janela: a implementação pode começar a partir de 20/12 (AD-064).

## Roadmap

| Etapa | Entrega | Valor | Gate para a próxima |
| --- | --- | --- | --- |
| 0 | Spike (T1 da spec): payload do hook dentro do Cursor, autenticação do servidor do opencode e `comm` real dos processos | Decide o que é viável | Pode começar a partir de 20/12 (AD-064). Resultado escrito, terminado em `Decisão: seguir` ou `Decisão: voltar ao dono`; dono decide sobre aprovar pelo Cursor |
| 1 | Núcleo agnóstico: agente em cada sessão, eventos num formato só, rótulo no widget, `pode aprovar de fora` por agente | Claude igual ao de hoje, base pronta | Testes atuais verdes e uso diário do Claude sem diferença |
| 2 | opencode e opencode2: observar e aprovar | Caso completo com um segundo agente | Uma semana de uso do dono sem pedido perdido |
| 3 | Cursor CLI só observando | Painel único com o terceiro agente | Passeio manual sem botão que não funciona |
| Depois | Aprovar pelo Cursor e o editor do Cursor | Só se o teste da etapa 0 permitir | Decisão do dono |

## Ligações

- Discovery técnico do Tech Lead (20/12)
- `PRD Redesign do widget (v3).md`, `PRD Resumo da sessao limpo.md`, spec `abrir-origem` (AD-048)
