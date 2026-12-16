# Aba Vault: o grafo do Obsidian dentro do Pauta (marco 8)

Data: 2026-12-16. Estado: aprovado pelo autor na entrevista; implementação direta, sem paradas.

## 1. Objetivo

Ver e navegar o vault do Obsidian sem sair do Pauta: o grafo de notas numa aba própria, clique num nó abre a nota, e a nota mostra o que o Pauta sabe do projeto dela (quadro, prazos, cartões, posts).

**Por quê:** o vault (`~/.hermes/vault`) guarda o contexto longo dos projetos e o Pauta guarda tarefas e datas. Hoje, para juntar os dois, o autor alterna de app. O vault já liga notas a quadros pela propriedade `pauta_quadro` (19 notas usam), então a ponte existe; falta a tela.

**Fora do escopo:** editar notas no Pauta (o Pauta nunca escreve no vault); grafo local; nós de links não resolvidos; imagens embutidas (`![[x.png]]`); links em propriedades do cabeçalho; ferramentas MCP novas; a linha `Vault:` nas notas dos cartões.

**Antimetas:** um Pauta que altera o vault; uma tela que trava com o vault grande; depender da pasta `.obsidian` para funcionar (seção 5.6 do Design Document).

## 2. Decisões do autor (2026-12-16)

- Nova aba **Vault** na barra lateral. O grafo ocupa a tela; clicar num nó abre a nota num painel à direita, com o bloco **No Pauta** no topo.
- Nota: **ler e seguir links**. Markdown renderizado, `[[wikilinks]]` navegam para a outra nota, botão **Abrir no Obsidian** para editar.
- Bloco No Pauta mostra as quatro coisas: resumo do quadro, próximos prazos, cartões em andamento (clicáveis) e posts ligados.
- Ligação nota ↔ Pauta: **só `pauta_quadro`** no cabeçalho da nota (texto ou lista). Os **quadros do Pauta aparecem como nós** no grafo, ligados às notas que os citam.
- Motor do grafo: **d3-force + canvas** (ADR 0011).
- Recursos da v1: **busca que destaca nós**, **cores por pasta**, **atualização ao vivo** quando o vault muda.
- Caminho do vault: **detectado** na lista de vaults do Obsidian e **trocável em Configurações**; fica por computador.

## 3. Backend

### 3.1 `pauta-core/src/vault.rs` (sem Tauri, sem dependência nova)

- `scan(root) -> VaultIndex`: percorre o vault recursivamente, pula pastas que começam com `.` (`.obsidian`, `.git`, `.trash`, `.claudian`), lê só `*.md`. Para cada nota: `path` relativo com `/`, `title` (nome do arquivo sem `.md`), `folder` (primeiro segmento do caminho; `""` na raiz) e `boards` (de `pauta_quadro`, via `fields::get_list`; cabeçalho inválido = sem quadros, a nota entra mesmo assim).
- Links: `[[alvo]]`, `[[alvo|apelido]]`, `[[alvo#seção]]`, `[[alvo^bloco]]` e `![[alvo]]` no corpo, fora de blocos de código e de código em linha. Arestas únicas, sem laços, só entre notas que existem.
- Resolução (regra do Obsidian, sem diferenciar maiúsculas): alvo com `/` casa com o caminho relativo (com ou sem `.md`); sem `/`, casa pelo nome do arquivo; empate fica com o caminho mais curto, e depois a ordem alfabética.
- `read_note(root, rel) -> VaultNote { path, title, body, boards, links }`: `body` sem o cabeçalho; `links` mapeia cada alvo citado (texto antes de `|`, `#` e `^`) para o caminho resolvido ou `null`. **Fronteira de confiança:** `rel` tem de ser relativo, terminar em `.md`, não ter `..`, e o caminho canônico tem de ficar dentro do vault canônico.
- `detect(obsidian_json) -> Option<PathBuf>`: lê `obsidian.json`; prefere o vault com `"open": true`, senão o de maior `ts`; só devolve pastas que existem. `obsidian_json_paths()` lista os lugares do arquivo (nativo, snap, flatpak).
- `obsidian_uri(abs) -> String`: `obsidian://open?path=<caminho codificado em %XX>`.

### 3.2 `pauta-app`

- Configuração por computador em `~/.config/pauta/config.yaml`, chave `vault_root`. `get_preferences` passa a devolver `vault_root` (o salvo, ou o detectado) e `vault_detected` (bool). `set_preference("vault_root", texto | null)`: `null` volta ao detectado.
- Comandos: `vault_index()`, `vault_note(path)`, `open_in_obsidian(path)` (mesma validação de `read_note`). Sem vault configurado nem detectado: erro `no_vault`.
- Vigia: `watcher.rs` passa a receber o que fazer na mudança. Um segundo observador no vault emite `pauta://vault-changed` (mesmo atraso de 300 ms). É religado quando `vault_root` muda.
- `pauta-cli vault-json <pasta>`: imprime `{ index, notes }` para as fixtures dos testes de navegador.

## 4. Interface

### 4.1 Navegação

