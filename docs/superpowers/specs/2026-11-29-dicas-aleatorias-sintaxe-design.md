# Design: dicas aleatórias de sintaxe no diálogo de Dicas

Status: aguardando aprovação.

## Intenção

Quem abre o diálogo de Dicas (F3) deve encontrar uma dica diferente a cada abertura,
com material suficiente para percorrer toda a sintaxe implementada pelo compilador
Ferro (`.fer`). Hoje o diálogo sempre abre a primeira de oito dicas sobre recursos
da IDE; as dicas de sintaxe ficam espalhadas pela Ajuda (F1) e não são descobertas
pelo F3.

## Objetivos

- Manter o diálogo `#tips` existente e suas oito dicas de IDE.
- Acrescentar uma categoria **Sintaxe** no mesmo diálogo, com um seletor visível
  `Sintaxe | IDE`.
- Fazer `open()` sortear uma dica dentro da categoria ativa, em vez de sempre
  começar no índice 0.
- Cobrir explicitamente todos os construtos da linguagem Ferro implementada,
  com um catálogo verificável — não apenas “muitas dicas”.
- Evitar repetição imediata, percorrer todas as dicas antes de reiniciar e
  persistir esse progresso localmente.
- Mostrar um trecho de código Ferro válido em cada dica de sintaxe e oferecer
  um atalho para abrir o tópico correspondente na Ajuda.

## Não objetivos

- Não alterar lexer, parser, HIR, VM ou Rust gerado.
- Não reviver o Portugol clássico (`.por`), `UI.*` ou a sintaxe legada de
  `inclua biblioteca`, `const`, `caso contrario`.
- Não transformar cada constante de biblioteca (por exemplo, todas as teclas) em
  uma dica separada; a cobertura de biblioteca é por módulo.
- Não enviar dados de uso para lugar nenhum; o estado fica em `localStorage`.
- Não substituir o sistema de ajuda contextual existente
  (`contextual-guidance.ts`, `diagnostic-guidance.ts`).
- Não mexer em `apps/desktop/package-lock.json` (já modificado no checkout).

## Anti-objetivos

- Dica com código que o compilador Ferro rejeita.
- Catálogo que “parece” completo mas deixa construtos do parser sem dica.
- Sortear sempre a mesma dica nas primeiras aberturas.
- Esconder as dicas de IDE ou quebrar o atalho F3 e a preferência
  “Mostrar dicas ao iniciar”.

## Restrições e contexto encontrado

- O desktop é Tauri 2 + TypeScript/Vite, sem framework de UI.
  `apps/desktop/src/tips.ts` manipula DOM diretamente e usa `<dialog>`.
- `apps/desktop/src/assets/tips/index.json` contém apenas 8 dicas de IDE, com
  campos `id`, `badge`, `title`, `shortcut`, `visual`, `description`.
- `renderTipVisual(kind)` em `tips.ts` tem ilustrações SVG fixas para
  `rust-bridge`, `debugger`, `learning`, `ui-preview`, `workspace`, `palette`,
  `themes` e `ferro`. Não escala para dezenas de construtos.
- `open()` hoje chama `showTip(0)`; `showTip(offset)` navega em círculo.
- A Ajuda já traz fontes úteis, mas com papéis diferentes:
  - `apps/desktop/src/help-assets/topicos/linguagem_ferro/` — 48 arquivos HTML
    de referência de sintaxe (36 páginas folha), carregados sob demanda por
    `help.ts` com `import.meta.glob`.
  - `apps/desktop/src/ferro-help.ts` — 9 tópicos didáticos ricos, alguns com
    exemplos `.fer` válidos.
  - `apps/desktop/src/help-assets/recursos/exemplos-ferro/` — 77 exemplos
    `.fer` válidos, validados por `tests/help-examples-ferro.test.mjs`.
  - `apps/desktop/src/ferro-stdlib-catalog.ts` — 16 módulos de biblioteca, com
    paridade verificada contra `crates/ferro-frontend/src/parser/stdlib.rs` e
    `constants.rs` por `tests/ferro-stdlib-parity.test.mjs`.
- `help-navigation.ts` inclui um mapa com palavras de `UI.*` removidas; ele é
  útil para navegação da Ajuda, mas **não** deve ser a fonte de verdade da
  cobertura de sintaxe.
- Os testes do frontend rodam com
  `npm test` (`node --experimental-strip-types --test tests/*.test.mjs`) e o
  build com `npm run build` (`tsc && vite build`).
- `tests/proprietary-ui.test.mjs` hoje exige que o diretório de dicas tenha
  exatamente `index.json`; esse teste precisa ser atualizado.

