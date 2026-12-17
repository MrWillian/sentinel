# PRD: Ajustes de uso do widget

Dez 13, 2026 · PM (bot) · Aprovado pelo dono em 13/dez

## Visão geral

Três ajustes que o dono levantou usando o widget no dia a dia, durante a janela de validação real. Nenhum muda o fluxo de aprovação.

## Objetivos e métricas

- Ler a saída da sessão no cartão sem abrir o terminal. Hoje cabem cerca de três palavras.
- Manter a lista só com o que ainda interessa.
- Deixar o usuário escolher o tamanho da janela.

## Usuário-alvo e cenários

Dev com várias sessões do Claude Code, olhando o widget enquanto faz outra coisa (vídeo, documento). Precisa saber o que terminou e o que a sessão respondeu, de relance.

## Requisitos funcionais

| ID | Requisito | Prioridade |
|----|-----------|------------|
| AJU-01 | No cartão de sessão, `Abrir` vai para uma linha abaixo do texto; o `×`, onde já existe (`Terminou`), fica no canto superior, ao lado do nome. `Esperando você` continua sem `×`. | P1 |
| AJU-02 | O final da resposta da sessão usa a largura toda do cartão, em até 2 linhas, com `…` no começo. O cartão reserva sempre as 2 linhas, mesmo quando o texto cabe em uma (AD-045). | P1 |
| AJU-03 | Uma sessão em `Terminou` sai da lista após 2 minutos, e a pílula deixa de contá-la. | P2 |
| AJU-04 | Os 2 minutos só contam com o widget expandido. Recolhido na pílula, a sessão continua na contagem. | P2 |
| AJU-05 | Só `Terminou` expira assim. `Esperando você`, `Pede permissão` e `Rodando` não mudam. | P2 |
| AJU-06 | Com o Pin desligado, o usuário redimensiona a janela livremente; com o Pin ligado, tamanho e posição ficam travados. | P2 |
| AJU-07 | O tamanho escolhido fica salvo e volta ao reabrir. | P2 |

Os botões de `Pede permissão` já ficam embaixo e não mudam.

## Requisitos não funcionais

| ID | Requisito | Prioridade |
|----|-----------|------------|
| AJU-NF-01 | As regras de exibição e limpeza da saída (escapes, cortes) continuam as mesmas. | P0 |
| AJU-NF-02 | O consumo de memória do modo leve não regride. | P1 |
| AJU-NF-03 | Tamanho mínimo da janela: 340 × 360 px. No mínimo, os botões de decisão ficam sem corte horizontal, alcançáveis por rolagem. | P1 |

## Riscos e questões em aberto

- **Teste técnico de redimensionamento: feito em 13/dez (resolvido).** O dono redimensionou a janela sem bordas arrastando o mouse, e AJU-06 e AJU-07 seguem como previsto (AD-042).
- **AJU-06 e a largura fixa (resolvido):** pela AD-042, 340 px de largura passa a ser o tamanho inicial e o mínimo, e a janela é redimensionável com o Pin desligado.
- **Cartões mais altos:** cabem menos sessões na tela. AJU-03 compensa em parte.
- **Decidido no design:** a expiração de `Terminou` é só do widget; daemon, `sentinel status` e notificação não mudam. Ao reabrir o widget, a sessão pode voltar por mais 2 minutos (nada gravado em disco).
- **Memória (resolvido):** a meta (25 MB própria, 80 MB residente) vale no tamanho inicial (AD-044). No teste técnico, o protótipo maximizado em modo leve ficou dentro dela (12,1 MB própria, 51,3 MB residente).
- **Janela de validação:** os ajustes não mudam as métricas de decisão (`events.jsonl`).

## Roadmap

1. AJU-01 e AJU-02 (botões embaixo).
2. AJU-03 a AJU-05 (sessões terminadas).
3. Teste técnico e depois AJU-06 e AJU-07 (redimensionar).
