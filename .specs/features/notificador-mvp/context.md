# Notificador MVP Context

**Gathered:** 2026-11-16
**Spec:** `.specs/features/notificador-mvp/spec.md`
**Status:** Spec aprovada; em Design

---

## Feature Boundary

Passos 1 e 2 do roadmap do PRD: daemon local + hooks do Claude Code (`PermissionRequest`, `Notification`, `Stop`) + notificação nativa freedesktop com ações, e os comandos `install`, `uninstall`, `status`. Sem janela própria.

---

## Implementation Decisions

### Escopo do "desktop app"

- MVP do PRD como escrito; o widget Tauri fica para o passo 3. Usuário: "PRD MVP as written (Recommended)". → AD-002

### Hook de permissão

- `PermissionRequest` em vez de `PreToolUse`; "Sempre permitir" devolve a sugestão do próprio Claude Code com destino `userSettings`. Usuário: "PermissionRequest (Recommended)". → AD-001

### Navegação (RF-17 / RF-18)

- `status` completo; "Abrir sessão" best-effort: foca a janela no X11, senão entrega o diretório da sessão. Usuário: "Best-effort RF-17 + RF-18 (Recommended)". → AD-003

### Idioma

- Spec, tasks e textos da notificação em português (botões: Aprovar, Negar, Sempre permitir, Abrir sessão, Dispensar). Usuário: "Portuguese (Recommended)".

### Agent's Discretion

Nenhuma área delegada.

### Declined / Undiscussed Gray Areas → Assumptions

Defaults técnicos de baixo risco estão na tabela de Assumptions da spec, marcados `n` para o usuário corrigir.

---

## Specific References

- PRD `docs/PRD Notificador de agentes (MVP).pdf` — contratos dos endpoints e formato das respostas (`allow`, `deny` + motivo, `null`).

---

## Deferred Ideas

- Widget flutuante (Tauri) — passo 3.
- Adaptadores para Cursor, Codex CLI, Gemini CLI, Orca — passo 4.
- Responder ao agente pela notificação/widget — passo 5.

---

## Design Decisions (2026-11-17)

### Arquitetura do daemon

- Async com tokio + axum + zbus; hook síncrono com ureq. Usuário: "Async: tokio+axum+zbus (Recommended)".

### Tipos de `Notification` que notificam

- `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog`, `agent_needs_input`; uma notificação de status por sessão, substituída pelo evento seguinte. Usuário: "Replace per session (Recommended)".