## Abordagens consideradas

1. **Substituir** as 8 dicas de IDE por um catálogo só de sintaxe.
   Mais simples, mas remove a introdução aos recursos da IDE que já existe.
2. **Manter as dicas de IDE e acrescentar a categoria Sintaxe no mesmo diálogo.**
   Preserva o que existe e concentra tudo no F3. Custo: novo catálogo, controle
   de categoria, seleção aleatória e testes de cobertura. **Escolhida.**
3. **Criar um diálogo separado** de dicas de sintaxe com outro atalho.
   Separação mais limpa, mas mais um ponto de entrada e nenhuma reutilização do
   F3 que o usuário já conhece.

A escolha foi a 2. Dentro dela, duas decisões são nossas, corrigíveis:

- A categoria inicial é **Sintaxe**, porque foi o pedido. A última categoria
  usada é lembrada; o seletor permite voltar a “IDE”. Não haverá categoria
  “Todas”, para não diluir a garantia de cobertura.
- “Aleatória” significa: sortear ao abrir e ao trocar de categoria, com botão
  explícito **Sortear outra**; `←`/`→` continuam navegando sequencialmente.

## Desenho da solução

### Arquivos e responsabilidades

- `apps/desktop/src/assets/tips/index.json` — permanece com as 8 dicas de IDE.
  Nenhum campo novo é obrigatório; a categoria é inferida como `ide`.
- `apps/desktop/src/assets/tips/syntax.json` — novo catálogo de metadados das
  dicas de sintaxe. Cada item:
  - `id: string` (estável e único);
  - `badge: string` (área, por exemplo `Tipos`, `Controle`, `Matematica`);
  - `title: string`;
  - `description: string` (1–3 frases curtas, em português);
  - `snippet: string` (nome do arquivo em `snippets/`, sem caminho);
  - `helpTopic?: string` (id de tópico HTML da Ajuda ou id `ferro:*`);
  - `covers: string[]` (ids de construtos definidos em `tips-catalog.ts`).
- `apps/desktop/src/assets/tips/snippets/*.fer` — um arquivo por dica de
  sintaxe, com programa Ferro completo e válido (inclui `funcao inicio()`),
  curto o bastante para caber no diálogo. É a fonte do trecho mostrado.
- `apps/desktop/src/tips-catalog.ts` — módulo puro, sem DOM e sem
  `import.meta.glob`. Exporta:
  - `TipCategory = "ide" | "syntax"`;
  - `TipItem` (união discriminada por `category`);
  - `SYNTAX_CONSTRUCT_IDS` (lista canônica abaixo);
  - `loadIdeTips()` e `loadSyntaxTips()` recebendo os dados já importados, para
    que os testes em Node possam validar o catálogo sem Vite.
- `apps/desktop/src/syntax-tips.ts` — adaptador Vite: importa `syntax.json` e
  os snippets com `import.meta.glob<string>("./assets/tips/snippets/*.fer", …)`,
  devolve `TipItem[]` e valida em desenvolvimento que todo `snippet` existe.
- `apps/desktop/src/tips-selection.ts` — módulo puro de seleção e persistência
  de estado (detalhes abaixo), com `rng: () => number` injetável.
- `apps/desktop/src/tips.ts` — mantém `mountTips`, passa a receber
  `openHelp?: (topicId?: string) => void`, monta as abas, usa a seleção
  aleatória e renderiza o snippet.
- `apps/desktop/src/main.ts` — passa `openHelp` para `mountTips`.
- `apps/desktop/index.html` — marcação das abas, do botão **Sortear outra** e
  do botão **Abrir ajuda**.
- `apps/desktop/src/styles/dialogs.css` — estilos das abas, do `<pre>` de
  código e do botão de ajuda.
- `docs/UX.md` — uma linha documenting o F3 com categorias e sorteio.

### Cobertura de sintaxe

`SYNTAX_CONSTRUCT_IDS` é a lista canônica. Um construto só entra nela se o
parser/HIR aceita a forma correspondente. Cada id deve aparecer em pelo menos
um item de `syntax.json` (`covers`). Meta: pelo menos 91 dicas de sintaxe —
uma por construto — além das 8 dicas de IDE.

Fundamentos e tipos:

`literal.inteiro`, `literal.real`, `literal.cadeia`, `literal.caracter`,
`literal.logico`, `comentario.linha`, `comentario.bloco`, `vinculo.imutavel`,
`vinculo.mutavel`, `tipo.inteiro`, `tipo.real`, `tipo.logico`, `tipo.cadeia`,
`tipo.caracter`, `tipo.vazio`, `tipo.vetor`, `tipo.registro`, `tipo.enum`,
`tipo.opcao`, `tipo.resultado`.

