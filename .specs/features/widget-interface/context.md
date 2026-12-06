# Interface do widget Context

**Gathered:** 2026-12-02
**Spec:** `.specs/features/widget-interface/spec.md`
**Status:** Spec, design e tasks aprovados

## Feature Boundary

Redesenho visual da janela e da pílula do `sentinel-widget` conforme o mockup (três capturas binding) e o ícone do dono, sem mudar a API do daemon. Únicos comportamentos novos: alfinete (sempre no topo) e ponto de conexão.

## Implementation Decisions

- Rótulos: "Mockup + tooltip completo (Recommended)"; `×` só em Terminou: "Como o mockup (Recommended)" (AD-019).
- Pedido: "Bloco mono com o corpo inteiro (Recommended)" (AD-020).
- Alfinete: "Liga/desliga sempre no topo (Recommended)" (AD-021).
- Ponto azul: "Conexão com o daemon (Recommended)" (AD-022).
- Pílula: "Regra do mockup (Recommended)" (AD-023).
- Largura: "340 px como o mockup (Recommended)" (AD-024).
- Capturas: "Modo de captura no widget (Recommended)" (AD-025).
- Ícone: "Incluir ícone do app"; desenho enviado pelo dono em `docs/assets/` (AD-026).

### Agent's Discretion

Ícones de estado, classes de cor, escala de 4 px, rótulo do recolher: defaults `n` na spec.

## Specific References

- `docs/Sentinel Widget — Redesenho-png/` (copiadas em `captures/`).
- `docs/assets/icone-sentinel.svg`, `docs/assets/icone-sentinel-128.png`.

## Deferred Ideas

- Ícone de bandeja.
- Spinner animado em Rodando.
