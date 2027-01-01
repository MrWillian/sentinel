# Arquitetura do Sentinel

Diagramas gerados a partir do código da `main` no commit `4fdd49c137117e6ed2a54a2cd7b8e613de63bac1`. O código é a referência: se ele mudou depois desse commit, o diagrama pode estar desatualizado.

Cada diagrama tem uma versão interativa em HTML (abra o arquivo no navegador, a partir de um clone; o GitHub mostra só o código-fonte) e as imagens abaixo. No HTML, comece por [visao-geral.html](visao-geral.html): os nós levam aos demais e cada página volta a ela. As notas em cartões aparecem só no HTML.

| Diagrama | Pergunta |
| --- | --- |
| [Visão geral](visao-geral.html) | Quais são as peças do Sentinel, quem fala com quem e onde ficam as fronteiras de confiança? |
| [Pedido de permissão](permissao.html) | O que acontece entre o agente pedir permissão e receber a decisão, inclusive sem resposta ou com o daemon fora do ar? |
| [Estados de uma sessão](estados-sessao.html) | Por quais estados uma sessão passa e o que causa cada mudança? |
| ["Abrir"](abrir.html) | Ao clicar em "Abrir", como o Sentinel escolhe entre o Orca, um terminal existente no X11 e um novo terminal? |
| [Instalação e integração com os agentes](instalacao.html) | Como o Sentinel chega à máquina e o que ele muda em cada agente? |
| [Update e rollback](update.html) | O que o `sentinel update` faz e o que acontece quando algo dá errado? |
| [Módulos do código](modulos.html) | Onde está cada responsabilidade e quem depende de quem? |
| [Entrega](entrega.html) | Como uma mudança vai de um PR a uma release e ao site? |

## Visão geral

**Quais são as peças do Sentinel, quem fala com quem e onde ficam as fronteiras de confiança?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/visao-geral-escuro.svg">
  <img alt="Visão geral" src="svg/visao-geral-claro.svg">
</picture>

Os agentes entregam eventos por dois caminhos: Claude Code e Cursor CLI chamam `sentinel hook`; o opencode carrega o plugin `sentinel.js`. Ambos falam por HTTP com o daemon, que escuta só em `127.0.0.1` e exige token Bearer. O daemon mostra notificações, atende o widget e a CLI e executa o "Abrir". É a página de entrada: no HTML, os nós levam aos outros diagramas.

[Versão interativa](visao-geral.html) · [claro](svg/visao-geral-claro.svg) · [escuro](svg/visao-geral-escuro.svg) · [fonte](fontes/visao-geral.json)

## Pedido de permissão

**O que acontece entre o agente pedir permissão e receber a decisão, inclusive sem resposta ou com o daemon fora do ar?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/permissao-escuro.svg">
  <img alt="Pedido de permissão" src="svg/permissao-claro.svg">
</picture>

No Claude Code o hook fica esperando a resposta do daemon; sem decisão, não escreve nada e o diálogo do próprio Claude Code aparece. Quando o texto a ler do pedido (de qualquer ferramenta) passa de 200 caracteres, a notificação é cortada e fica só com "Negar"; o widget mostra o texto inteiro até 4.000. Acima disso a aprovação é só no terminal e o widget mostra um trecho. "Negar" funciona em qualquer tamanho. No `Write` e no `Edit` do Claude Code continuam o trecho do conteúdo novo e os botões. No opencode, o plugin confere o dono da porta antes de ler o token, e o plugin responde pela API do opencode (`once`, `always`, `reject`) e, sem decisão, não responde. O Cursor CLI só informa início e fim de turno: não há decisão a devolver. Tipo: sequência.

[Versão interativa](permissao.html) · [claro](svg/permissao-claro.svg) · [escuro](svg/permissao-escuro.svg) · [fonte](fontes/permissao.json)

## Estados de uma sessão

**Por quais estados uma sessão passa e o que causa cada mudança?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/estados-sessao-escuro.svg">
  <img alt="Estados de uma sessão" src="svg/estados-sessao-claro.svg">
</picture>

A sessão vive na memória do daemon. "Pede permissão" não é uma fase guardada: vale enquanto houver pedido aberto. Um prompt novo ou um `Stop` mudam a fase a partir de qualquer estado; o desenho mostra os caminhos usuais. A sessão sem pedido aberto e sem eventos por 60 minutos (padrão) sai da lista. Sessões do Cursor nunca ficam em "Pede permissão" nem em "Esperando você". Tipo: ciclo de vida.

[Versão interativa](estados-sessao.html) · [claro](svg/estados-sessao-claro.svg) · [escuro](svg/estados-sessao-escuro.svg) · [fonte](fontes/estados-sessao.json)

## "Abrir"

