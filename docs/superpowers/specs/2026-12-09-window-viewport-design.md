# Prévia de tamanhos de janela no designer

## Intenção

Permitir que quem desenha uma janela `.design` inspecione o mesmo layout em tamanhos comuns e personalizados, sem gravar a dimensão de prévia no documento. A prévia deve funcionar nos modos Editar e Executar e apontar controles que ficaram fora da área visível.

## Objetivos

- Oferecer presets de janela e dimensão personalizada.
- Manter tamanho da prévia independente de `Largura`/`Altura` persistidos no `.design`.
- Usar as regras de layout existentes, redimensionando o modelo de canvas em vez de escalar uma imagem pronta.
- Preservar as coordenadas lógicas e os eventos ao executar a tela no tamanho escolhido.
- Detectar overflow do conteúdo renderizado e permitir selecionar o controle afetado.
- Manter a escolha da prévia por aba, inclusive ao alternar entre janelas e layout dividido.
- Ser operável por teclado e informar o tamanho corrente a tecnologias assistivas.

## Fora de escopo

- Alterar tamanho do `.design` ou marcar o documento como modificado ao escolher preset.
- Introduzir regras responsivas que o formato e o runtime não têm.
- Implementar âncoras no runtime Slint nesta issue. Embora `Ancora` apareça nos metadados do esquema, o gerador Slint não a usa hoje; a prévia não deve alegar que esses controles reagem a resize.
- Mudar o tamanho da janela nativa do processo externo durante execução.

## Abordagens consideradas

1. Escalar via CSS a janela renderizada. É simples, mas encolhe controles e não recalcula layouts; não atende a inspeção real de overflow.
2. Passar uma dimensão de viewport temporária ao modelo compartilhado de canvas e renderizar novamente no tamanho pedido. Recalcula contêineres flex/grid existentes, conserva medidas lógicas e não altera a AST nem o arquivo. Escolhida.
3. Redimensionar a janela nativa durante a execução. O modo Executar atual é renderizado dentro do editor e não controla a janela do SO; isso exigiria trocar a arquitetura do executor.

## Decisões de implementação

- O tamanho selecionado é estado em memória por aba; `Original` usa as dimensões do documento.
- Presets iniciais: 320×240, 640×480, 800×600 e 1024×768 unidades lógicas, mais `Personalizado`.
- Dimensões personalizadas são inteiros positivos até 4096; valores inválidos não alteram o preview ativo.
- Editar e Executar recebem a mesma dimensão pelo modelo `CanvasModel`.
- Overflow é calculado a partir das caixas DOM renderizadas, em coordenadas CSS do documento, contra os limites internos da janela. A lista identifica o controle, sua posição/dimensão e permite selecioná-lo no designer.
- O aviso explica que coordenadas absolutas e âncoras não implementadas não se rearranjam automaticamente.

## Critérios de aceite

- Trocar preset não muda atributos ou estado dirty do `.design`.
- O tamanho exibido corresponde ao tamanho lógico solicitado tanto em Editar quanto em Executar.
- Contêineres flexíveis são recalculados pelo modelo de canvas; o preview não é uma imagem escalada.
- Overflow mostra cada controle afetado e selecioná-lo atualiza seleção/inspector.
- Dimensão personalizada, retorno a Original, zoom, troca de aba e layout dividido mantêm estado previsível.
- Os controles são acessíveis por teclado, e erros/tamanhos são anunciados.
