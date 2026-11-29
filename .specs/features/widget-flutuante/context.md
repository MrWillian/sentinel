# Widget flutuante Context

**Gathered:** 2026-11-28
**Spec:** `.specs/features/widget-flutuante/spec.md`
**Status:** Spec, design e tasks aprovados

---

## Feature Boundary

Janela GTK4 sempre visível (`sentinel-widget`) que lista as sessões do Claude Code e os pedidos pendentes e decide pedidos pelo mesmo `State::resolve` da notificação, mais as mudanças no daemon que ela exige (`/v1/sessions` ampliado, `/v1/stream`, `/v1/requests/{id}/decision`, hook `UserPromptSubmit`, notificações só sem widget).

---

## Implementation Decisions

### Widget e notificações (D-1)

- Dono: "Notif. só sem widget (Recommended)". Com um widget no stream, pedidos novos não viram notificação; quando o último cai, as pendentes viram notificação.

### Stack e código (D-2, D-3)

- Dono: "GTK4, binário separado (Recommended)". `gtk4-rs` + libadwaita; workspace Cargo com `sentinel` e `sentinel-widget`. Muda AD-004 (um crate) e o "widget Tauri" de AD-002 — viram AD-011.

### Regras de exibição

- Dono: "Mesmas regras (Recommended)". O widget usa `render.rs`: escapes, corte 120 + … + 79, `Novo conteúdo:` de Edit/Write, `⚠ fora do sandbox` sem "Sempre permitir".

### Pré-requisitos

- Dono: "Tarefas iniciais da spec (Recommended)". Spike T2 e walk C64 do MVP e spike D-4 são as primeiras tarefas.

### Estado "Rodando" (D-5)

- Dono: "+ UserPromptSubmit (Recommended)".

### Atualização e teclado (D-6, D-7)

- Dono: "SSE + teclas só focado (Recommended)".

### Início (D-8)

- Dono: "Autostart pelo install (Recommended)".

### Escopo da v1 (RW-11, RW-14)

- Dono: "Dispensar fecha notif.; sem contador (Recommended)".

### Agent's Discretion

Nenhuma área delegada; os defaults técnicos estão na tabela de Assumptions da spec com `n`.

### Declined / Undiscussed Gray Areas → Assumptions

- Sempre no topo no Wayland (D-4): decidido pelo spike, não agora.

---

## Specific References

- PRD `PRD Sentinel Widget flutuante (passo 3).md`, exemplo JSON do evento `request`.
- O mockup anterior citado no PRD não veio com o pedido.

---

## Deferred Ideas

- `PostToolUse` para a última ferramenta da sessão (D-5 c).
- Extensão do GNOME Shell para sempre no topo e foco de janela.
- Contador regressivo (RW-11).