Entrada e saída:

`io.escreva`, `io.escreval`, `io.leia`.

Expressões e operadores:

`operador.adicao`, `operador.subtracao`, `operador.multiplicacao`,
`operador.divisao`, `operador.modulo`, `operador.negacao`,
`operador.positivo`, `operador.logico.e`, `operador.logico.ou`,
`operador.logico.nao`, `operador.bitwise.and`, `operador.bitwise.or`,
`operador.bitwise.xor`, `operador.bitwise.not`, `operador.bitwise.shift`,
`operador.relacional.igualdade`, `operador.relacional.desigualdade`,
`operador.relacional.ordem`, `atribuicao.simples`, `atribuicao.composta`,
`precedencia`, `interpolacao`, `operador.tentativa`, `acesso.campo`,
`acesso.indice`.

Controle de fluxo:

`condicional.se`, `condicional.senao`, `condicional.senao_se`,
`escolha.caso`, `escolha.coringa`, `laco.enquanto`, `laco.faca_enquanto`,
`laco.para`, `laco.pare`, `laco.continue`, `retorno`, `expressao_final`.

Itens, funções e tipos nomeados:

`funcao`, `inicio`, `parametro.tipado`, `parametro.mutavel`, `registro`,
`enum`, `chamada.modulo`, `tela.codigo`.

Vetores:

`vetor.literal`, `vetor.vazio`, `vetor.adicionar`, `vetor.remover`,
`vetor.obter`, `vetor.tamanho`, `atribuicao.indice`.

Biblioteca padrão (um tópico por módulo implementado):

`stdlib.Matematica`, `stdlib.Texto`, `stdlib.Tipos`, `stdlib.Util`,
`stdlib.Calendario`, `stdlib.Arquivos`, `stdlib.Dialogo`,
`stdlib.AreaTransferencia`, `stdlib.Notificacao`, `stdlib.Telas`,
`stdlib.Json`, `stdlib.Internet`, `stdlib.Graficos`, `stdlib.Teclado`,
`stdlib.Mouse`, `stdlib.Sons`.

`helpTopic` de cada dica deve apontar para um tópico que realmente exista:
um dos arquivos em `help-assets/topicos/**`, um dos ids `ferro:*` de
`FERRO_HELP_TOPICS` ou um dos ids `ferro-lib:<Modulo>` presentes em
`FERRO_HELP_LIBRARIES` (por exemplo, `ferro-lib:Matematica`). As 16 dicas
`stdlib.*` devem usar esse último formato e, portanto, também exibem o botão
“Abrir ajuda”. Quando não houver tópico exato, o botão é oculto.

### Seleção aleatória

Estado persistido em `localStorage` sob `ferro.tips.state.v1`:

```json
{
  "category": "syntax",
  "syntax": { "seen": ["..."], "recent": ["..."], "lastId": null },
  "ide": { "seen": [], "recent": [], "lastId": null }
}
```

Regras em `tips-selection.ts`:

1. A categoria é lida do estado; se ausente ou inválida, usa `syntax`.
2. IDs desconhecidos são descartados ao carregar (o catálogo pode mudar entre
   versões). Estado corrompido volta ao inicial sem erro visível.
3. `pickRandomTip(items, state, rng = Math.random)` escolhe entre os itens da
   categoria ativa que não estão em `recent` (últimos 5) e que não são
   `lastId`. A exclusão de `recent`/`lastId` vale sempre, inclusive depois que
   todas as dicas já foram vistas.
4. Prefere itens ainda não vistos (`seen`). Quando não resta nenhum item não
   visto elegível, escolhe entre os elegíveis vistos e **reinicia o ciclo**:
   `seen` passa a conter apenas o item escolhido. Se o catálogo for tão pequeno
   que não haja elegíveis fora de `recent`/`lastId`, relaxa primeiro `recent` e
   só então `lastId` — nunca escolhe `lastId` quando houver outra opção.
5. Marca o escolhido em `seen`, empurra para `recent` (tamanho máximo 5) e
   atualiza `lastId`.
6. `showTip(offset)` continua sequencial dentro da categoria ativa e também
   atualiza `lastId`; `recent` só muda no sorteio.
7. Trocar de categoria chama `pickRandomTip` na nova categoria e atualiza
   `category` no estado.
8. `open()` sempre sortea — inclusive quando disparado pela preferência
   “Mostrar dicas ao iniciar”.

A função é pura: recebe estado, devolve `{ tip, state }`. `tips.ts` cuida de
gravar em `localStorage` com `try/catch`, seguindo o padrão atual da chave
`ferro.tips.showOnStartup`.

