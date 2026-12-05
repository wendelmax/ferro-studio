# Ferro Studio — Web Playground

Playground estático, sem dependências JavaScript externas, movido pelo crate
[`ferro-wasm`](../../crates/ferro-wasm) compilado para
`wasm32-unknown-unknown`. Publicado em
[wendelmax.github.io/ferro-studio](https://wendelmax.github.io/ferro-studio/).

## Interface

O playground ocupa a viewport como um workbench: **Arquivo · Editar · Executar · Exibir · Ajuda** na barra de menus, toolbar compacta, lateral com `Arquivos / Exemplos / Trilha`, editor ao centro, painel inferior com abas e uma status bar com mensagem, cursor e progresso da trilha. Os menus abrem com clique; `Tab`, setas, `Enter` e `Escape` também funcionam.

## Uso

- **Abrir .fer**: menu `Arquivo → Abrir .fer…` ou botão `Abrir .fer` na toolbar.
  Usa o seletor nativo quando o navegador permite; nos demais, abre um seletor comum.
- **Salvar**: `Arquivo → Salvar` (ou o botão `Salvar`) grava no mesmo arquivo
  quando há permissão; caso contrário, baixa uma cópia. `Arquivo → Novo` cria
  `sem-titulo-N.fer`.
- **Editar**: o menu `Editar` reúne `Validar` e `Formatar`.
- **Abas**: exemplos, arquivos e lições abertos viram abas. Trocar de aba
  preserva o texto editado; `×` na aba a fecha e o `+` ao lado cria uma nova.
- **Exemplos**: onze programas organizados por grupo na lateral, incluindo
  entrada tipada, vetores e `Resultado`.
- **Trilha**: seis lições curtas. `Executar → Verificar lição` compara a saída
  do seu programa com o esperado; o progresso fica no navegador e aparece na
  status bar. A entrada padrão é fixa nas lições.
- **Telas**: cada tela é uma aba `.tela` que junta o design (`.design`,
  pseudo-XAML) e o código (`.fer`). A aba mostra três colunas: **Design**,
  **Código** e **Prévia**, à direita. A prévia se refaz sozinha enquanto você
  digita, com a mesma execução e o mesmo desenho da IDE. Se algo não compila,
  a última prévia boa fica esmaecida com o erro por cima. Em telas estreitas,
  design e código ficam empilhados e a prévia continua à direita.
  `Arquivo → Nova tela` cria uma tela de partida; `Salvar` grava o par
  `.design` + `.fer`; `Compartilhar` gera um link `#tela=` com os dois.
  `Telas.abrir` empilha outra aba `.tela` aberta por cima.
- **Painel inferior**: o Terminal mostra a saída e os erros. `Exibir` também
  abre a Referência de sintaxe (pesquisável; clique insere o trecho no
  editor). Os botões `−`/`+` no cabeçalho ajustam a altura do painel.
- **Lateral**: os títulos `Arquivos`, `Exemplos` e `Trilha` recolhem e expandem
  cada seção.
- **Executar** (toolbar ou menu) ou `Ctrl/Cmd+Enter` roda a aba ativa.
  `Exibir → Alternar tema` muda entre claro/escuro; o ícone deslizante na toolbar faz o mesmo.
- **Layout**: o editor e o painel inferior ficam sempre dentro da janela, sem
  rolagem da página; a lateral com arquivos, exemplos e trilha rola à parte.

## Build local

```bash
rustup target add wasm32-unknown-unknown
./scripts/build-web-playground.sh
python3 -m http.server 8080 --directory apps/web-playground/dist
```

O build precisa do Node 22 ou mais novo: ele copia os módulos da tela em
execução da IDE (`apps/desktop/src/designer`) tirando as anotações de tipo.

Abra `http://localhost:8080`. Para checar as soluções da trilha com o WASM
real, rode `node scripts/check-web-lessons.mjs` depois do build.
