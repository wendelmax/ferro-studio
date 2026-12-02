# Editor de cenas para jogos 2D — design

## Objetivo

Permitir definir cenas de jogos 2D visualmente em arquivos `.cena`, editar posições e propriedades no editor, e consumir esses dados como constantes tipadas no Ferro, sem criar código `.fer` gerado no projeto.

## Decisões

- Cada cena é um arquivo `.cena` nomeado pelo arquivo, como `Fase1.cena`, dentro do projeto de jogo ou biblioteca de jogo.
- O formato é XML no estilo dos manifestos. `<Cena>` declara nome, dimensões e versão; elementos `<Objeto>` declaram nome, tipo visual e propriedades tipadas.
- `Imagem`, `Retangulo`, `Elipse` e `Texto` são os tipos visuais iniciais. Objetos podem declarar posição, tamanho, rotação, opacidade, camada e visibilidade.
- Propriedades próprias do jogo são declaradas explicitamente como valores tipados, separadas das propriedades visuais.
- Listas são explícitas: objetos com o mesmo atributo `Lista` formam vetores paralelos acessíveis pela cena; nomes semelhantes sem esse atributo não são agrupados por inferência.
- O nome do arquivo cria o namespace: `Fase1.jogador.x`, `Fase1.jogador.imagem`, `Fase1.moedas.x`.
- As referências de imagem são resolvidas pela biblioteca de recursos que o projeto já referencia. A análise diagnostica referência ausente, nomes duplicados e coordenadas fora do palco.
- O editor oferece canvas, seleção, mover/redimensionar, propriedades e alternância entre Design, Dividido e Marcação, seguindo a arquitetura do designer `.design`.
- A prévia visual deve usar o mesmo renderer Macroquad do jogo. O primeiro corte não adiciona física, colisão, animação, tilemap nem câmera.
- O exemplo Coletor de Estrelas passa a usar a cena para posição inicial da nave e cenário de fundo.

## Fora de escopo

Exportação web, mudança do ciclo de execução, geração de arquivo `.fer`, implementação de `Cenas.desenhar`, física/colisão, animação, tilemap e câmera.

## Riscos e mitigação

- **Resolução de nomes de cenas e recursos:** validar o arquivo dentro do grafo `.programa` e emitir diagnóstico no próprio `.cena`.
- **Canvas diferente do runtime:** reutilizar o backend Macroquad para prévia e validar o exemplo dentro da execução normal do jogo.
- **Vetores de objetos inconsistentes:** exigir que membros de uma lista tenham o mesmo esquema de propriedades e informar o primeiro membro divergente.