`View` ganha `"vault"`. Barra lateral: Início, Quadros, Calendário, Ritmo, **Vault** (`Alt+5`, ícone `share-2` da Lucide), Configurações (`Alt+6`). A paleta de comandos ganha "Vault".

### 4.2 Tela

```
+------------------------------------------+--------------------------+
| Vault  37 notas     [Buscar nota......]  | Abstract Tex   [Obsidian]|
|                                          | projetos/        [x]     |
|         o---o                            | -- No Pauta ------------ |
|        /     \     o                     | ■ abstract-tex [Abrir]   |
|   ◆---O-------o---o                      | Ideia 3 · Produção 2 ... |
|        \       \                         | Prazos: 20/12 Release    |
|         o       o----o                   | Em andamento: ...        |
| legenda: ● projetos ● decisoes ◆ quadro  | Posts: 18/12 Instagram   |
|                                          | ------------------------ |
|                                          | ## Resumo ...            |
+------------------------------------------+--------------------------+
```

- **Grafo** (`VaultGraph.svelte`): canvas com `devicePixelRatio`. Simulação `d3-force` (link, carga, centro, colisão). Arrastar o fundo move a vista, roda do mouse dá zoom no ponteiro, arrastar um nó o reposiciona. Passar o mouse destaca o nó e os vizinhos e mostra o nome; com zoom ≥ 1,2 todos os nomes aparecem. Tamanho do nó cresce com o grau. Clique numa nota abre a nota; clique num quadro abre o quadro na aba Quadros.
- **Cores:** nota pela pasta (oito cores categóricas `--graph-1…8` em `app.css`, com versão clara e escura; a ordem das pastas é alfabética, a raiz é neutra); quadro desenhado como losango na cor do próprio quadro (`board.color`, senão a cor de destaque). Legenda das pastas embaixo, à esquerda.
- **Busca:** digitar acende os nós cujo título contém o texto (sem acentos nem maiúsculas) e esmaece os outros; uma lista de até 8 resultados (botões) aparece sob o campo e dá o caminho por teclado; Enter abre o primeiro.
- **Acessibilidade:** o canvas é `role="img"` com rótulo ("Grafo do vault: 37 notas, 105 ligações"); a busca é o caminho por teclado. Nota aberta tem o nó com anel de destaque.
- **Ao vivo:** em `pauta://vault-changed`, refaz o índice, mantém a posição dos nós que continuam e reabre a nota aberta (ou fecha o painel se ela sumiu).

### 4.3 Painel da nota (`VaultNote.svelte`)

- Cabeçalho: título, pasta, **Abrir no Obsidian**, fechar (Esc).
- Bloco **No Pauta**, um por quadro existente em `pauta_quadro` (quadros desconhecidos são ignorados); nada se a nota não tiver quadro.
- Corpo com `marked` + `DOMPurify` (os de `lib/markdown.ts`), mais uma extensão para wikilinks: link resolvido vira `<a data-note="caminho">`, não resolvido vira `<span class="unresolved">`. Clique em `data-note` abre a nota; links `http(s)` abrem no navegador via `open_url`; nenhum clique navega a WebView. Checkboxes ficam só de leitura.

### 4.4 Bloco No Pauta (`lib/vault/pauta-info.ts`, puro, com testes)

Para um quadro:

- **Resumo:** contagem por coluna e a linha "atualizado …" + última ação (reaproveita `projects.ts`).
- **Próximos prazos:** cartões com `due` fora da coluna de concluídos e eventos com `links.board` do quadro, do mais antigo ao mais novo, atrasados primeiro e marcados; até 5.
- **Em andamento:** cartões entre a caixa de entrada e a coluna de concluídos, na ordem das colunas e do rank; até 6; clique abre o editor do cartão.
- **Posts ligados:** cartões com `publication` cujo quadro é este ou cujo `links.board` é este; próximos (agendados/planejados) primeiro, depois os 3 últimos publicados; até 5.
- Listas cortadas mostram "+N".

### 4.5 Configurações

Seção **Vault do Obsidian**: caminho em uso, de onde veio (detectado ou escolhido), **Escolher pasta…** (diálogo de pasta), **Usar o detectado**.

### 4.6 Estados vazios

Sem vault: texto explicando e botão para Configurações. Vault sem notas: "Nenhuma nota neste vault". Erro de leitura: mensagem do backend.

## 5. Testes

- Rust: varredura (pastas ocultas, cabeçalho inválido, `pauta_quadro` texto e lista), links (apelido, seção, código ignorado, laços), resolução (caminho, nome, empate), fronteira (`..`, absoluto, não-`.md`, link simbólico para fora), `detect`, `obsidian_uri`.
- Vitest: `pauta-info.ts` (cada seção e os cortes), extensão de wikilinks, `fold` da busca.
- Navegador (`ui/e2e/vault.mjs`, com `examples/sample-vault/`): aba abre, grafo desenha, busca + Enter abre a nota, bloco No Pauta mostra o quadro, wikilink navega, Abrir no Obsidian chama o comando, axe sem violações, claro e escuro.

## 6. Deixado para quem constrói

Forças e raios exatos, as oito cores, o texto dos rótulos (passando por `t()`), e o limite de segurança de notas lidas (5000, com aviso).
