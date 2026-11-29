# Playground web como workbench — design

Data: 2026-11-29

## Intenção

O playground web de `apps/web-playground` funciona, mas a casca atual passa a
ideia de uma página estática: largura máxima central, gradiente no fundo,
cards com sombra, botões pill e um `<select>` de "Outras ações" escondendo
comandos. Queremos uma **experiência de app na web**: chrome persistente,
menus, organização por painéis e densidade de ferramenta — sem transformar o
playground na IDE desktop.

A interface continua sendo o playground: abrir/salvar `.fer`, exemplos, trilha
de lições, execução por WASM, painel de tela, Rust gerado e referência de
sintaxe. Só a casca e o sistema visual mudam.

## Público e sucesso

Quem abre o playground para escrever e rodar Ferro em poucos segundos. Sucesso
é a pessoa encontrar Novo/Abrir/Salvar/Executar sem procurar, entender onde
fica cada saída e perceber que aquilo é uma ferramenta, não uma landing page.

## Goals

- Transformar a casca num workbench de viewport inteiro, com:
  barra de menus, toolbar compacta, lateral, editor, painel inferior e status
  bar.
- Substituir o `<select id="pg-action">` por menus de verdade, com abertura por
  clique/teclado, foco visível e `aria` correto.
- Manter a identidade Ferro (acento quente sobre neutros escuros) e os temas
  claro/escuro existentes, com menos decoração: superfícies planas, bordas de
  1px, raios pequenos, sem gradiente de fundo e sem sombras de card.
- Preservar o runtime, as lições, o sistema de arquivos e o contrato de
  realce/autocomplete.
- Rodar o resultado localmente ao final para inspeção visual.

## Non-goals

- Não virar IDE: sem explorador de projeto, sem gestão de workspace, sem
  designer visual, sem abas de diagnóstico da IDE.
- Não introduzir CodeMirror, npm, bundler, framework ou dependência JS.
- Não mexer na semântica da linguagem, nos exemplos, nas lições nem no
  `ferro-wasm`.
- Não criar landing page, hero, grade de cards nem botões pill.

## Anti-goals

- Deixar comandos importantes escondidos só em menus sem atalho ou sem
  presença na toolbar.
- Trocar a acessibilidade atual por uma interface "bonita" que quebrar foco,
  `hidden`, `aria-selected` ou navegação por teclado.
- Reintroduzir o padrão de página centralizada com `max-width` e footer
  publicitário.

## Restrições

- `apps/web-playground` continua estático e sem dependências JavaScript
  externas; `scripts/build-web-playground.sh` continua copiando os mesmos
  arquivos.
- Nenhum `innerHTML` nos módulos do playground; DOM criado com
  `createElement`/`createTextNode`. SVGs estáticos no HTML são aceitos porque
  não passam por `innerHTML`.
- `applyTheme`, a chave `pg-theme` e o realce com `pg-tok-*` permanecem.
- Testes em `apps/desktop/tests/web-playground*.test.mjs` são a rede de
  segurança. IDs usados por eles permanecem, exceto `pg-action`, que é
  substituído por menu e exige atualização dos dois testes que o simulam.
- Os breakpoints `980px`, `720px` e `420px` permanecem presentes no CSS.

## Abordagens consideradas

1. **Workbench compacto (escolhida).** Barra de menus + toolbar fina + lateral
   + editor + painel inferior + status bar ocupando a viewport. Menus reais
   substituem o combobox; `Executar` é o único botão primário. Trade-off:
   maior reescrita de CSS e trabalho de foco/aria nos menus; em troca resolve
   a causa do "AI slop" sem esconder funções.

2. **Workbench com aba "Início".** Mesma casca, com uma aba inicial de
   exemplos e trilha em cards. Melhor descoberta para quem chega pela primeira
   vez, mas reintroduz uma superfície de página dentro do app e mais estado
   para manter. Reservado como extensão futura, não incluído agora.

3. **Ferramenta minimalista com paleta de comandos.** Sem menus visíveis,
   tudo via `Ctrl+K`. É elegante, mas esconde descobertas e contraria o pedido
   explícito por menus. Descartada.

## Decisões de implementação

### Estrutura (`index.html`)

- `.pg-app` passa a ser um grid de altura `100dvh` com quatro faixas:
  `.pg-titlebar`, `.pg-toolbar`, `.pg-workspace`, `.pg-statusbar`.
- Remover `max-width` central de `.pg-main` e o `<footer>`.
- `.pg-titlebar`: marca `Fe`, menus `Arquivo`, `Editar`, `Executar`, `Exibir`,
  `Ajuda` e, à direita, o atalho de execução. Cada menu é
  `<button data-menu="...">` com `aria-haspopup="menu"` e
  `aria-expanded="false"`, seguido de `<div role="menu" hidden>` com itens
  `<button role="menuitem" data-action="...">`.
- Roteiro dos menus:
  - `Arquivo`: Novo, Abrir `.fer`…, Salvar, Baixar IDE desktop (link).
  - `Editar`: Validar, Formatar, Copiar Rust.
  - `Executar`: Executar (`Ctrl+Enter`), Verificar lição.
  - `Exibir`: Terminal, Tela, Rust, Referência, Alternar tema.
  - `Ajuda`: Referência de sintaxe, GitHub.
