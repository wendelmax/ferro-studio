# Investigação #597: inspeção visual durante depuração de jogos

**Data:** 2026-12-09  
**Decisão:** não desenhar overlay nem associar objetos da cena a pixels por inferência. Manter o inspetor de variáveis como fonte confiável do estado Ferro; propor uma API explícita de identificação de desenho antes de implementar inspeção visual.

## Resumo

O Ferro já preserva dois tipos de informação úteis ao depurar um jogo:

1. A VM pode pausar em uma instrução Ferro e mostrar registros locais, incluindo campos copiados de um objeto `.cena` e campos que o programa alterou.
2. A janela do jogo mantém e exibe o último quadro gráfico recebido.

Essas informações não descrevem necessariamente o mesmo instante. O protocolo gráfico recebe comandos imediatos (`retângulo`, `imagem`, `texto` etc.) sem nome de objeto, span de origem ou identidade de entidade. O `.cena` fornece valores constantes para o código, mas não cria uma entidade viva ligada às operações desenhadas. Por isso, as coordenadas do `.cena`, o valor atual de uma variável e uma forma visível não podem ser tratados como o mesmo objeto.

O protótipo reproduzível desta investigação é um fluxo de estado: copiar `Fase1.jogador` para uma variável mutável, alterar sua posição, pausar e mostrar os campos da variável na tabela acessível existente. O teste `depurador_inspeciona_registro_copiado_de_objeto_da_cena` em `crates/ferro-service/tests/programa_run.rs` comprova o estado e a pausa. Ele não tenta afirmar que um dos comandos do quadro pertence ao jogador.

## Fluxo atual e limites

### Da cena para a VM

- `ferro-tela::scene::SceneObject` guarda nome, tipo, posição, dimensão, rotação, opacidade, camada, visibilidade e propriedades declaradas.
- O carregador do projeto reúne arquivos `.cena` em `Programa.scenes`.
- `programa::analysis::project_namespaces` converte cada objeto fora de uma lista em constante nominal tipada. As listas se tornam registros de vetores.
- O parser de expressões expande `Fase1.jogador` como um `RecordLiteral` na HIR. O nome da constante é usado para resolver a expressão; não se torna uma entidade runtime com ID estável.
- Se o código fizer `seja mutavel jogador = Fase1.jogador`, esse registro local passa a existir na VM e pode divergir da constante estática da cena.

### Da VM para o inspetor

- Em uma pausa, `Vm::debug_info` captura variáveis globais e locais visíveis.
- `debug_nominal_value` percorre recursivamente os campos de registros; vetores e matrizes são limitados a 100 itens.
- `DebugVarInfo` entrega nome, tipo, valor textual e escopo. Não entrega ID do objeto da cena, ID da operação gráfica, associação a um pixel ou número do último quadro mostrado.
- A UI apresenta os valores em tabela HTML (`Nome`, `Tipo`, `Valor`, `Escopo`) e a pilha em uma lista de botões que pode ser navegada por teclado.

### Da VM para a janela

- `Graficos.renderizar()` serializa as operações acumuladas em bytes e chama `Host::graphics_present`.
- Cada operação contém opcode e argumentos gráficos. Retângulos contêm coordenadas e dimensões; imagens usam UID de recurso. Nenhuma operação contém ID semântico de objeto ou span Ferro.
- O executor recebe `Frame(Vec<u8>)`, ingere cada mensagem e substitui a lista de comandos que será desenhada. Enquanto a VM está pausada, a janela pode continuar mostrando esse último quadro.
- `PausedInfo` retém span, pilha, variáveis e o mapeamento da instrução pausada para HIR/bytecode. Esse mapeamento não é anexado aos bytes de desenho.

### Execução aberta em `.cena`

Uma cena de um jogo pode iniciar pela VM e ser pausada no início ou avançada pela depuração. Porém, o `.cena` não contém instruções executáveis para receber breakpoints: o carregador usa o buffer da cena para reconstruir constantes e `PreparedPrograma.edited` continua sem uma fonte Ferro editada. Os breakpoints úteis pertencem ao código `.fer` que atualiza ou desenha o jogo.

## Protótipo reproduzível: `Fase1.jogador`

O teste de integração adiciona um projeto mínimo:

```xml
<Cena Nome="Fase1" Largura="320" Altura="200" Formato="1">
  <Objeto Nome="jogador" Tipo="Retangulo" X="20" Y="30" Largura="40" Altura="50">
    <Propriedade Nome="vidas" Tipo="inteiro" Valor="3" />
  </Objeto>
</Cena>
```

```ferro
funcao inicio() {
    seja mutavel jogador = Fase1.jogador;
    jogador.x = jogador.x + 10.0;
    escreva(jogador.x); // breakpoint nesta linha
}
```

No ponto de parada antes da linha 4, a VM informa `jogador.x = 30.0`, `jogador.y = 30.0`, largura `40.0`, altura `50.0` e `jogador.vidas = 3`. A mesma tabela mostra o registro local `jogador` e seu tipo nominal. Isso comprova a relação entre a constante da cena, a cópia mutável e o estado no ponto de pausa.

O protótipo **não** diz que a forma atualmente visível tem posição 30, nem que mede 40×50. O comando `renderizar()` pode ainda não ter sido chamado depois da alteração; e o código pode desenhar o jogador como várias formas, deslocar coordenadas, transformar imagens, ocultar partes ou calcular limites diferentes. No exemplo Coletor, `Jogo.x/y` inicializa a partir de `Fase1.jogador.x/y`, é atualizado em `atualizar`, e `Visual.desenhar_nave` desenha diversas peças ao redor desse estado. A largura/altura da cena também participa do cálculo de colisão, não da identidade dos pixels desenhados.

