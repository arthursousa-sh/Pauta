# ADR 0011: O vault do Obsidian é lido no core e desenhado com d3-force

- **Data:** 2026-12-16
- **Estado:** aceita

## Contexto

O marco 8 traz a aba Vault: o grafo de notas do Obsidian dentro do Pauta, com a nota aberta ao lado e o que o Pauta sabe do projeto dela (especificação em `docs/superpowers/specs/2026-12-16-vault-design.md`). Três perguntas: onde ler o vault, com que desenhar o grafo e se o Pauta pode escrever nele.

## Decisão

**Leitura em `pauta-core/src/vault.rs`, sem dependência nova.** A varredura, a extração de `[[links]]` e a resolução de alvos ficam em Rust, como o resto da leitura de arquivos. A interface recebe o grafo pronto (`vault_index`) e, para cada nota, o mapa de alvo → caminho (`vault_note`). Assim a regra de resolução existe uma vez só, e um teste de Rust a cobre. `std::fs` basta para percorrer a pasta; um crate como `walkdir` pouparia umas dez linhas.

**Grafo com `d3-force` e canvas.** `d3-force` só calcula posições (link, carga com Barnes–Hut, centro, colisão), é pequeno e não toca no DOM. O desenho, o zoom e o arrasto são escritos à mão em canvas, com o estilo do Pauta.

- *Física própria:* umas cem linhas, mas a carga entre todos os pares é O(n²) e o vault só cresce. Manter um integrador e um quadtree não é o trabalho deste app.
- *Sigma.js + graphology:* WebGL e muitos recursos prontos, mas duas dependências grandes e um visual difícil de casar com o caderno.
- *SVG:* um elemento por nó e por aresta fica lento acima de algumas centenas, e o vault já tem 105 ligações.

**Só leitura.** O Pauta nunca escreve no vault; editar é com **Abrir no Obsidian** (`obsidian://open?path=…`). Isso evita conflito com o Obsidian aberto ao mesmo tempo e espelha a regra do `AGENTS.md` do vault, onde os arquivos do Pauta são só lidos.

**Caminho do vault por computador.** O caminho muda entre as máquinas (ADR 0010), então fica em `~/.config/pauta/config.yaml` (`vault_root`), não no `pauta.yaml`. Sem valor salvo, vale o vault aberto na lista do próprio Obsidian (`obsidian.json`). Ler essa lista não cria dependência da pasta `.obsidian` do vault: se ela não existir, o autor escolhe a pasta em Configurações.

**Fronteira de confiança.** O caminho de uma nota chega da interface. `read_note` e `open_in_obsidian` aceitam só caminhos relativos terminados em `.md`, sem `..`, e conferem que o caminho canônico continua dentro do vault canônico (um link simbólico para fora é recusado).

## Consequências

- Uma dependência nova na interface (`d3-force`, com `d3-quadtree`, `d3-dispatch` e `d3-timer`).
- O grafo não mostra links não resolvidos nem anexos, ao contrário do Obsidian. Se fizer falta, `scan` passa a devolver nós "fantasma" e o canvas os desenha em cinza.
- O índice do vault é refeito inteiro a cada mudança. Para centenas de notas isso leva milissegundos; acima de 5000 notas a varredura para e avisa.
