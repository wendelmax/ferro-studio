# Pesquisa: animação por quadros em jogos Ferro

Issue: [#594](https://github.com/wendelmax/ferro-studio/issues/594)

## Resultado

O projeto já executa GIFs animados na VM e na exportação Cargo/Macroquad. Também oferece operações de seleção manual de quadro nesses dois runtimes. A autoria, porém, permanece no código; não há clipe de animação ou timeline ligado a `.cena`. A exportação WebAssembly manda o caminho da imagem para o renderer e não decodifica nem identifica quadros. Portanto, GIFs não têm paridade entre os três destinos.

O protótipo nesta PR testa uma sequência importada temporariamente dentro do editor de cena. Cada quadro recebe uma duração editável, há repetição, play/pause, anterior/próximo e reinício. Nada é salvo. O modelo rejeita mais de 120 imagens ou mais de 16 milhões de pixels RGBA acumulados (64 MiB de pixels decodificados); as imagens importadas são liberadas ao fechar o diálogo.

## Implementação existente

### VM (`crates/ferro-vm/src/stdlib/graficos.rs`)

- `carregar_imagem` reconhece GIF e decodifica os quadros compostos com `image::AnimationDecoder` em `RgbaImage`.
- Cada imagem tem `frames`, índice atual, delay em centésimos de segundo e horário da última troca. `MAX_IMAGES = 128` limita handles, mas **não limita quadros nem pixels por arquivo**.
- `desenhar_imagem` e `desenhar_porcao_imagem` avançam uma imagem GIF automaticamente conforme o delay atual. Uma imagem PNG/JPEG segue como quadro único.
- `proximo_frame_gif`, `definir_quadro_gif`, `obter_quadro_gif`, `obter_intervalo_gif`, `obter_numero_quadros_gif` e `obter_numero_quadro_atual_gif` expõem controle e inspeção explícitos.
- Transformar/redimensionar uma imagem GIF materializa cópias de todos os quadros; obter um quadro também cria uma imagem ainda.
- O protocolo gráfico envia quadros RGBA ao host por UID e mantém cache de quadros já enviados. Isso torna o custo aproximadamente proporcional ao total de pixels dos quadros que forem usados.

### Exportação Cargo/Rust (`crates/ferro-rust/src/codegen/jogo_runtime.rs`)

- O runtime Macroquad duplica a decodificação de GIF, os delays e as operações de seleção de quadro da VM.
- A animação automática consulta relógio monotônico dentro de `draw_image`, separada de `atualizar(jogo, delta)`.
- O teste de geração em `crates/ferro-rust/tests/game_export.rs` confirma que as funções de GIF geram chamadas para o runtime, mas não executa uma fixture animada e não cobre igualdade de quadros/duração com a VM.

### Exportação WebAssembly (`crates/ferro-wasm/src/jogo.rs`)

- `StartPayload.images` contém apenas largura/altura; `LoadedImage` mantém caminho e dimensões, e a operação `image` de desenho contém o caminho.
- `desenhar_quadro_atual_gif` é tratado como alias de `desenhar_imagem`, então um arquivo GIF pode ser desenhado como recurso, mas o estado retornado não tem índice nem duração do quadro.
- `proximo_frame_gif`, `definir_quadro_gif` e consultas de quadro não estão implementados no host Web e retornam “função não suportada”.
- O teste `web_export_emite_gif_como_caminho_sem_metadados_de_quadro` registra essa fronteira: mesmo após avanço de tempo no ciclo, o comando só identifica o caminho e não inclui quadro ou duração.
- Não há bytes de imagem no protocolo de partida para que o módulo WASM decodifique uma sequência. A experiência final Web exigirá incorporar os dados e compartilhar o decoder/contrato ou entregar os quadros já decodificados.

## Playback, pausa e reinício observados

- O ciclo estruturado de jogo já entrega `delta` em segundos para `atualizar`; estado `frame` + acumulador pode avançar deterministamente, sem relógio global.
- Play significa acumular `delta`; pausa deve preservar quadro e acumulador; reinício deve recriar o estado inicial. Loop reinicia no quadro zero e parada não loopada mantém o último quadro.
- O GIF automático atual usa relógio interno de parede. Pausa do depurador da VM é excluída pelo relógio do runtime, mas uma pausa lógica do jogo não controla diretamente a animação se ela continua sendo desenhada. No runtime Cargo, o relógio de GIF é monotônico independente do estado do jogo.
- Ao reiniciar um jogo, carregar de novo uma animação pode reter o handle anterior até liberar a imagem ou terminar a sessão. Uma API futura precisa definir propriedade/vida útil dos assets para não acumular memória em reinícios repetidos.

## Alternativas

| Opção | Vantagens | Custos / limites |
|---|---|---|
| GIF existente | Sem metadados extras; fácil importar; decoder VM/Cargo já existe. | Tempo/loop embutidos, inspeção limitada, no Web é estático, pausa/controle ligado a relógio de parede. |
| Spritesheet + grade | Uma textura; reutiliza `desenhar_porcao_imagem`; bom para imagens simples e Web. | Só grade regular sem metadado; tempos diferentes por quadro e recortes irregulares precisam de outra descrição. |
| Sequência de imagens selecionada no protótipo | Duração por quadro explícita; simples de compreender; reprodução independente do formato de projeto. | Muitos arquivos e handles; seleção visual ainda não tem mapeamento para runtime persistente. |
| Recurso `.anim` explícito | Pode declarar quadros, tempos, loop e origem em todos os destinos; separa asset e lógica. | Introduz formato público, regras de dependência, migração, API e empacotamento antes de validar a UX. |

## Recomendação

Não consolidar GIF como contrato de animação de jogo e não gravar dados do protótipo em `.cena`. A próxima issue de implementação deve definir um valor de animação explícito, dirigido pelo `delta` e controlado pelo estado do programa. Esse contrato pode primeiro aceitar uma sequência de imagens ou spritesheet com recortes e duração por quadro; um manifesto `.anim` só deve ser criado se ficar provado que editar timelines precisa ser reutilizável fora do código.

Requisitos propostos para essa futura issue:

1. Uma API comum atualiza e desenha um quadro por `delta`, com loop, parada, pausa e reinício determinísticos.
2. VM e Macroquad compartilham a semântica e os testes de transição. Web recebe recursos incorporados e o mesmo índice/duração, sem depender de GIF nativo do browser.
3. Orçamento inicial explícito: até 120 quadros e 16 milhões de pixels RGBA por clipe; erros são amigáveis e ocorrem antes de guardar/upload de todos os quadros sempre que possível.
4. Assets ficam carregados uma vez e têm ciclo de vida bem definido quando um jogo reinicia.
5. `.cena` continua a descrever objetos estáticos até o código estabelecer uma associação de entidade confiável.

## Como experimentar o protótipo

1. Abra um projeto de jogo e uma cena `.cena`.
2. Use **Prévia de animação…** na barra de execução do jogo.
3. Escolha duas ou mais imagens com nomes ordenáveis (`andar_01.png`, `andar_02.png`…), ajuste os tempos e alterne a repetição.
4. Use Reproduzir/Pausar, Quadro anterior/Próximo quadro ou Reiniciar. Fechar o diálogo libera os arquivos escolhidos; a cena permanece igual.

O protótipo é um estudo de seleção/timeline e não adiciona a animação ao jogo. O caminho de execução em jogo já validado para uma animação simples é GIF no executor padrão/Cargo; o Web permanece estático. A futura implementação deve resolver esta diferença explicitamente.