### Interface

Markup em `index.html`, dentro de `#tips`, antes de `.tips-meta`:

```html
<div class="tips-tabs" role="tablist" aria-label="Tipo de dica">
  <button type="button" role="tab" data-tips-category="syntax" aria-selected="true">Sintaxe</button>
  <button type="button" role="tab" data-tips-category="ide" aria-selected="false">IDE</button>
</div>
```

Em `.tips-actions`, acrescentar:

```html
<button id="tips-random" type="button" aria-label="Sortear outra dica">Sortear outra</button>
<button id="tips-help" type="button" hidden>Abrir ajuda</button>
```

Comportamento visual:

- `#tips-badge` mostra o `badge` da dica; `#tips-shortcut` mostra o atalho da
  dica de IDE ou o rótulo curto do tópico de Ajuda na dica de sintaxe.
- `#tips-title` mantém `aria-live="polite"` e o formato
  `n/total — título`, onde `n` é a posição da dica na categoria ativa.
- Para dicas `ide`, `#tips-visual` continua recebendo o SVG de
  `renderTipVisual(kind)`.
- Para dicas `syntax`, `#tips-visual` recebe um
  `<pre class="tip-code-preview"><code>…</code></pre>` com os tokens de
  `tokenizeFerroCode()` (`help-navigation.ts`), sem `innerHTML`. O snippet vem
  do arquivo `.fer` correspondente.
- `#tips-help` é visível somente quando `helpTopic` existe; o clique fecha o
  diálogo e chama `openHelp(helpTopic)`.
- Abas usam `aria-selected`; setas do teclado já navegam dicas. A navegação
  entre abas é por Tab/Enter, sem atalho novo.
- `#tips` passa a `width: min(720px, calc(100% - 24px))`; o `<pre>` usa
  `overflow-x: auto`, fonte mono e cores dos tokens já existentes
  (`.hl-keyword`, `.hl-type` etc.).

### Validação dos snippets

Cada arquivo em `snippets/` é um programa Ferro completo. Um novo teste Rust
em `crates/ferro-frontend/tests/tips_snippets.rs` percorre esse diretório via
`CARGO_MANIFEST_DIR`, chama `ferro_frontend::lower(source)` para cada arquivo e
falha com o nome do arquivo se houver diagnóstico. Isso impede que uma dica
ensine sintaxe que o compilador não aceita.

## Testes

- `apps/desktop/tests/proprietary-ui.test.mjs` — atualizar a asserção de que
  `assets/tips/` contém só `index.json`; agora deve aceitar `index.json`,
  `syntax.json` e `snippets/`. Manter a proibição de imagens legadas.
- `apps/desktop/tests/tips-catalog.test.mjs` (novo) — lê os dois JSONs e os
  snippets; valida ids únicos, campos obrigatórios, existência de cada
  `snippet`, `helpTopic` conhecido, e que a união de `covers` é exatamente
  `SYNTAX_CONSTRUCT_IDS` (sem ids desconhecidos e sem construto descoberto).
- `apps/desktop/tests/tips-selection.test.mjs` (novo) — com `rng` fixo, testa:
  nunca repetir `lastId`, preferir não vistos, respeitar `recent`, reiniciar
  `seen` após cobrir tudo e preservar itens válidos ao carregar estado sujo.
- `apps/desktop/tests/tips-dialog.test.mjs` (novo) — verifica no HTML e no
  código-fonte que existem as abas, `#tips-random`, `#tips-help`, que `open()`
  usa `pickRandomTip` e que `main.ts` passa `openHelp`.
- `crates/ferro-frontend/tests/tips_snippets.rs` (novo) — compila todos os
  snippets.
- Comandos de verificação: `cd apps/desktop && npm test && npm run build` e
  `cargo test -p ferro-frontend`.

## Documentação

- `docs/UX.md`: registrar que F3 abre uma dica aleatória, com abas Sintaxe/IDE
  e botão “Sortear outra”.
- Nenhuma alteração em README, CHANGELOG ou mensagens de commit com
  atribuição de IA.

## Decidido pelo builder

- Texto exato das dicas e a divisão em frases curtas.
- Ordem dos itens dentro de `syntax.json` (a ordem só afeta `n/total` na
  navegação sequencial).
- Nomes específicos dos arquivos de snippet e o estilo CSS exato, desde que
  sigam as classes e tokens já usados em `dialogs.css`.
- Se um construto precisar de mais de um exemplo para ficar claro, criar mais
  de uma dica apontando para o mesmo id de cobertura.

## Pendente do parceiro

Nada, além da aprovação deste documento.
