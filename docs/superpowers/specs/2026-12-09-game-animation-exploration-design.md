# Animações por quadros em jogos — exploração e protótipo

## Intenção

Validar um fluxo visual simples para selecionar uma sequência de imagens, ajustar a duração dos quadros, escolher repetição e reproduzir a animação. O protótipo serve para aprender como a autoria deve funcionar; não grava dados na cena nem estabelece formato estável.

## Estado atual

- A VM e o runtime gerado para Macroquad decodificam quadros de GIF em RGBA e guardam a duração em centésimos de segundo.
- A VM avança GIF automaticamente ao desenhar e também expõe funções para consultar, avançar e selecionar quadros. O runtime Macroquad exportado oferece funções correspondentes.
- O ciclo de jogo Ferro recebe `delta` em `atualizar(estado, delta)`, de modo que animações dirigidas pelo programa podem avançar deterministicamente e respeitar pausa/reinício do estado.
- O executor WebAssembly representa imagens pelo caminho do recurso e dimensões; seu protocolo não decodifica quadros nem expõe o estado/duração do GIF. Portanto, a semântica de GIF animado não é atualmente compatível com a VM/Rust.
- GIF não expressa a intenção de edição de uma cena (duração editável por quadro, loop selecionável e associação explícita ao código) e pode esconder custo de memória. Spritesheets são compatíveis com o recorte de imagem existente, mas precisam de metadados de grade. Um recurso de animação separado pode declarar quadros e tempos, porém criaria formato público antes de validar a experiência.

## Abordagens consideradas

1. **Usar GIF diretamente.** É o caminho menor para executar animações existentes; a duração é carregada do arquivo. Não atende duração editável nem paridade Web hoje.
2. **Spritesheet mais metadados de grade.** Reutiliza `desenhar_porcao_imagem`, economiza arquivos e exporta imagens simples. Exige convenções/arquivo de metadados para grade irregular e tempos.
3. **Recurso de animação separado com lista de quadros, durações e loop.** É explícito e pode funcionar em todos os backends, mas acrescenta formato e API antes de comprovar o fluxo de autoria.

## Escolha para o protótipo

Implementar uma prévia transitória dentro do editor de cenas: selecionar múltiplas imagens, ordená-las pelo nome com comparação numérica, alterar a duração de cada quadro, ligar/desligar loop e usar reproduzir, pausar, avançar, voltar e reiniciar. O estado existe somente enquanto o diálogo estiver aberto. O limite de protótipo será 120 arquivos e 16 milhões de pixels RGBA agregados (64 MiB decodificados); o diálogo explica quando o limite for excedido.

A demonstração do jogo usará o ciclo `atualizar/desenhar` e o tempo `delta`, deixando explícito como loop, pausa e reinício se relacionam ao estado do programa. Nenhum `.cena`, `.design`, `.projeto` ou manifesto ganha propriedades de animação.

## Limites e compatibilidade

- O protótipo não persiste configuração, gera metadados, associa seleção visual a entidade de jogo nem propõe sistema de colisão.
- GIF na VM/Rust continua compatível. O documento recomenda que qualquer implementação posterior decida um contrato único para conteúdo/tempo antes de ampliar exportação.
- A exportação Web fica fora da implementação de playback desta issue; documentar a necessidade de incorporar bytes e usar um decoder compartilhado ou converter recursos em quadros determinísticos.
- A duração é editável no protótipo; o loop alterna entre repetição e parada no último quadro. Reproduzir começa no quadro atual, reiniciar volta ao primeiro e pausa conserva quadro e tempo acumulado.

## Critérios de sucesso

- Usuário carrega uma sequência de pelo menos dois arquivos, vê nomes e quadro atual, ajusta duração, alterna loop e reproduz/pausa/reinicia sem editar arquivos do projeto.
- Exemplo de jogo demonstra playback controlado pelo estado e pelo `delta` no executor da IDE; VM e Rust têm caminhos de execução existentes documentados; limitação Web fica demonstrada por código/teste.
- A recomendação para uma implementação posterior inclui trade-offs, compatibilidade, orçamento de memória e direção de API sem introduzir formato estável.
