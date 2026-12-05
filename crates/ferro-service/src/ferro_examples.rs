//! Catálogo oficial de exemplos Ferro (`.fer`), sob licença do
//! projeto (`LGPL-3.0-only`), validado e executado automaticamente em testes.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct FerroExample {
    pub id: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub file_name: &'static str,
    pub description: &'static str,
    pub license: &'static str,
    pub source: &'static str,
}

const EXAMPLES: &[FerroExample] = &[
    FerroExample {
        id: "ferro-01-ola-variaveis",
        category: "Iniciante / Destaques / Fundamentos",
        title: "Olá e variáveis tipadas",
        file_name: "01-ola-variaveis.fer",
        description: "Escreve uma saudação e apresenta valores guardados em variáveis inteiras, reais, lógicas e de texto. Mostra a diferença entre declarar um valor que não muda e uma variável que pode receber novas atribuições.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/01-ola-variaveis.fer"),
    },
    FerroExample {
        id: "ferro-02-condicionais",
        category: "Iniciante / Destaques / Decisões",
        title: "Condicionais com se/senao",
        file_name: "02-condicionais.fer",
        description: "Compara valores e escolhe o que mostrar usando se e senao. Também combina condições com &&, mostrando como uma decisão pode depender de mais de uma regra.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/02-condicionais.fer"),
    },
    FerroExample {
        id: "ferro-03-lacos",
        category: "Intermediário / Destaques / Repetições",
        title: "Laço para com pare e continue",
        file_name: "03-lacos.fer",
        description: "Percorre uma sequência com para e altera o fluxo do laço em situações específicas. continue pula uma repetição, enquanto pare encerra o laço antes do fim da contagem.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/03-lacos.fer"),
    },
    FerroExample {
        id: "ferro-04-funcoes-recursao",
        category: "Avançado / Destaques / Funções",
        title: "Função recursiva (fatorial)",
        file_name: "04-funcoes-recursao.fer",
        description: "Calcula o fatorial separando o programa em funções com parâmetros e retornos tipados. A função chama a si mesma para reduzir o problema até chegar ao caso que encerra a recursão.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/04-funcoes-recursao.fer"),
    },
    FerroExample {
        id: "ferro-05-vetores",
        category: "Intermediário / Destaques / Coleções",
        title: "Vetores tipados e tamanho",
        file_name: "05-vetores.fer",
        description: "Armazena inteiros em um vetor, acessa posições pelo índice e consulta quantos elementos existem. Também mostra como um vetor pode ser recebido por uma função e processado sem alterar o original.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/05-vetores.fer"),
    },
    FerroExample {
        id: "ferro-06-registros-enums",
        category: "Avançado / Destaques / Tipos compostos",
        title: "Registros, enums e escolha exaustiva",
        file_name: "06-registros-enums.fer",
        description: "Representa dados relacionados com um registro e modela alternativas com um enum que carrega valores. escolha trata cada alternativa explicitamente, ajudando o compilador a apontar casos que ficaram de fora.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/06-registros-enums.fer"),
    },
    FerroExample {
        id: "ferro-07-entrada-tipada",
        category: "Iniciante / Destaques / Entrada e saída",
        title: "Entrada tipada com leia",
        file_name: "07-entrada-tipada.fer",
        description: "Pede um texto e um número ao usuário e lê cada valor com o tipo esperado. É um primeiro exemplo de entrada pelo console e de uso dos dados digitados no restante do programa.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/07-entrada-tipada.fer"),
    },
    FerroExample {
        id: "ferro-09-opcao-resultado",
        category: "Avançado / Destaques / Tratamento de erros",
        title: "Opcao, Resultado e operador ?",
        file_name: "09-opcao-resultado.fer",
        description: "Calcula um resultado que pode ser um valor válido ou uma mensagem de erro usando Resultado. O programa examina as alternativas e usa ? para devolver uma falha à função chamadora sem esconder o problema.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/09-opcao-resultado.fer"),
    },
    FerroExample {
        id: "ferro-10-vetores-dinamicos",
        category: "Intermediário / Destaques / Coleções",
        title: "Vetores dinâmicos e Texto.dividir",
        file_name: "10-vetores-dinamicos.fer",
        description: "Cria uma coleção que cresce durante a execução, adiciona e remove itens e consulta uma posição que pode não existir com Opcao. Também divide um texto em partes para alimentar o vetor.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/10-vetores-dinamicos.fer"),
    },
    FerroExample {
        id: "ferro-11-matematica-texto-tipos",
        category: "Avançado / Destaques / Bibliotecas padrão",
        title: "Matematica, Texto e Tipos com ?",
        file_name: "11-matematica-texto-tipos.fer",
        description: "Combina operações de matemática, limpeza e formatação de texto e conversão de texto para inteiro. Como a conversão pode falhar, ? propaga o erro em vez de continuar com um valor inválido.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/11-matematica-texto-tipos.fer"),
    },
    FerroExample {
        id: "ferro-12-util-calendario",
        category: "Intermediário / Destaques / Bibliotecas padrão",
        title: "Util e Calendario determinísticos",
        file_name: "12-util-calendario.fer",
        description: "Usa uma semente fixa para que os sorteios possam ser repetidos e consulta o calendário para verificar ano bissexto, dias do mês e nome do mês. É útil para estudar resultados previsíveis em programas que usam aleatoriedade.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/12-util-calendario.fer"),
    },
    FerroExample {
        id: "ferro-13-json-dados",
        category: "Avançado / Destaques / Bibliotecas padrão",
        title: "Manipulação imutável de JSON",
        file_name: "13-json-dados.fer",
        description: "Lê e atualiza campos de um objeto JSON, incluindo uma lista de inteiros, sem tratar o conteúdo como texto solto. Operações que podem falhar retornam Resultado e são propagadas com ?.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/13-json-dados.fer"),
    },
    FerroExample {
        id: "ferro-14-arquivos-notas",
        category: "Avançado / Destaques / Bibliotecas padrão",
        title: "Arquivos confinados ao workspace",
        file_name: "14-arquivos-notas.fer",
        description: "Cria um arquivo no espaço de trabalho, acrescenta conteúdo, lê as linhas e remove o arquivo ao final. Cada operação devolve Resultado, mostrando como tratar erros de entrada e saída sem acessar caminhos fora do projeto.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/14-arquivos-notas.fer"),
    },
    FerroExample {
        id: "ferro-15-contratos-generics",
        category: "Avançado / Destaques / Contratos e genéricos",
        title: "Uma função para formas diferentes",
        file_name: "15-contratos-generics.fer",
        description: "Retângulo e quadrado implementam o mesmo contrato Medivel. A função calcular aceita qualquer tipo que implemente o contrato e chama a operação da forma concreta recebida.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/15-contratos-generics.fer"),
    },
    FerroExample {
        id: "primeiros-passos-cartao-de-visita",
        category: "Iniciante / Primeiros passos",
        title: "Cartão de visita",
        file_name: "cartao_de_visita.fer",
        description: "Pergunta nome, profissão e cidade e monta um cartão de visita no console com as respostas. O exemplo combina leitura tipada, variáveis e interpolação de texto para transformar os dados em uma apresentação formatada.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/primeiros_passos/cartao_de_visita.fer"),
    },
    FerroExample {
        id: "primeiros-passos-conversor-de-temperatura",
        category: "Intermediário / Primeiros passos",
        title: "Conversor de temperatura",
        file_name: "conversor_de_temperatura.fer",
        description: "Recebe uma temperatura em Celsius e calcula os valores equivalentes em Fahrenheit e Kelvin. As conversões ficam em funções próprias e usam números reais e arredondamento para apresentar os resultados.",
        license: "LGPL-3.0-only",
        source: include_str!(
            "../assets/exemplos-ferro/primeiros_passos/conversor_de_temperatura.fer"
        ),
    },
    FerroExample {
        id: "primeiros-passos-troco-em-moedas",
        category: "Iniciante / Primeiros passos",
        title: "Troco em moedas",
        file_name: "troco_em_moedas.fer",
        description: "Decompõe um valor em reais nas quantidades de cada moeda usando divisão inteira e resto. A cada passo, o programa separa o maior valor possível e continua com o que sobrou.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/primeiros_passos/troco_em_moedas.fer"),
    },
    FerroExample {
        id: "decisoes-indice-de-massa-corporal",
        category: "Iniciante / Decisões",
        title: "Índice de massa corporal",
        file_name: "indice_de_massa_corporal.fer",
        description: "Lê peso e altura, calcula o índice de massa corporal e classifica o resultado em faixas. A cadeia se / senao se / senao demonstra como verificar várias condições em ordem.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/decisoes/indice_de_massa_corporal.fer"),
    },
    FerroExample {
        id: "decisoes-semana-de-aulas",
        category: "Intermediário / Decisões",
        title: "Semana de aulas",
        file_name: "semana_de_aulas.fer",
        description: "Valida o número de um dia da semana e usa esse valor para escolher uma matéria armazenada em um vetor de textos. O exemplo combina entrada do usuário, condições e acesso a coleções.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/decisoes/semana_de_aulas.fer"),
    },
    FerroExample {
        id: "decisoes-ano-bissexto",
        category: "Iniciante / Decisões",
        title: "Ano bissexto",
        file_name: "ano_bissexto.fer",
        description: "Decide se um ano é bissexto aplicando as regras de divisibilidade com && e ||. Em seguida, compara o cálculo com a função de calendário da biblioteca para conferir o resultado.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/decisoes/ano_bissexto.fer"),
    },
    FerroExample {
        id: "repeticoes-tabuada",
        category: "Iniciante / Repetições",
        title: "Tabuada",
        file_name: "tabuada.fer",
        description: "Lê um número e imprime sua tabuada percorrendo os multiplicadores com para. É um exercício curto para acompanhar uma contagem e atualizar um cálculo a cada repetição.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/repeticoes/tabuada.fer"),
    },
    FerroExample {
        id: "repeticoes-adivinhe-o-numero",
        category: "Intermediário / Repetições",
        title: "Adivinhe o número",
        file_name: "adivinhe_o_numero.fer",
        description: "Sorteia um número de 1 a 100 e continua pedindo palpites até o jogador acertar. O laço enquanto mantém a partida ativa, e as respostas indicam se o palpite ficou acima ou abaixo do alvo.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/repeticoes/adivinhe_o_numero.fer"),
    },
    FerroExample {
        id: "repeticoes-numeros-primos",
        category: "Avançado / Repetições",
        title: "Números primos",
        file_name: "numeros_primos.fer",
        description: "Percorre os números até um limite e verifica se cada um tem divisores além de 1 e dele mesmo. Laços aninhados e uma função lógica separam a busca dos divisores da impressão dos primos encontrados.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/repeticoes/numeros_primos.fer"),
    },
    FerroExample {
        id: "colecoes-boletim",
        category: "Intermediário / Coleções",
        title: "Boletim",
        file_name: "boletim.fer",
        description: "Guarda notas em um vetor que cresce conforme os valores são informados e calcula média, maior e menor nota. O exemplo mostra como percorrer uma coleção para produzir um resumo dos dados.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/colecoes/boletim.fer"),
    },
    FerroExample {
        id: "colecoes-frase-ao-contrario",
        category: "Intermediário / Coleções",
        title: "Frase ao contrário",
        file_name: "frase_ao_contrario.fer",
        description: "Divide uma frase em palavras e as percorre na ordem inversa para montar uma nova frase. O laço decrescente demonstra como controlar índices ao percorrer um vetor de trás para frente.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/colecoes/frase_ao_contrario.fer"),
    },
    FerroExample {
        id: "colecoes-jogo-da-velha",
        category: "Avançado / Coleções",
        title: "Jogo da velha",
        file_name: "jogo_da_velha.fer",
        description: "Implementa uma partida de jogo da velha para duas pessoas e guarda as casas do tabuleiro em um vetor linear. O programa atualiza as jogadas e verifica as combinações que definem o resultado da partida.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/colecoes/jogo_da_velha.fer"),
    },
    FerroExample {
        id: "funcoes-maximo-divisor-comum",
        category: "Avançado / Funções",
        title: "Máximo divisor comum",
        file_name: "maximo_divisor_comum.fer",
        description: "Encontra o máximo divisor comum pelo algoritmo de Euclides usando uma função recursiva. Depois usa o MDC para calcular o mínimo múltiplo comum, relacionando os dois problemas matemáticos.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/funcoes/maximo_divisor_comum.fer"),
    },
    FerroExample {
        id: "funcoes-torre-de-hanoi",
        category: "Avançado / Funções",
        title: "Torre de Hanói",
        file_name: "torre_de_hanoi.fer",
        description: "Gera os movimentos necessários para transferir discos entre as hastes da Torre de Hanói e conta cada passo. A recursão divide a tarefa em transferências menores até resolver o caso mais simples.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/funcoes/torre_de_hanoi.fer"),
    },
    FerroExample {
        id: "tipos-compostos-agenda-de-contatos",
        category: "Avançado / Tipos compostos",
        title: "Agenda de contatos",
        file_name: "agenda_de_contatos.fer",
        description: "Armazena contatos como registros dentro de um vetor e procura uma pessoa pelo nome. A busca devolve Opcao para representar com clareza quando encontrou um contato ou quando não há resultado.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/tipos_compostos/agenda_de_contatos.fer"),
    },
    FerroExample {
        id: "tipos-compostos-pedido-da-lanchonete",
        category: "Avançado / Tipos compostos",
        title: "Pedido da lanchonete",
        file_name: "pedido_da_lanchonete.fer",
        description: "Representa as etapas de um pedido com um enum que carrega os dados relevantes de cada estado. escolha processa cada alternativa de forma exaustiva, evitando estados sem tratamento.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/tipos_compostos/pedido_da_lanchonete.fer"),
    },
    FerroExample {
        id: "bibliotecas-palindromo",
        category: "Intermediário / Bibliotecas / Texto",
        title: "Palíndromo",
        file_name: "palindromo.fer",
        description: "Prepara uma frase com funções de texto e compara seus caracteres para verificar se ela pode ser lida nos dois sentidos. O exemplo pratica normalização de texto, acesso por posição e laços de comparação.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/palindromo.fer"),
    },
    FerroExample {
        id: "bibliotecas-geometria-plana",
        category: "Intermediário / Bibliotecas / Matemática",
        title: "Geometria plana",
        file_name: "geometria_plana.fer",
        description: "Calcula área e perímetro de um círculo e a hipotenusa de um triângulo retângulo. Usa PI, potência e raiz quadrada da biblioteca para reunir fórmulas geométricas em funções reutilizáveis.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/geometria_plana.fer"),
    },
    FerroExample {
        id: "bibliotecas-conversao-segura",
        category: "Avançado / Bibliotecas / Tipos",
        title: "Conversão segura",
        file_name: "conversao_segura.fer",
        description: "Tenta converter um texto digitado em inteiro e informa quando a entrada não representa um número válido. Resultado e ? mantêm explícito o caminho de sucesso e o tratamento da falha.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/conversao_segura.fer"),
    },
    FerroExample {
        id: "bibliotecas-calendario-do-mes",
        category: "Intermediário / Bibliotecas / Calendario",
        title: "Calendário do mês",
        file_name: "calendario_do_mes.fer",
        description: "Monta um calendário textual com o nome e a quantidade de dias de cada mês, levando em conta anos bissextos. As funções de Calendario evitam repetir as regras do calendário no programa.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/calendario_do_mes.fer"),
    },
    FerroExample {
        id: "bibliotecas-diario-de-bordo",
        category: "Avançado / Bibliotecas / Arquivos",
        title: "Diário de bordo",
        file_name: "diario_de_bordo.fer",
        description: "Acrescenta mensagens a um diário gravado no projeto e depois lê o arquivo linha por linha para exibir o histórico. O exemplo mostra persistência simples de dados e uso de operações que podem falhar.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/diario_de_bordo.fer"),
    },
    FerroExample {
        id: "bibliotecas-estoque-em-json",
        category: "Avançado / Bibliotecas / Json",
        title: "Estoque em JSON",
        file_name: "estoque_em_json.fer",
        description: "Lê os dados de um produto em JSON, atualiza sua quantidade e calcula o valor do estoque. As funções de consulta e atualização ajudam a trabalhar com campos sem desmontar o objeto inteiro.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/estoque_em_json.fer"),
    },
    FerroExample {
        id: "bibliotecas-lancamento-de-dados",
        category: "Intermediário / Bibliotecas / Util",
        title: "Lançamento de dados",
        file_name: "lancamento_de_dados.fer",
        description: "Simula 600 lançamentos de dois dados com uma semente fixa e conta quantas vezes cada soma aparece. O resultado vira um histograma, conectando repetição, aleatoriedade reproduzível e apresentação gráfica de dados.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/lancamento_de_dados.fer"),
    },
    FerroExample {
        id: "graficos-paisagem",
        category: "Iniciante / Gráficos",
        title: "Paisagem",
        file_name: "paisagem.fer",
        description: "Desenha uma paisagem combinando gradiente, formas geométricas, linhas e texto em uma janela gráfica. É um ponto de partida para explorar coordenadas e composição visual por código.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/paisagem.fer"),
    },
    FerroExample {
        id: "graficos-bola-saltitante",
        category: "Intermediário / Gráficos",
        title: "Bola saltitante",
        file_name: "bola_saltitante.fer",
        description: "Anima uma bola que sobe e cai com gravidade e permite um novo impulso ao pressionar ESPAÇO. O passo de tempo limitado ajuda a manter o movimento estável entre quadros.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/bola_saltitante.fer"),
    },
    FerroExample {
        id: "graficos-relogio-analogico",
        category: "Avançado / Gráficos",
        title: "Relógio analógico",
        file_name: "relogio_analogico.fer",
        description: "Lê a hora atual e posiciona os ponteiros de um relógio analógico na janela. Seno e cosseno convertem os ângulos em coordenadas para desenhar cada ponteiro.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/relogio_analogico.fer"),
    },
    FerroExample {
        id: "graficos-nave-nas-setas",
        category: "Intermediário / Gráficos / Teclado",
        title: "Nave nas setas",
        file_name: "nave_nas_setas.fer",
        description: "Controla uma nave com as setas e faz com que ela reapareça no lado oposto ao cruzar a borda. O exemplo reúne leitura de teclado, atualização de posição e desenho contínuo.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/nave_nas_setas.fer"),
    },
    FerroExample {
        id: "graficos-quadro-de-pintura",
        category: "Intermediário / Gráficos / Mouse",
        title: "Quadro de pintura",
        file_name: "quadro_de_pintura.fer",
        description: "Permite desenhar na tela arrastando o mouse, trocar a cor pelo teclado e apagar com o botão direito. O programa combina diferentes eventos de entrada com atualização do conteúdo gráfico.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/quadro_de_pintura.fer"),
    },
    FerroExample {
        id: "graficos-tocador-de-som",
        category: "Avançado / Gráficos / Sons",
        title: "Tocador de som",
        file_name: "tocador_de_som.fer",
        description: "Carrega e toca um arquivo de áudio do projeto, com controles para alterar o volume. Se o recurso não estiver presente, o exemplo informa como adicioná-lo à pasta esperada.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/tocador_de_som.fer"),
    },
];