- `.pg-toolbar`: ícones SVG inline + texto para Novo/Abrir/Salvar; separador;
  `Executar` como único `.pg-primary`; à direita, o botão de tema com
  `id="pg-theme"`. Botões da toolbar mantêm `pg-new-file`, `pg-open-file`,
  `pg-save-file` e `pg-run`.
- `.pg-workspace`: `grid-template-columns: 240px minmax(0, 1fr)`; lateral com
  `Arquivos`, `Exemplos` e `Trilha` compactos; área do editor com abas, barra
  de lição, editor e painel inferior.
- `.pg-status`: o bloco de status deixa de ser banner acima do editor e passa
  a viver na `.pg-statusbar`, mantendo `id="pg-status"`, `pg-status-text` e
  `data-tone`. A status bar também mostra `linha · coluna` (`pg-cursor`) e o
  progresso da trilha (`pg-lesson-progress`).
- Remover `<select id="pg-action">`; seus três comandos passam para os menus
  `Editar`/`Executar`.

### Comportamento (`app.mjs`)

- Centralizar as ações existentes num mapa `ACTIONS` com chaves como `new`,
  `open`, `save`, `validate`, `format`, `rust`, `copy-rust`, `run`,
  `lesson-check`, `panel:terminal`, `panel:tela`, `panel:rust`,
  `panel:syntax`, `theme`, `focus-syntax`. Toolbar e menus chamam o mesmo
  mapa; nenhuma lógica de negócio é duplicada.
- `setupMenus()` abre/fecha o menu nas seguintes situações: clique no gatilho, hover
  quando outro menu está aberto, `Escape`, clique fora e `Tab`. Setas
  esquerda/direita trocam de menu; seta baixo foca o primeiro item. Ao executar
  um item, atualizar `aria-expanded`, esconder o menu e devolver o foco ao
  gatilho.
- `applyTheme` continua gravando `localStorage` e atualizando o rótulo do
  botão; o rótulo pode encurtar para `Claro`/`Escuro`, desde que o teste de
  persistência continue passando.
- `setStatus` continua escrevendo em `pg-status-text` e trocando `data-tone`;
  nenhuma chamada existente muda.
- Atalho `Ctrl/Cmd+Enter` continua no editor e passa a valer também quando o
  foco está na toolbar ou num menu fechado.

### Visual (`style.css`)

- Tokens: neutros em `#0f172a`/`#e2e8f0` no claro e `#0b1220`/`#27354d` no
  escuro; acento laranja existente reservado para foco, item ativo e botão
  primário. Raios de `6px` a `8px`. Sem `radial-gradient` no `body`.
- Densidade: fonte de UI `13px`, controles com `32px` de altura, `line-height`
  `1.4`; código continua em `var(--pg-code-font)` com 14px e `line-height`
  1.55.
- Menus: fundo de superfície, borda, sombra única e discreta; item ativo com
  fundo suave e barra lateral de 2px na cor de acento. Nada de pill.
- Abas do editor e do painel inferior com aparência de abas encaixadas: base
  sem borda onde encostam no conteúdo, indicador de seleção na borda superior.
- Painel inferior ocupa a largura toda e cresce da barra de abas até o fim da
  área; `min-height` reduzido para cabê-lo na viewport sem empurrar o status.
- `[hidden] { display: none !important; }`, `aria-selected`, `forced-colors`
  e `prefers-reduced-motion` permanecem.
- Responsivo: em `≤980px` a lateral encolhe; em `≤720px` ela vira faixa
  horizontal com rolagem; em `≤420px` os rótulos da toolbar viram só ícones
  com `aria-label`.

### Testes

- Atualizar o teste de estrutura: remover `pg-action` da lista de IDs
  obrigatórios e passar a exigir `data-menu`/`role="menu"`/`role="menuitem"`,
  além dos IDs preservados.
- Atualizar o teste do terminal: em vez de disparar `change` no combobox,
  clicar no item `data-action="validate"` e continuar assertando o status.
- Manter os demais 31 testes intactos; o contrato de realce, abas, lições,
  arquivos e painéis não muda.

### Verificação local

1. `node --test apps/desktop/tests/web-playground*.test.mjs`.
2. `./scripts/build-web-playground.sh` (compila `ferro-wasm` para WASM e copia
   os arquivos para `dist/`).
3. `python3 -m http.server 8080 --directory apps/web-playground/dist` em
   background e informar `http://localhost:8080` para inspeção visual. Se o
   target `wasm32-unknown-unknown` não estiver instalado, reportar o comando
   pendente em vez de fingir que o servidor está pronto.

## Deixado para quem implementa

- Valores exatos de espaçamento/tipografia e o desenho dos ícones SVG inline.
- Ordem final dos itens em `ACTIONS` e nomes das classes utilitárias.
- Decisão já tomada aqui, sem necessidade de voltar: manter o acento laranja,
  não adicionar módulos novos ao build, não criar aba "Início" agora, não
  manter `<select>` oculto por compatibilidade.
