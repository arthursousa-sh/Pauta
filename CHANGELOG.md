# Mudanças

As versões seguem o [versionamento semântico](https://semver.org/lang/pt-BR/). Cada versão sai como pré-lançamento e só vira estável depois de uso real.

## [Não lançado]

- Aba Vault (`Alt+5`): o grafo do seu vault do Obsidian dentro do Pauta. Clique num nó para ler a nota ao lado; os `[[links]]` navegam, e Abrir no Obsidian leva à edição. Notas com `pauta_quadro` mostram o quadro, os prazos, os cartões em andamento e os posts ligados, e os quadros aparecem como losangos no grafo. O vault é detectado no Obsidian ou escolhido em Configurações, e o Pauta só o lê. Configurações passa a `Alt+6`.
- Cartões mudam de quadro: arraste o cartão até a aba de outro quadro, ou escolha o quadro no campo Quadro do editor. Ele cai na coluna de mesmo nome (Rascunho → Rascunho) ou, se ela não existir, na coluna de entrada, e os anexos vão junto. No MCP, `pauta_move_card` aceita `board`.

## [0.1.0] - 2026-11-06

Primeira versão instalável.

- Quadros de conteúdo e de projetos, com cartões em Markdown e YAML numa pasta sua.
- Calendário único para posts, prazos e marcos, com visão semanal e exportação em `.ics`.
- Tela Início com Brief, Postar hoje, Avisos, Agenda, Ritmo, Ideias e Projetos.
- Lembretes no desktop, bandeja e inicialização automática.
- Tela Ritmo, com metas de cadência por rede e histórico por semana e por mês.
- Resultados dos posts, digitados ou importados de CSV.
- Pedidos de arte para o Claude Design.
- Conector MCP (`pauta-mcp`), incluído no pacote `.deb`.
- Identidade visual do Caderno editorial, em claro e em Grafite.
