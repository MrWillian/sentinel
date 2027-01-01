# STATE

## Decisions

Uma decisão por arquivo, em `decisions/AD-NNN.md`, com o título `### AD-NNN` e os campos Decision, Reason, Trade-off, Scope, Date e Status. Uma decisão nova ganha o arquivo e uma linha no fim deste índice; uma mudança de status vai para os dois. O `validate_spec.py` da skill tlc-spec-driven lê o número e o status na linha do índice.

- [AD-001](decisions/AD-001.md) · Hook PermissionRequest no fluxo de permissão · active
- [AD-002](decisions/AD-002.md) · MVP sem janela própria · partially superseded by AD-011
- [AD-003](decisions/AD-003.md) · Abrir sessão em melhor esforço · partially superseded by AD-028
- [AD-004](decisions/AD-004.md) · Um binário Rust com subcomandos · partially superseded by AD-011
- [AD-005](decisions/AD-005.md) · Build e testes em container Docker · active
- [AD-006](decisions/AD-006.md) · Escapes e corte no texto da notificação · active
- [AD-007](decisions/AD-007.md) · Sempre permitir grava só a regra mostrada · active
- [AD-008](decisions/AD-008.md) · Conferência do dono da porta antes do token · active
- [AD-009](decisions/AD-009.md) · Novo conteúdo de Edit e Write na notificação · active
- [AD-010](decisions/AD-010.md) · Pedido fora do sandbox · active
- [AD-011](decisions/AD-011.md) · Widget em GTK4 e libadwaita · active
- [AD-012](decisions/AD-012.md) · XWayland e janela sempre no topo · active
- [AD-013](decisions/AD-013.md) · Dono da porta conferido em toda chamada do widget · active
- [AD-014](decisions/AD-014.md) · Confirmação de exibição do pedido · active
- [AD-015](decisions/AD-015.md) · Escapes no nome e no trecho da sessão · active (ver AD-047)
- [AD-016](decisions/AD-016.md) · Formato do widget.json · active
- [AD-017](decisions/AD-017.md) · Cobertura dos itens AUD-02, 04, 05 e 07 · active
- [AD-018](decisions/AD-018.md) · Escopo da revisão do widget · active
- [AD-019](decisions/AD-019.md) · Rótulos curtos dos botões · active
- [AD-020](decisions/AD-020.md) · Corpo completo no cartão do pedido · active
- [AD-021](decisions/AD-021.md) · Alfinete do cabeçalho · active
- [AD-022](decisions/AD-022.md) · Ponto de conexão no cabeçalho · active
- [AD-023](decisions/AD-023.md) · Contagens da pílula · superseded by AD-036
- [AD-024](decisions/AD-024.md) · Largura da janela expandida · superseded by AD-042
- [AD-025](decisions/AD-025.md) · Modo de captura do widget · active
- [AD-026](decisions/AD-026.md) · Ícone do widget · superseded by AD-066
- [AD-027](decisions/AD-027.md) · Regra única do Sempre permitir · active
- [AD-028](decisions/AD-028.md) · Ordem de tentativas do Abrir · active (ver AD-048)
- [AD-029](decisions/AD-029.md) · Alfinete trava a posição · active
- [AD-030](decisions/AD-030.md) · Botão de fechar o widget · active
- [AD-031](decisions/AD-031.md) · Widget em instância única · active
- [AD-032](decisions/AD-032.md) · Meta de memória do widget leve · active
- [AD-033](decisions/AD-033.md) · Repositório público e licença Apache-2.0 · active
- [AD-034](decisions/AD-034.md) · Binário estático e widget dinâmico · active
- [AD-035](decisions/AD-035.md) · Arquivos e publicação da release · active
- [AD-036](decisions/AD-036.md) · Texto e corte da pílula recolhida · active (ver AD-051)
- [AD-037](decisions/AD-037.md) · Uma conexão X11 no widget · active
- [AD-038](decisions/AD-038.md) · Chave widget_renderer · active
- [AD-039](decisions/AD-039.md) · Meta de memória mantida após o soak · active
- [AD-040](decisions/AD-040.md) · Botões do cartão e tema do sistema · active (ver AD-049, AD-050)
- [AD-041](decisions/AD-041.md) · Final da saída no cartão · active (ver AD-050)
- [AD-042](decisions/AD-042.md) · Janela redimensionável e tamanho salvo · active
- [AD-043](decisions/AD-043.md) · Expiração de Terminou no widget · active
- [AD-044](decisions/AD-044.md) · Meta de memória no tamanho inicial · active
- [AD-045](decisions/AD-045.md) · Duas linhas para o trecho da saída · active (ver AD-050)
- [AD-046](decisions/AD-046.md) · Versionamento antes da 1.0 · active
- [AD-047](decisions/AD-047.md) · Espaços no resumo da sessão · active
- [AD-048](decisions/AD-048.md) · Origem da sessão · active (ver AD-067)
- [AD-049](decisions/AD-049.md) · Paleta própria do widget · partially superseded by AD-066
- [AD-050](decisions/AD-050.md) · Cartão de Terminou em uma linha · active
- [AD-051](decisions/AD-051.md) · Pílula sem as sessões terminadas · active
- [AD-052](decisions/AD-052.md) · Contadores no topo da janela · active
- [AD-053](decisions/AD-053.md) · Pulso no pedido de permissão · active
- [AD-054](decisions/AD-054.md) · Dicas de tecla nos botões · active
- [AD-055](decisions/AD-055.md) · Cores aprovadas no spike T1 · active
- [AD-056](decisions/AD-056.md) · Comando sentinel update · active
- [AD-057](decisions/AD-057.md) · Ordem de entrega de outros agentes · partially superseded by AD-064; o resto active
- [AD-058](decisions/AD-058.md) · Núcleo agnóstico de agentes · active
- [AD-059](decisions/AD-059.md) · Integração de agentes no install · active
- [AD-060](decisions/AD-060.md) · Plugin do opencode v2 · active
- [AD-061](decisions/AD-061.md) · Cursor CLI só em observação · active
- [AD-062](decisions/AD-062.md) · Testes de contrato por agente · active
- [AD-063](decisions/AD-063.md) · Agentes no update e na opção --agent · active
- [AD-064](decisions/AD-064.md) · Início da implementação multiagente · active
- [AD-065](decisions/AD-065.md) · Resultado do spike T1 multiagente · active
- [AD-066](decisions/AD-066.md) · Ícone Central · active
- [AD-067](decisions/AD-067.md) · Ordem da feature abrir-origem · active
- [AD-068](decisions/AD-068.md) · Símbolo do agente no cartão · active
- [AD-069](decisions/AD-069.md) · Página pública em Astro · active
- [AD-070](decisions/AD-070.md) · Escolha da janela no foco X11 · active
- [AD-071](decisions/AD-071.md) · Grok Build como agente de observação · active
- [AD-072](decisions/AD-072.md) · Comando longo no widget e na notificação · active
- [AD-073](decisions/AD-073.md) · Espera nos botões de aprovação · active
- [AD-074](decisions/AD-074.md) · Evento StopFailure no Claude · active

## Handoff

- **Feature**: widget-ajustes (`.specs/features/widget-ajustes/`)
- **Phase / Task**: Fase 4, T11 a seguir (T9 e T10 prontas)
- **Completed**: T1–T4 e T5–T7 na `main` (#48 em `c4c7010`, #49 em `74a6179`); correção do laço de expiração `0e7d71b`; helper de testes de GTK `52620b5`; comentário do rearme `dbe9466`; T9 `74df6f9` e T10 `6cfd767` no ramo `fase4-resize`
- **In-progress** (file:line): none
- **Next step**: T11 em `widget/src/ui.rs`: o `paint` deixa de impor 340x620 a cada redesenho e abre/expande no tamanho salvo e limitado
- **Blockers**: none. T8 aprovada pelo dono em 2026-12-13; fase 4 liberada
- **Uncommitted files**: none
- **Branch**: fase4-resize (empurrado; PR a abrir quando o dono pedir ou ao fim da fase)

