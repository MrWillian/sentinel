# PRD: Interface do widget

Nov 29, 2026 · PM (bot) · Prioridade: **P1**

## Visão geral

**Problema.** O widget funciona (fases 1–6 entregues: lista de sessões, decisão de pedidos, pílula recolhida, atalhos de teclado, sempre no topo), mas visualmente é um retângulo escuro genérico — texto, botões e pílulas de estado sem hierarquia, sem ícones, sem a linguagem visual do GNOME (libadwaita). O dono descreveu como "feio" ao ponto de considerar relevante priorizar antes de seguir. Isso importa porque a regra do roadmap do projeto é "cada passo só começa depois que o anterior foi usado no dia a dia e provou valor" — e um widget que incomoda visualmente é um widget que o dono tende a minimizar, ignorar ou fechar, o que invalida justamente a métrica de uso real de 2 semanas que a spec do widget definiu (`≥ 85%` resolvido por widget/notificação).

**Solução proposta.** Um redesenho visual do widget usando corretamente o que o stack já escolhido (GTK4 + libadwaita, decisão D-2 da spec `widget-flutuante`) oferece: classes de estilo do Adwaita, hierarquia tipográfica, ícone e cor por estado, espaçamento consistente, e tema claro/escuro seguindo o sistema. Sem mudar nenhum comportamento ou contrato já definido (WID-01 a WID-46): isto é um PRD de casca visual, não de funcionalidade nova.

**Escopo deste documento.** Aparência e microinterações do `sentinel-widget` (janela expandida e pílula recolhida). Não inclui novas funcionalidades, não inclui Cursor/Orca/outras ferramentas (passo 4), não inclui responder ao agente (passo 5).

## Objetivos e métricas

Como hoje o único usuário é o próprio dono, a métrica de sucesso é de percepção e de uso sustentado, não um painel de analytics.

| Métrica | Meta | Como medir |
| --- | --- | --- |
| Widget mantido visível/aberto nas sessões de trabalho diárias | Aumento percebido vs. hoje | Relato direto do dono após 1 semana de uso do novo visual |
| Pedidos decididos via widget (não notificação) | Mantém ou melhora o `≥ 85%` já definido na spec do widget | `events.jsonl`, campo `source` |
| Regressão de latência ou RAM causada só pela troca visual | 0 | Medição antes/depois, mesmo método do `verification.md` da fase 6 |
| Satisfação subjetiva do dono com a aparência | Positiva, sem reserva tipo "ainda está feio" | Pergunta direta ao fim do ciclo |

## Usuário-alvo e cenários

Mesmo usuário do widget: o dono, com 1 a 4 sessões do Claude Code simultâneas, olhando o widget de canto de olho enquanto está em outra janela (vídeo, e-mail, documento).

**Cenários:**

1. **Varredura rápida.** Várias sessões na lista; o dono precisa identificar em menos de 1 segundo qual pede permissão, sem ler o texto todo — hoje depende de ler o rótulo; a proposta é cor + ícone por estado, reconhecíveis por forma antes mesmo da leitura.
2. **Pílula recolhida.** O widget está recolhido mostrando "N pendentes · M rodando" — hoje é texto plano; precisa comunicar urgência (pedido pendente) de forma visível mesmo com o olho periférico.
3. **Tema do sistema.** O dono alterna GNOME claro/escuro ao longo do dia; o widget deve acompanhar sem ficar com contraste ruim em nenhum dos dois.
4. **Estado vazio.** Nenhuma sessão ativa — hoje provavelmente uma janela em branco; precisa de um estado vazio que não pareça quebrado.

## Requisitos funcionais

| ID | Requisito | Prioridade |
| --- | --- | --- |
| UI-01 | Cada estado de sessão (Pede permissão, Esperando você, Rodando, Terminou) tem uma cor e um ícone distintos, usando as cores semânticas padrão do Adwaita (destrutiva/aviso/sucesso/neutra), consistentes com o resto do GNOME | Alta |
| UI-02 | A lista de sessões usa hierarquia tipográfica clara: nome do projeto em destaque, estado e tempo no estado em texto secundário, seguindo a escala de tipografia do libadwaita | Alta |
| UI-03 | Os botões de ação (Aprovar, Negar, Sempre permitir, Abrir sessão, Dispensar) usam as classes de estilo padrão do Adwaita (`suggested-action`, `destructive-action`) em vez de botões genéricos, para reforçar visualmente qual ação é a esperada | Alta |
| UI-04 | A pílula recolhida mostra uma indicação visual de urgência (cor/ícone) quando há pelo menos um pedido pendente, diferente de quando só há sessões rodando ou terminadas | Alta |
| UI-05 | O widget segue o tema claro/escuro do sistema via `Adw.StyleManager`, sem cores fixas que quebrem contraste em um dos dois temas | Alta |
| UI-06 | Espaçamento interno e entre itens da lista segue uma escala consistente (múltiplos de um valor base), substituindo os espaçamentos ad-hoc atuais | Média |
| UI-07 | Existe um estado vazio ("Nenhuma sessão ativa") quando a lista está vazia, em vez de uma janela em branco | Média |
| UI-08 | O conteúdo do pedido (comando, trecho de Edit/Write) mantém fonte monoespaçada e as regras de corte/escape já existentes (AD-006, AD-009), só com tratamento visual (fundo, padding) mais legível | Média |
| UI-09 | Hover e clique nos botões dão retorno visual imediato (estado pressed/hover do próprio Adwaita), sem adicionar lógica nova | Baixa |

## Requisitos não funcionais

| ID | Categoria | Requisito |
| --- | --- | --- |
| RNF-01 | Compatibilidade | Nenhuma mudança visual altera o comportamento coberto por WID-01 a WID-46; testes existentes do widget continuam passando sem alteração |
| RNF-02 | Desempenho | A troca visual não adiciona RSS nem CPU perceptíveis acima do já medido na fase 6 (ver PRD de performance) — sem animações contínuas que mantenham a CPU acordada em repouso |
| RNF-03 | Acessibilidade | Contraste de texto sobre fundo atende pelo menos WCAG AA nos dois temas (claro/escuro) |
| RNF-04 | Dependências | Usa só o que `gtk4-rs`/libadwaita já oferece; nenhuma biblioteca de UI nova |

## Riscos, premissas e questões em aberto

| Risco | Impacto | Mitigação |
| --- | --- | --- |
| CSS do GTK4 é limitado comparado a web; algumas ideias de polish podem não ser viáveis como imaginadas | Médio | Validar cedo com um prototype pequeno antes de aplicar em todo o widget |
| Redesenho introduz bugs visuais em telas de alta densidade (HiDPI) ou tamanhos de fonte customizados do sistema | Baixo | Testar no próprio desktop do dono, que já é o ambiente de validação real |
| "Feio" é uma percepção subjetiva de uma pessoa só; sem critério objetivo, o ciclo pode nunca "terminar" | Médio | Fechar com uma aprovação explícita do dono ao fim do ciclo, como critério de pronto, em vez de buscar perfeição |

**Premissa:** o stack visual continua GTK4 + libadwaita (D-2 da spec `widget-flutuante`); este PRD não reabre essa decisão.

**Questão em aberto:** se vale a pena, neste mesmo ciclo, revisar o ícone do autostart/tray (se existir) para manter consistência visual, ou se isso fica fora de escopo.

## Roadmap

Fechamento de pendência do passo 3 (widget). Não depende de nem bloqueia a auditoria de segurança ou a investigação de performance — pode rodar em paralelo a elas, já que não mexe em contrato de API nem em dados sensíveis.