pub fn ferro_examples() -> &'static [FerroExample] {
    EXAMPLES
}

pub fn find_ferro_example(id: &str) -> Option<&'static FerroExample> {
    EXAMPLES.iter().find(|example| example.id == id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use ferro_vm::{BufferIo, Vm, run};

    use super::*;

    #[test]
    fn catalog_has_only_original_ferro_examples() {
        let examples = ferro_examples();
        // 14 destaques e 29 exemplos por tema. Os jogos e as janelas são
        // projetos de exemplo (`ferro_projeto::project::EXAMPLE_PROJECTS`).
        assert_eq!(examples.len(), 14 + 29);
        assert!(
            examples
                .iter()
                .all(|example| !example.source.contains("UNIVALI")),
            "os exemplos são escritos para o Ferro"
        );
        assert!(
            examples
                .iter()
                .all(|example| example.file_name.ends_with(".fer"))
        );

        let ids = examples
            .iter()
            .map(|example| example.id)
            .collect::<HashSet<_>>();
        assert_eq!(
            ids.len(),
            examples.len(),
            "IDs do catálogo FERRO devem ser únicos"
        );
    }

    #[test]
    fn every_ferro_example_parses_formats_compiles_and_executes_with_expected_behavior() {
        let expected_console: &[(&str, &str, &str)] = &[
            (
                "ferro-01-ola-variaveis",
                "",
                "Olá, Ferro! Próximo ano: 2027",
            ),
            ("ferro-02-condicionais", "", "Aprovado"),
            ("ferro-03-lacos", "", "Soma=23"),
            ("ferro-04-funcoes-recursao", "", "5! = 120"),
            ("ferro-05-vetores", "", "Total=25 Qtd=3"),
            (
                "ferro-06-registros-enums",
                "",
                "Estudar Ferro: concluída (100%)",
            ),
            (
                "ferro-07-entrada-tipada",
                "Ada\n36\n",
                "Olá, Ada! Próxima idade: 37",
            ),
            (
                "ferro-09-opcao-resultado",
                "",
                "ok=10 | erro=divisão por zero",
            ),
            (
                "ferro-10-vetores-dinamicos",
                "",
                "removida=TESTAR primeira=LER restantes=2",
            ),
            ("ferro-11-matematica-texto-tipos", "", "PI=3.14 total=0042"),
            (
                "ferro-12-util-calendario",
                "",
                "Fevereiro/2024=29 bissexto=verdadeiro dado_valido=verdadeiro",
            ),
            ("ferro-13-json-dados", "", "Ferro soma=60"),
            (
                "ferro-14-arquivos-notas",
                "",
                "linhas=2 segunda=Testar Rust",
            ),
            ("ferro-15-contratos-generics", "", "20\n49\n"),
        ];

        // Exemplos por tema: entrada de teste e um trecho que a saída precisa ter.
        let themed: &[(&str, &str, &str)] = &[
            (
                "primeiros-passos-cartao-de-visita",
                "Ana\nProgramadora\nRecife\n",
                "  Recife",
            ),
            (
                "primeiros-passos-conversor-de-temperatura",
                "36.5\n",
                "97.7 °F = 309.65 K",
            ),
            (
                "primeiros-passos-troco-em-moedas",
                "287\n",
                "2 x 1 centavo(s)",
            ),
            (
                "decisoes-indice-de-massa-corporal",
                "70\n1.75\n",
                "IMC 22.9: peso adequado",
            ),
            (
                "decisoes-semana-de-aulas",
                "2\n",
                "Aula do dia: Programação",
            ),
            ("decisoes-ano-bissexto", "2024\n", "2024 é bissexto"),
            ("repeticoes-tabuada", "7\n", "7 x 10 = 70"),
            (
                "repeticoes-numeros-primos",
                "30\n",
                "10 primo(s) encontrados.",
            ),
            (
                "colecoes-boletim",
                "3\n8\n6.5\n9\n",
                "Média: 7.83 | maior: 9.0 | menor: 6.5",
            ),
            (
                "colecoes-frase-ao-contrario",
                "o ferro é forte\n",
                "forte é ferro o",
            ),
            ("colecoes-jogo-da-velha", "1\n4\n2\n5\n3\n", "X venceu!"),
            (
                "funcoes-maximo-divisor-comum",
                "84\n36\n",
                "MDC(84, 36) = 12",
            ),
            ("funcoes-torre-de-hanoi", "3\n", "Total: 7 movimento(s)."),
            (
                "tipos-compostos-agenda-de-contatos",
                "caio\n",
                "Caio: 3333-4444",
            ),
            (
                "tipos-compostos-pedido-da-lanchonete",
                "",
                "5. entregue para Rafa",
            ),
            (
                "bibliotecas-palindromo",
                "Socorram-me, subi no onibus em Marrocos\n",
                "É um palíndromo!",
            ),
            (
                "bibliotecas-geometria-plana",
                "2\n3\n4\n",
                "Hipotenusa: 5.0",
            ),
            ("bibliotecas-conversao-segura", "", "Soma dos válidos: 1049"),
            (
                "bibliotecas-calendario-do-mes",
                "2024\n",
                "Total do ano: 366 dias",
            ),
            (
                "bibliotecas-diario-de-bordo",
                "Primeiro dia\n",
                "1. Primeiro dia",
            ),
            (
                "bibliotecas-estoque-em-json",
                "",
                "Valor em estoque: R$ 312.5",
            ),
            ("bibliotecas-lancamento-de-dados", "", " 7 | "),
        ];

        let workspace =
            std::env::temp_dir().join(format!("ferro-examples-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace);
        std::fs::create_dir_all(&workspace).unwrap();

        for example in ferro_examples() {
            let program = ferro_frontend::lower(example.source)
                .unwrap_or_else(|err| panic!("exemplo {} falhou no lower: {err:?}", example.id));
            assert!(
                ferro_frontend::format(example.source).is_some(),
                "formatador recusou exemplo {}",
                example.id
            );
            let module = ferro_bytecode::compile_ferro(&program)
                .unwrap_or_else(|err| panic!("exemplo {} falhou no bytecode: {err:?}", example.id));

            if let Some((_, input, expected)) =
                expected_console.iter().find(|(id, _, _)| *id == example.id)
            {
                let mut io = BufferIo::new(input);
                if example.id == "ferro-14-arquivos-notas" {
                    Vm::new(&module, &mut io)
                        .with_ferro_workspace_dir(&workspace)
                        .run()
                        .unwrap_or_else(|err| {
                            panic!("exemplo {} falhou na VM: {err:?}", example.id)
                        });
                } else {
                    run(&module, &mut io).unwrap_or_else(|err| {
                        panic!("exemplo {} falhou na VM: {err:?}", example.id)
                    });
                }
                assert_eq!(io.output, *expected, "saída inesperada em {}", example.id);
            } else if let Some((_, input, must_contain)) =
                themed.iter().find(|(id, _, _)| *id == example.id)
            {
                let mut io = BufferIo::new(input);
                Vm::new(&module, &mut io)
                    .with_ferro_workspace_dir(&workspace)
                    .run()
                    .unwrap_or_else(|err| panic!("exemplo {} falhou na VM: {err:?}", example.id));
                assert!(
                    io.output.contains(must_contain),
                    "saída inesperada em {}: {:?}",
                    example.id,
                    io.output
                );
            }
        }
        let _ = std::fs::remove_dir_all(&workspace);
    }
}
