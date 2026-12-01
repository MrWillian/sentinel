# Endurecimento do widget Context

**Gathered:** 2026-11-29
**Spec:** `.specs/features/endurecimento-widget/spec.md`
**Status:** Spec, design e tasks aprovados

---

## Feature Boundary

Corrigir os achados da auditoria do widget (AUD-01, AUD-03, AUD-08, WID-39) e provar com teste as garantias confirmadas (AUD-02, 04, 05, 06, 07, 09). Só o widget, as rotas que ele usa e o daemon onde ele depende.

---

## Implementation Decisions

### AUD-01 — dono da porta

- Dono: "Checar dono em todo POST (Recommended)" (AD-013).

### AUD-08 — UI travada

- Dono: "Ack de exibição (Recommended)" (AD-014).

### AUD-03 — texto da sessão

- Dono: "Escapar o nome no daemon (Recommended)" e, para o trecho, "Incluir nesta spec, escapado (Recommended)" (AD-015).

### AUD-06 — widget.json

- Dono: "Não é risco, só AD (Recommended)" (AD-016).

### AUD-02, 04, 05, 07

- Dono: "AD + teste adversarial (Recommended)" (AD-017).

### Escopo

- Dono: "Não; testes direcionados bastam (Recommended)" e "Não, checklist basta (Recommended)" (AD-018).

### Agent's Discretion

Nenhuma; defaults técnicos na tabela de Assumptions da spec com `n`.

### Declined / Undiscussed Gray Areas → Assumptions

Nenhuma.

---

## Specific References

- `docs/PRD Auditoria de seguranca do widget.md`, cenários 1 a 6.
- Notas da auditoria no item do Dev III (2026-11-29).

---

## Deferred Ideas

- Fuzz do parser SSE e da rota de decisão.
- Modo completo da skill `security-audit`.
- Limite de clientes no stream.