| Relação observada | Exata hoje? | Evidência |
|---|---:|---|
| Valor inicial de `Fase1.jogador` → registro criado pelo parser | Sim | Constante nominal vira `RecordLiteral` tipado. |
| Estado local `jogador` → campos mostrados ao pausar | Sim | Teste de integração lê posição, dimensão e propriedade. |
| Linha/expressão pausada → instrução HIR/bytecode | Sim, quando há mapeamento | `PausedInfo.mapping` e span da fonte. |
| `jogador` → um comando de desenho específico | Não | O frame não carrega ID de objeto nem span de origem. |
| Valores da pausa → pixels do último quadro mostrado | Não necessariamente | A execução pode pausar entre `atualizar` e `desenhar`/`renderizar`. |
| Bounds da cena → limites da arte visível | Não | Desenho pode compor várias primitivas, aplicar offsets, rotação, visibilidade ou escala. |

## Alternativas avaliadas

### A. Overlay inferido por coordenadas, dimensões ou imagem

**Rejeitada.** Valores iguais ou próximos não demonstram identidade. Dois objetos podem ocupar as mesmas coordenadas; um objeto pode gerar muitas primitivas; transformações e offsets alteram os limites; o frame pode estar defasado em relação à pausa. O overlay daria aparência de certeza a uma associação que o runtime não registrou.

### B. Painel de estado, sem alegação de identidade visual

**Disponível hoje e seguro.** O inspetor já mostra a cópia mutável local e seus campos quando a execução pausa. A navegação para o frame de código mostra onde esses valores estavam em uso. Esta opção pode ser melhorada futuramente com filtros ou agrupamento sem alterar o protocolo gráfico, mas não seleciona uma forma na janela.

### C. Marcadores explícitos de desenho e quadros correlacionados

**Recomendação para uma issue de implementação futura.** O código precisa declarar a identidade semântica que deseja expor, por exemplo, marcando as operações que compõem `Fase1.jogador` ou a entidade `jogo.jogador`. O runtime só deve desenhar o contorno/seleção quando receber esse marcador no comando; não deve buscar correspondência geométrica.

Um contrato mínimo precisa definir:

1. ID estável de objeto/entidade e nome exibível, distinto da geometria.
2. Delimitação explícita da operação ou grupo de operações desenhadas por esse ID.
3. `frameId` monotônico e o quadro efetivamente aceito pelo renderer.
4. Estado do depurador etiquetado com o último quadro exibido, indicando quando a pausa ocorreu depois do update e antes do próximo draw.
5. Um modo sem marcadores que não aloque nem serialize metadados gráficos adicionais.
6. Como seleção acessível por teclado liga uma linha/ID a uma ação de navegação no código sem depender apenas de clique ou cor.

## Backends, exportação e acessibilidade

- **VM/IDE:** é o primeiro alvo possível. Há spans, pausas, eventos e um host gráfico que podem carregar metadados de depuração. A janela e a sessão de pausa ainda precisam compartilhar um identificador de quadro para evitar misturar instantes.
- **Rust/Cargo:** o runtime gerado tem seu próprio enum de comandos e canal de quadros, não usa o protocolo binário VM. Não tem debugger conectado na IDE. Overlay só deve ser prometido se houver protocolo e mapeamento de fonte equivalentes; caso contrário, declare explicitamente o recurso como exclusivo da sessão VM.
- **Web:** o runner WASM e o runtime gerado também mantêm caminho de desenho próprio. Reusar o ID sem definir versão do protocolo e política de debug produziria comportamento diferente no export Web. A primeira implementação pode excluir Web/Rust enquanto os jogos exportados não tiverem depurador, desde que a limitação seja apresentada.
- **Acessibilidade:** usar uma lista/tabela nativa de objetos marcados, com nome, estado e ações de teclado/leitor de tela. Um overlay canvas/shape deve ser apenas apoio visual; não pode ser a única forma de identificar ou selecionar. A interface deve diferenciar “estado atual da VM” e “quadro exibido” quando os IDs de quadro forem diferentes.

## Desempenho e memória

Este protótipo só acrescenta um teste e documentação; o caminho normal de desenho não recebe campos, buscas ou alocações novas. O snapshot de variáveis do debugger só é produzido em uma pausa. Isso significa zero custo adicional desta investigação quando a depuração está desligada; não é uma medição do custo geral já existente do debugger.

Para a futura opção C, não serializar rótulos ou spans em cada chamada gráfica quando debug estiver inativo. A extensão deve ser condicionada ao modo de depuração e validada com um benchmark de muitas operações por quadro. Um orçamento também deve limitar quantos objetos marcados e quantos comandos por objeto entram no inspector.

## Recomendação e próximos critérios

Encerrar a investigação sem overlay automático. O painel de estado existente comprova nomes e valores das variáveis Ferro, e o teste novo protege a inspeção de um registro originado da cena. Abrir uma issue de implementação separada apenas depois de definir o marcador explícito, o ID do último quadro apresentado, o tratamento de pausa entre update/draw e a paridade desejada de VM, Rust e Web.

Essa decisão evita representar o `.cena` como motor de entidades quando hoje ele fornece valores tipados ao programa. Uma implementação posterior continua viável, mas deve ligar a janela aos comandos gráficos que o código explicitamente identifica.