**Ao clicar em "Abrir", como o Sentinel escolhe entre o Orca, um terminal existente no X11 e um novo terminal?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/abrir-escuro.svg">
  <img alt="&quot;Abrir&quot;" src="svg/abrir-claro.svg">
</picture>

Sessão que nasceu no Orca vai sempre para o Orca; qualquer falha vira aviso com o motivo e a pasta copiada. As demais tentam, na ordem, a janela no X11, o worktree do Orca achado pelo processo ou pela pasta e um novo terminal (`gnome-terminal`) com o comando de retomada, que só abre quando o processo do agente já terminou. O opencode não usa os passos de janela nem de terminal novo: sem worktree do Orca que contenha a pasta, mostra a pasta e o comando. Dentro de tmux ou GNU screen o terminal não vem à frente, no Wayland nenhuma janela é focada e, com várias janelas do `gnome-terminal`, a certa pode não vir para a frente (limites conhecidos). Tipo: workflow.

[Versão interativa](abrir.html) · [claro](svg/abrir-claro.svg) · [escuro](svg/abrir-escuro.svg) · [fonte](fontes/abrir.json)

## Instalação e integração com os agentes

**Como o Sentinel chega à máquina e o que ele muda em cada agente?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/instalacao-escuro.svg">
  <img alt="Instalação e integração com os agentes" src="svg/instalacao-claro.svg">
</picture>

O pacote vem de uma release (`install-release.sh`) ou de um build local (`install.sh`), e os dois terminam em `sentinel install`. O Claude Code é sempre integrado; Cursor CLI e opencode, quando detectados. A escolha fica gravada em `install.json` e é reaplicada no update. Tipo: workflow; a instalação e o update ficaram em dois diagramas para não adensar.

[Versão interativa](instalacao.html) · [claro](svg/instalacao-claro.svg) · [escuro](svg/instalacao-escuro.svg) · [fonte](fontes/instalacao.json)

## Update e rollback

**O que o `sentinel update` faz e o que acontece quando algo dá errado?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/update-escuro.svg">
  <img alt="Update e rollback" src="svg/update-claro.svg">
</picture>

Nada é trocado antes de o SHA-256 e a versão do pacote conferirem. A troca é feita pelo `sentinel install` do próprio pacote. Ao voltar para uma versão anterior à 0.5.0, as integrações que ela não conhece são guardadas e removidas antes, e restauradas se a instalação falhar. Tipo: workflow.

[Versão interativa](update.html) · [claro](svg/update-claro.svg) · [escuro](svg/update-escuro.svg) · [fonte](fontes/update.json)

## Módulos do código

**Onde está cada responsabilidade e quem depende de quem?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/modulos-escuro.svg">
  <img alt="Módulos do código" src="svg/modulos-claro.svg">
</picture>

Um workspace com dois crates: `sentinel` (daemon, CLI e hook) e `sentinel-widget`. O desenho agrupa `protocol`, `config`, `token`, `portcheck` e `agent` na "Base comum" e omite algumas dependências para continuar legível; o cartão no HTML lista as omitidas. Tipo: arquitetura, porque uma árvore mostraria pastas, não dependências.

[Versão interativa](modulos.html) · [claro](svg/modulos-claro.svg) · [escuro](svg/modulos-escuro.svg) · [fonte](fontes/modulos.json)

## Entrega

**Como uma mudança vai de um PR a uma release e ao site?**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="svg/entrega-escuro.svg">
  <img alt="Entrega" src="svg/entrega-claro.svg">
</picture>

O `ci.yml` compila, testa e aceita o pacote em contêineres limpos. A release parte de uma tag `vX.Y.Z` criada à mão na `main`: o `release.yml` confere a versão, empacota, aceita e só então publica. O `site.yml` testa o site em `site/` e o publica no GitHub Pages depois de uma mudança nele na `main` ou de uma release, só com a variável `SITE_PUBLISH` ativada; o build lê a última release. Tipo: workflow.

[Versão interativa](entrega.html) · [claro](svg/entrega-claro.svg) · [escuro](svg/entrega-escuro.svg) · [fonte](fontes/entrega.json)

## Como regenerar

Os diagramas saem de `fontes/*.json` com o [archify](https://github.com/tt-a1i/archify) 3.4.0 (commit `877e195`):

```sh
ARCHIFY=/caminho/do/archify docs/arquitetura/gerar.sh
```

Depois de uma mudança no código, atualize no JSON o que mudou, as linhas citadas em `sources` e `citations` e o `meta.repository.revision` (um commit já existente, também neste README). O `finalize` recusa citação que aponte para fora do arquivo nesse commit, mas não verifica se a linha ainda diz o que a seta afirma: isso se confere lendo.
