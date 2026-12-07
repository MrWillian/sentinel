# Performance do widget (spike) Context

**Gathered:** 2026-12-05
**Spec:** `.specs/features/widget-performance/spec.md`
**Status:** Spec e tasks aprovadas pelo Tech Lead (delegado pelo dono)

## Feature Boundary

Spike de medição do RSS do `sentinel-widget` (PERF-01 a PERF-05): baseline do framework, binário de release, soak de 2 h, dois builds e dois ambientes, conclusão com proposta. A correção é outra spec.

## Implementation Decisions

O dono pediu para consultar o PM sobre o que o PRD não diz (2026-12-05). Respostas do PM:

- Builds: "Concordo: medir os dois (main fase 6, 158 MB, e a cabeça do redesenho, 174 MB)".
- Soak: "Concordo com o soak automático … Peça também uma checagem pontual curta (10-15 min) no desktop real do dono".
- Pasta: "Concordo: `.specs/features/widget-performance/`".
- Escopo: "esta spec cobre só o spike (PERF-01 a PERF-05)".
- Release: "strip e LTO … podem ficar aplicados no Cargo.toml dentro deste spike se reduzirem RSS. panic=abort … meça o efeito e proponha, mas não aplique agora".
- Meta provisória: "≤160 MB" para o merge da interface e "≤100 MB" no longo prazo (proposta; o merge da interface é decisão do dono).
- Máquina modesta: "VM/container mais modesto (2 vCPU / 4 GB)".

### Agent's Discretion

Container com Xvfb, ferramenta de medida, regra de 5% para "estável", desenho do binário mínimo: defaults `n` na spec.

## Deferred Ideas

- Extrair `sentinel-core` (P2).
- `panic = "abort"` depois de checar dependência de unwind.

## Tech Lead review (2026-12-05)

- Decisão 1: "aprovada com as mudanças abaixo" (decomposição smaps_rollup/smaps, renderer controlado com GSK_RENDERER=cairo, container = caminho sem GPU, mediana de 5 execuções, debuginfo não é causa a priori, pico/inclinação e MALLOC_ARENA_MAX=2 no soak).
- Decisão 2: "não adotar a meta provisória agora; decidir depois do spike".
- Tasks: "Tasks aprovadas com quatro ajustes." (builds em worktree no SHA congelado, soak sem depender da T8, Depends on corrigidos, aviso ao dono antes do soak).
