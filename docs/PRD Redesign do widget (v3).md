# PRD: Redesign do widget (v3)

Dez 17, 2026 · PM (bot) · Aprovado pelo dono em 17/12 (repassado pelo PD - Sentinel) · Implementação não solicitada

Mockup aprovado: [assets/redesign-widget-v3.html](assets/redesign-widget-v3.html)

## Visão geral

**Problema.** O widget é funcional, mas não tem identidade própria e não destaca o bastante o pedido de permissão.

**Solução.** Identidade visual derivada do ícone, contadores no topo, pedido de permissão em destaque, `Terminou` compacto e pílula com o ícone.

Este PRD vale sobre os anteriores onde houver conflito:

| Regra anterior | Passa a ser |
| --- | --- |
| UI-05 (`PRD Interface do widget`): só cores nomeadas do tema | Paleta própria, em claro e escuro, seguindo o tema do sistema (V3-01) |
| AJU-01 (`PRD Ajustes de uso do widget`): `Abrir` em linha própria | Em `Terminou`, `Abrir` e `×` na linha do nome (V3-02). `Esperando você` não muda |
| AD-036: a pílula conta `N terminou` | A pílula não conta as terminadas (V3-05) |
| AJU-02 e AD-045: saída sempre em 2 linhas | `Terminou` não mostra a saída (V3-02). Nos demais cartões onde valia, continua |

## Objetivos e métricas

| Objetivo | Meta | Como medir |
| --- | --- | --- |
| Pedido pendente é percebido | Sem piora no tempo mediano de decisão (≤ 8 s) | `events.jsonl` |
| Visual aprovado em uso | Dono sem reserva após 1 semana | Relato do dono |
| Sem custo de memória relevante | Anonymous ≤ 25 MB e RSS ≤ 80 MB (AD-032) | `dev/perf/measure.sh` |

## Usuário-alvo e cenários

Quem acompanha várias sessões de agente com o widget ao lado. Cenários: notar um pedido pendente de canto de olho; ver quantas sessões pedem ação, rodam ou estão prontas; limpar as terminadas sem rolar a lista.

## Requisitos funcionais

| ID | Requisito | Prioridade |
| --- | --- | --- |
| V3-01 | Identidade própria baseada no ícone: violeta escuro, ciano e âmbar, em tema claro e escuro, seguindo o sistema. O ícone não muda (AD-026) | Alta |
| V3-02 | Sessão em `Terminou` ocupa uma linha: estado, nome, `Abrir` e `×`. Sem trecho de saída | Alta |
| V3-03 | Topo com três contadores: o âmbar, que soma as sessões em `Pede permissão` e em `Esperando você`; rodando; e prontas (sessões em `Terminou`) | Alta |
| V3-04 | Pedido de permissão com cabeçalho âmbar (rótulo e tempo) e brilho. Pulsa 3 vezes ao chegar e depois fica parado | Alta |
| V3-05 | A pílula mostra o ícone e fica âmbar quando há pedido pendente; sem pendência, fica neutra. Não mostra a contagem de terminadas; as demais partes seguem a AD-036 | Alta |

Cores do mockup (referência): fundo escuro `#1b1035` → `#241653` → `#2e0f3f`; fundo claro `#f6f4ff` → `#ebe7ff`; âmbar `#ffb648`; ciano `#5ad1ff` (escuro) e `#0b6690` (claro); verde-água `#2fd7c4` (escuro) e `#0c6f63` (claro).

**Sem mudança:** os botões `Aprovar`, `Negar` e `Sempre` e seus atalhos; o corpo do pedido sempre inteiro (AD-020); a expiração de `Terminou` em 2 minutos (AD-043); redimensionar e o alfinete (AD-042); os estados `Esperando você`, lista vazia, `Daemon parado` e `Já resolvido`, que o mockup não mostra.

## Requisitos não funcionais

| ID | Categoria | Requisito |
| --- | --- | --- |
| V3-NF-01 | Desempenho | Medir brilho, gradientes e pulso no renderizador leve (Cairo) **antes** de implementar o restante. Se estourar AD-032, voltar ao dono com as opções |
| V3-NF-02 | Acessibilidade | Contraste WCAG AA nos dois temas, conferido antes de implementar |
| V3-NF-03 | Movimento | Nenhuma animação contínua; com animações desligadas no sistema, o pedido aparece sem pulso |

## Riscos e questões em aberto

- **Rótulo do contador âmbar:** o mockup diz "pede permissão", mas ele agora soma também quem espera você. Proposta: "precisam de você".
- **Pílula só com terminadas:** sem a contagem, não sobra texto. Proposta: mostrar apenas o ícone.
- **Nome:** o contador diz "prontas" e o grupo diz "Terminou".
- **Memória:** brilho e gradientes podem não caber na meta (V3-NF-01).
- **Achado à parte (fora deste PRD):** o PD relata que o widget mostra `NO_REPLY` e `\n\n` crus como resumo de sessão. Não verificado por mim; o dono pediu uma investigação em 17/12.

## Roadmap

1. Spike de memória e contraste (V3-NF-01 e V3-NF-02).
2. Identidade e pedido de permissão (V3-01, V3-04).
3. `Terminou` compacto, contadores e pílula (V3-02, V3-03, V3-05).

A ordem em relação à validação de uso em andamento e ao passo 4 é decisão do dono.
