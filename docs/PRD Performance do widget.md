# PRD: Performance do widget

Nov 29, 2026 · PM (bot) · Prioridade: **P1 (investigação) / P2 (correção)**

## Visão geral

**Problema.** A própria spec do widget (`widget-flutuante`) definiu a meta "widget aberto ≤ 80 MB de RSS" como um dos objetivos mensuráveis do passo 3. A medição da fase 6, em `verification.md`, achou **158 MB** (161.704 KiB) com a janela mapeada e o daemon sem sessão ativa — quase o dobro da meta. O daemon continua dentro do seu próprio orçamento (7 MB, meta ≤ 30 MB).

**Por que isso é um PRD e não só um bug.** 158 MB ocioso, por si só, não trava a máquina do dono hoje. O motivo de tratar como prioridade é outro: é uma meta que o próprio projeto definiu e não bateu, e o valor é alto mesmo para o framework escolhido — GTK4 puro costuma ficar entre 30 e 60 MB ocioso, então 158 MB sugere algo específico (símbolos de debug não removidos, asset carregado à toa, ou possível crescimento com uso) e não "GTK é assim mesmo". Isso é mais barato de descobrir agora do que carregar como dívida desconhecida.

**Solução proposta.** Separar investigação de correção. Primeiro, um spike curto que isola a causa (é o framework? é o binário de release mal configurado? cresce com o tempo/sessões?). Depois, dependendo do achado, decidir se vale correção completa agora ou se fica registrado como débito técnico para quando o produto crescer (mais sessões, outros usuários, passo 4).

**Escopo deste documento.** Só o processo `sentinel-widget`. O daemon já está dentro da meta e não é escopo aqui.

## Objetivos e métricas

| Métrica | Meta | Como medir |
| --- | --- | --- |
| Causa raiz identificada (framework vs. bug específico) | Sim/não, com evidência | Spike desta PRD |
| RSS de um app GTK4+libadwaita mínimo ("hello world"), como baseline de comparação | Medido e registrado | `dev/cargo` + `ps`/`smem` |
| Símbolos de debug no binário de release | Confirmado removido ou não | `file`/`strip`/tamanho do binário |
| RSS do widget após 2h de uso real com 2-3 sessões indo e vindo | Medido e registrado (crescimento vs. estável) | Mesmo processo do `verification.md` da fase 6, repetido ao longo do tempo |
| Meta final (pode ser revisada após o spike) | A definir pelo dono com base na causa raiz | Esta PRD, seção de riscos |

## Usuário-alvo e cenários

O mesmo dono, hoje em uma máquina de desenvolvimento com RAM confortável. O cenário que justifica se importar com isso não é "a máquina trava" — é "o Sentinel se vende como leve e não está sendo leve", relevante se:

1. O widget fica a sessão de trabalho inteira aberto, todo dia, e o dono quer confiar que não cresce sem limite.
2. Em algum momento outra pessoa (passo 4/produto) rodar isso numa máquina mais modesta.
3. O dono quiser comparar com alternativas (um app de tray leve, uma extensão do GNOME Shell) e usar "consumo baixo" como parte do discurso do produto.

## Requisitos funcionais (spike de investigação)

| ID | Requisito | Prioridade |
| --- | --- | --- |
| PERF-01 | Medir o RSS de um binário GTK4 + libadwaita mínimo, compilado no mesmo `dev/cargo` (release), como baseline de comparação isolada do código do Sentinel | Alta |
| PERF-02 | Confirmar se o binário de release do `sentinel-widget` tem símbolos de debug/informação de depuração não removida, e medir o impacto de `strip`/`panic = "abort"`/LTO no RSS | Alta |
| PERF-03 | Medir o RSS do widget em três momentos de uma sessão de 1-2h de uso real (abertura, após 3 sessões passarem por todos os estados, ao final), para distinguir "baseline alto" de "cresce com o tempo" | Alta |
| PERF-04 | Registrar o resultado e a causa provável em `.specs/features/widget-flutuante/verification.md` (ou um novo documento), no mesmo formato da medição da fase 6 | Média |
| PERF-05 | Com base no achado, propor ao dono uma meta revisada (se a causa for inerente ao GTK4) ou um plano de correção (se for um bug específico) | Média |

## Requisitos não funcionais

| ID | Categoria | Requisito |
| --- | --- | --- |
| RNF-01 | Não regressão | O spike não altera comportamento do widget; é só instrumentação/medição |
| RNF-02 | Honestidade da medição | Toda medição usa o binário de release (`--release`), nunca debug, para não inflar nem subestimar o número real |
| RNF-03 | Registro | O resultado fica documentado mesmo que a conclusão seja "é o custo normal do GTK4, sem correção neste ciclo" |

## Arquitetura e contratos

Não há mudança de contrato nesta fase (é investigação). Se a correção avançar depois, o próprio design do widget já previu uma saída: extrair um crate `sentinel-core` menor, reduzindo o que o binário do widget precisa linkar — mas isso só deve ser decidido depois do spike confirmar que o problema está no binário e não é só o peso de carregar GTK4/libadwaita, caso em que extrair código próprio não ajudaria.

## Riscos, premissas e questões em aberto

| Risco | Impacto | Mitigação |
| --- | --- | --- |
| O spike confirma que 100-150 MB é o custo normal de GTK4+libadwaita, e não há o que cortar sem trocar de stack | Médio | Revisar a meta de 80 MB para um valor realista, documentado como decisão consciente, não como meta perdida |
| O RSS cresce ao longo de uma sessão longa (indício de vazamento) | Alto | Vira prioridade P0 independente deste PRD — reliability, não só "número bonito" |
| Trocar de stack de UI para resolver isso (ex.: algo mais leve que GTK4) | Alto, se considerado | Fora de escopo deste PRD; só entraria em discussão se o spike mostrar que GTK4/libadwaita é estruturalmente incompatível com a meta, e mesmo assim depende de decisão de produto, não só técnica |

**Premissa:** a meta de 80 MB foi definida na spec do widget sem uma medição prévia de baseline do framework — é plausível que precise de ajuste, não necessariamente de correção de código.

**Questão em aberto:** qual o novo número-alvo, se o spike confirmar que o baseline do GTK4/libadwaita já consome boa parte dos 158 MB — fica para o dono decidir após ver o resultado do spike.

## Roadmap

Fechamento de pendência do passo 3. O spike (PERF-01 a PERF-04) deve rodar antes de declarar as métricas de uso real de 2 semanas do widget como "validadas", para não confundir "número alto mas estável" com um problema que ainda vai aparecer. A correção de fundo (se houver) pode esperar o resultado e a leitura de prioridade do dono.
