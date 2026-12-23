# Spike T12: o terminal exato com dois agentes no mesmo worktree

**Spec**: `.specs/features/abrir-origem/spec.md` (ABR-20)
**Base**: `main` em `d5d41fd`
**Resultado**: **funciona** - `orca terminal switch --terminal <handle>` mostrou a aba certa nos dois sentidos com duas abas vivas no mesmo worktree; o layout ativo do Orca acompanhou o `tabId` e o `leafId` de cada handle. Decisão no fim do arquivo.

## Como foi medido

- Orca 1.4.319 no desktop do dono (GNOME/Wayland), com o OK explícito do dono ("Pode rodar agora") repassado pelo coordenador em 22/12.
- Worktree `000a1e03-9e09-4296-9768-70d7f314d47d::/home/will-cavern/orca/workspaces/sentinel/cisco`, duas abas de terminal temporárias criadas com `orca terminal create --worktree path:...` (sem `--focus`), títulos `T12-A` e `T12-B`, cada uma rodando `printf 'T12 ABA A|B\n'; sleep 300`.
- `orca terminal list --include-visual-layouts --json` antes, depois de cada `orca terminal switch --terminal <handle> --json` e depois de fechar as abas.
- O worktree ativo do dono era `folder:08ebc328-eab4-47ad-b2a2-a893c7ebd661` (Tech Lead - Mobile) antes e foi devolvido a ele ao final.
- A captura de imagem da tela não está disponível pelo GNOME/Wayland nesta sessão (o portal não entrega screenshot sem diálogo); a observação da tela é o estado de foco devolvido pelo CLI (`navigated: true` e `tabId`) junto com o `activeTabId`/`activeLeafId` do layout visual do Orca, que é a fonte da janela. O conteúdo das abas apareceu no `preview` (`T12 ABA A` e `T12 ABA B`).

## 1. `terminal list` no worktree cisco antes do switch

`orca terminal list --worktree path:/home/will-cavern/orca/workspaces/sentinel/cisco --include-visual-layouts --json` devolveu duas abas no mesmo `worktreeId`, ambas `connected: true`, `writable: true`, `verdict: "live"`:

| Aba | `handle` | `tabId` | `leafId` | `paneKey` (`tabId:leafId`) | `preview` |
| --- | --- | --- | --- | --- | --- |
| T12-A | `term_9056f2a2-07d8-41b3-86cf-544d7cb598d2` | `b46e03e9-6215-44d5-b892-ed1ea9d0b5cc` | `c1f3bb7f-c469-46f7-984d-b777e202842c` | `b46e03e9-6215-44d5-b892-ed1ea9d0b5cc:c1f3bb7f-c469-46f7-984d-b777e202842c` | `T12 ABA A` |
| T12-B | `term_d6093ab3-ace9-4fb6-a90c-a5d917392f86` | `d1c3a306-06f6-4223-96c9-bcddda745eae` | `affa531f-b1ab-426d-84dc-52989637cf78` | `d1c3a306-06f6-4223-96c9-bcddda745eae:affa531f-b1ab-426d-84dc-52989637cf78` | `T12 ABA B` |

O layout inicial do worktree tinha `activeTabId` `b46e03e9-6215-44d5-b892-ed1ea9d0b5cc` (T12-A).

## 2. `terminal switch` para T12-B

Comando:

```sh
orca terminal switch --terminal term_d6093ab3-ace9-4fb6-a90c-a5d917392f86 --json
```

Resposta: `ok: true`, `focus.handle` `term_d6093ab3-ace9-4fb6-a90c-a5d917392f86`, `focus.tabId` `d1c3a306-06f6-4223-96c9-bcddda745eae`, `focus.worktreeId` `000a1e03-9e09-4296-9768-70d7f314d47d::/home/will-cavern/orca/workspaces/sentinel/cisco`, `navigated: true`.

Depois do switch, o worktree ativo passou a ser o `cisco` e o layout visual do Orca passou a ter `activeTabId` `d1c3a306-06f6-4223-96c9-bcddda745eae` (T12-B), com `activeLeafId` `affa531f-b1ab-426d-84dc-52989637cf78`. A tela mostrou a aba T12-B.

## 3. `terminal switch` para T12-A

Comando:

```sh
orca terminal switch --terminal term_9056f2a2-07d8-41b3-86cf-544d7cb598d2 --json
```

Resposta: `ok: true`, `focus.handle` `term_9056f2a2-07d8-41b3-86cf-544d7cb598d2`, `focus.tabId` `b46e03e9-6215-44d5-b892-ed1ea9d0b5cc`, `focus.worktreeId` `000a1e03-9e09-4296-9768-70d7f314d47d::/home/will-cavern/orca/workspaces/sentinel/cisco`, `navigated: true`.

O layout visual passou a ter `activeTabId` `b46e03e9-6215-44d5-b892-ed1ea9d0b5cc` (T12-A), com `activeLeafId` `c1f3bb7f-c469-46f7-984d-b777e202842c`. A tela mostrou a aba T12-A.

O `paneKey` (equivalente a `ORCA_PANE_KEY`, `tabId:leafId`) de cada aba bate com o `tabId`/`leafId` do terminal devolvido pelo `terminal list`, então o alvo gravado pelo hook aponta para a aba certa.

## 4. Limpeza e restauração da tela

- As duas abas temporárias foram fechadas com `orca terminal close --terminal <handle> --tab --json`; `orca terminal list` voltou às 8 abas anteriores e não sobrou nenhuma aba `T12-*`.
- Após fechar as duas abas, o worktree ativo continuou no `cisco`. Com a autorização do coordenador, criei uma aba temporária `T12-restore` no worktree `folder:08ebc328-eab4-47ad-b2a2-a893c7ebd661` (Tech Lead - Mobile), rodei `orca terminal switch --terminal term_9df9ccc1-08c3-45f9-a472-60d30b38f5c6 --json` (`ok: true`, `navigated: true`, `activeTabId` `b279436d-de0a-4f4a-b691-4645a9f14de3`) e a fechei com `--tab`.
- Estado final conferido: worktree ativo de volta em `folder:08ebc328-eab4-47ad-b2a2-a893c7ebd661`, `orca terminal list` com 8 abas e os mesmos `visualLayouts` de antes do teste.

## Decisão

**Funciona.** `orca terminal switch --terminal <handle>` mostra a aba do terminal daquela sessão no worktree certo, com duas abas vivas no mesmo worktree. A T13 entra e ABR-20 a ABR-22 permanecem. O painel exato dentro de um split continua fora de escopo (o teste foi com abas inteiras, que é o que o `ORCA_PANE_KEY` identifica no `terminal list`).
