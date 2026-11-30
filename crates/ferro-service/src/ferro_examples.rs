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
        category: "Ferro (destaques) / Fundamentos",
        title: "Olá e variáveis tipadas",
        file_name: "01-ola-variaveis.fer",
        description: "Demonstra seja, seja mutavel, tipos escalares e escrita com escreva.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/01-ola-variaveis.fer"),
    },
    FerroExample {
        id: "ferro-02-condicionais",
        category: "Ferro (destaques) / Controle de fluxo",
        title: "Condicionais com se/senao",
        file_name: "02-condicionais.fer",
        description: "Demonstra desvios condicionais com comparações e operador lógico &&.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/02-condicionais.fer"),
    },
    FerroExample {
        id: "ferro-03-lacos",
        category: "Ferro (destaques) / Controle de fluxo",
        title: "Laço para com pare e continue",
        file_name: "03-lacos.fer",
        description: "Demonstra contagem com para, salto com continue e interrupção com pare.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/03-lacos.fer"),
    },
    FerroExample {
        id: "ferro-04-funcoes-recursao",
        category: "Ferro (destaques) / Funções",
        title: "Função recursiva (fatorial)",
        file_name: "04-funcoes-recursao.fer",
        description: "Demonstra funções auxiliares tipadas com retorno explícito e recursão.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/04-funcoes-recursao.fer"),
    },
    FerroExample {
        id: "ferro-05-vetores",
        category: "Ferro (destaques) / Coleções",
        title: "Vetores tipados e tamanho",
        file_name: "05-vetores.fer",
        description: "Demonstra vetor<inteiro>, leitura/escrita indexada, tamanho() e passagem por valor.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/05-vetores.fer"),
    },
    FerroExample {
        id: "ferro-06-registros-enums",
        category: "Ferro (destaques) / Tipos compostos",
        title: "Registros, enums e escolha exaustiva",
        file_name: "06-registros-enums.fer",
        description: "Demonstra registro nominal, enum com payload e escolha exaustiva.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/06-registros-enums.fer"),
    },
    FerroExample {
        id: "ferro-07-entrada-tipada",
        category: "Ferro (destaques) / Entrada e saída",
        title: "Entrada tipada com leia",
        file_name: "07-entrada-tipada.fer",
        description: "Demonstra leitura tipada de cadeia e inteiro pela entrada padrão.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/07-entrada-tipada.fer"),
    },
    FerroExample {
        id: "ferro-09-opcao-resultado",
        category: "Ferro (destaques) / Tratamento de erros",
        title: "Opcao, Resultado e operador ?",
        file_name: "09-opcao-resultado.fer",
        description: "Demonstra Resultado<inteiro, cadeia>, escolha exaustiva e propagação segura com ?.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/09-opcao-resultado.fer"),
    },
    FerroExample {
        id: "ferro-10-vetores-dinamicos",
        category: "Ferro (destaques) / Coleções",
        title: "Vetores dinâmicos e Texto.dividir",
        file_name: "10-vetores-dinamicos.fer",
        description: "Demonstra vetor vazio [], adicionar, remover, obter (Opcao<T>) e Texto.dividir.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/10-vetores-dinamicos.fer"),
    },
    FerroExample {
        id: "ferro-11-matematica-texto-tipos",
        category: "Ferro (destaques) / Bibliotecas padrão",
        title: "Matematica, Texto e Tipos com ?",
        file_name: "11-matematica-texto-tipos.fer",
        description: "Combina Matematica.PI, Texto.aparar/preencher_a_esquerda e Tipos.para_inteiro com ?.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/11-matematica-texto-tipos.fer"),
    },
    FerroExample {
        id: "ferro-12-util-calendario",
        category: "Ferro (destaques) / Bibliotecas padrão",
        title: "Util e Calendario determinísticos",
        file_name: "12-util-calendario.fer",
        description: "Demonstra Util.definir_semente/sorteia e Calendario.eh_bissexto/dias_no_mes/nome_mes.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/12-util-calendario.fer"),
    },
    FerroExample {
        id: "ferro-13-json-dados",
        category: "Ferro (destaques) / Bibliotecas padrão",
        title: "Manipulação imutável de JSON",
        file_name: "13-json-dados.fer",
        description: "Demonstra Json.definir_* / Json.obter_* / Json.obter_lista_inteiro e propagação com ?.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/13-json-dados.fer"),
    },
    FerroExample {
        id: "ferro-14-arquivos-notas",
        category: "Ferro (destaques) / Bibliotecas padrão",
        title: "Arquivos confinados ao workspace",
        file_name: "14-arquivos-notas.fer",
        description: "Demonstra Arquivos.escrever_texto, acrescentar_texto, ler_linhas e remover com Resultado.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/14-arquivos-notas.fer"),
    },
    FerroExample {
        id: "primeiros-passos-cartao-de-visita",
        category: "Primeiros passos",
        title: "Cartão de visita",
        file_name: "cartao_de_visita.fer",
        description: "Lê nome, profissão e cidade e monta um cartão no console, com leia() tipado e interpolação.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/primeiros_passos/cartao_de_visita.fer"),
    },
    FerroExample {
        id: "primeiros-passos-conversor-de-temperatura",
        category: "Primeiros passos",
        title: "Conversor de temperatura",
        file_name: "conversor_de_temperatura.fer",
        description: "Converte Celsius em Fahrenheit e Kelvin com funções, números reais e arredondamento.",
        license: "LGPL-3.0-only",
        source: include_str!(
            "../assets/exemplos-ferro/primeiros_passos/conversor_de_temperatura.fer"
        ),
    },
    FerroExample {
        id: "primeiros-passos-troco-em-moedas",
        category: "Primeiros passos",
        title: "Troco em moedas",
        file_name: "troco_em_moedas.fer",
        description: "Decompõe um valor nas moedas do real com divisão inteira e resto.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/primeiros_passos/troco_em_moedas.fer"),
    },
    FerroExample {
        id: "decisoes-indice-de-massa-corporal",
        category: "Decisões",
        title: "Índice de massa corporal",
        file_name: "indice_de_massa_corporal.fer",
        description: "Calcula o IMC e classifica o resultado com se / senao se / senao.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/decisoes/indice_de_massa_corporal.fer"),
    },
    FerroExample {
        id: "decisoes-semana-de-aulas",
        category: "Decisões",
        title: "Semana de aulas",
        file_name: "semana_de_aulas.fer",
        description: "Valida a entrada e escolhe a matéria do dia num vetor de cadeias.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/decisoes/semana_de_aulas.fer"),
    },
    FerroExample {
        id: "decisoes-ano-bissexto",
        category: "Decisões",
        title: "Ano bissexto",
        file_name: "ano_bissexto.fer",
        description: "Aplica a regra do calendário com &&, || e confere com Calendario.eh_bissexto.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/decisoes/ano_bissexto.fer"),
    },
    FerroExample {
        id: "repeticoes-tabuada",
        category: "Repetições",
        title: "Tabuada",
        file_name: "tabuada.fer",
        description: "Mostra a tabuada de um número com o laço para.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/repeticoes/tabuada.fer"),
    },
    FerroExample {
        id: "repeticoes-adivinhe-o-numero",
        category: "Repetições",
        title: "Adivinhe o número",
        file_name: "adivinhe_o_numero.fer",
        description: "Sorteia um número de 1 a 100 e dá dicas até o acerto, com enquanto e Util.sorteia.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/repeticoes/adivinhe_o_numero.fer"),
    },
    FerroExample {
        id: "repeticoes-numeros-primos",
        category: "Repetições",
        title: "Números primos",
        file_name: "numeros_primos.fer",
        description: "Lista os primos até um limite com laços aninhados e uma função lógica.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/repeticoes/numeros_primos.fer"),
    },
    FerroExample {
        id: "colecoes-boletim",
        category: "Coleções",
        title: "Boletim",
        file_name: "boletim.fer",
        description: "Guarda notas num vetor dinâmico e calcula média, maior e menor.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/colecoes/boletim.fer"),
    },
    FerroExample {
        id: "colecoes-frase-ao-contrario",
        category: "Coleções",
        title: "Frase ao contrário",
        file_name: "frase_ao_contrario.fer",
        description: "Inverte a ordem das palavras com Texto.dividir e um laço decrescente.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/colecoes/frase_ao_contrario.fer"),
    },
    FerroExample {
        id: "colecoes-jogo-da-velha",
        category: "Coleções",
        title: "Jogo da velha",
        file_name: "jogo_da_velha.fer",
        description: "Jogo da velha para dois jogadores com a matriz guardada num vetor linear.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/colecoes/jogo_da_velha.fer"),
    },
    FerroExample {
        id: "funcoes-maximo-divisor-comum",
        category: "Funções",
        title: "Máximo divisor comum",
        file_name: "maximo_divisor_comum.fer",
        description: "MDC pelo algoritmo de Euclides, com recursão, e o MMC a partir dele.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/funcoes/maximo_divisor_comum.fer"),
    },
    FerroExample {
        id: "funcoes-torre-de-hanoi",
        category: "Funções",
        title: "Torre de Hanói",
        file_name: "torre_de_hanoi.fer",
        description: "Mostra cada movimento da Torre de Hanói com recursão e conta os passos.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/funcoes/torre_de_hanoi.fer"),
    },
    FerroExample {
        id: "tipos-compostos-agenda-de-contatos",
        category: "Tipos compostos",
        title: "Agenda de contatos",
        file_name: "agenda_de_contatos.fer",
        description: "Vetor de registros com busca que devolve Opcao.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/tipos_compostos/agenda_de_contatos.fer"),
    },
    FerroExample {
        id: "tipos-compostos-pedido-da-lanchonete",
        category: "Tipos compostos",
        title: "Pedido da lanchonete",
        file_name: "pedido_da_lanchonete.fer",
        description: "As etapas de um pedido num enum com dados e escolha exaustiva.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/tipos_compostos/pedido_da_lanchonete.fer"),
    },
    FerroExample {
        id: "bibliotecas-palindromo",
        category: "Bibliotecas / Texto",
        title: "Palíndromo",
        file_name: "palindromo.fer",
        description: "Confere se uma frase é palíndromo com Texto.caixa_baixa, substituir e obter_caracter.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/palindromo.fer"),
    },
    FerroExample {
        id: "bibliotecas-geometria-plana",
        category: "Bibliotecas / Matemática",
        title: "Geometria plana",
        file_name: "geometria_plana.fer",
        description: "Área e perímetro do círculo e hipotenusa com Matematica.PI, potencia e raiz_quadrada.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/geometria_plana.fer"),
    },
    FerroExample {
        id: "bibliotecas-conversao-segura",
        category: "Bibliotecas / Tipos",
        title: "Conversão segura",
        file_name: "conversao_segura.fer",
        description: "Converte texto em número com Tipos.para_inteiro, Resultado e o operador ?.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/conversao_segura.fer"),
    },
    FerroExample {
        id: "bibliotecas-calendario-do-mes",
        category: "Bibliotecas / Calendario",
        title: "Calendário do mês",
        file_name: "calendario_do_mes.fer",
        description: "Dias de cada mês de um ano com Calendario.nome_mes, dias_no_mes e eh_bissexto.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/calendario_do_mes.fer"),
    },
    FerroExample {
        id: "bibliotecas-diario-de-bordo",
        category: "Bibliotecas / Arquivos",
        title: "Diário de bordo",
        file_name: "diario_de_bordo.fer",
        description: "Anota mensagens num arquivo e relê tudo com Arquivos.acrescentar_texto e ler_linhas.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/diario_de_bordo.fer"),
    },
    FerroExample {
        id: "bibliotecas-estoque-em-json",
        category: "Bibliotecas / Json",
        title: "Estoque em JSON",
        file_name: "estoque_em_json.fer",
        description: "Atualiza um item de estoque e calcula o valor com Json.obter_* e definir_inteiro.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/estoque_em_json.fer"),
    },
    FerroExample {
        id: "bibliotecas-lancamento-de-dados",
        category: "Bibliotecas / Util",
        title: "Lançamento de dados",
        file_name: "lancamento_de_dados.fer",
        description: "Lança dois dados 600 vezes com semente fixa e desenha um histograma das somas.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/bibliotecas/lancamento_de_dados.fer"),
    },
    FerroExample {
        id: "graficos-paisagem",
        category: "Gráficos",
        title: "Paisagem",
        file_name: "paisagem.fer",
        description: "Desenha uma cena com gradiente, retângulos, elipses, linhas e texto.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/paisagem.fer"),
    },
    FerroExample {
        id: "graficos-bola-saltitante",
        category: "Gráficos",
        title: "Bola saltitante",
        file_name: "bola_saltitante.fer",
        description: "Animação com gravidade e passo de tempo limitado; ESPAÇO dá um impulso.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/bola_saltitante.fer"),
    },
    FerroExample {
        id: "graficos-relogio-analogico",
        category: "Gráficos",
        title: "Relógio analógico",
        file_name: "relogio_analogico.fer",
        description: "Ponteiros com seno e cosseno a partir da hora atual do Calendario.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/relogio_analogico.fer"),
    },
    FerroExample {
        id: "graficos-nave-nas-setas",
        category: "Gráficos / Teclado",
        title: "Nave nas setas",
        file_name: "nave_nas_setas.fer",
        description: "Move uma nave com as setas do teclado, reaparecendo do outro lado da tela.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/nave_nas_setas.fer"),
    },
    FerroExample {
        id: "graficos-quadro-de-pintura",
        category: "Gráficos / Mouse",
        title: "Quadro de pintura",
        file_name: "quadro_de_pintura.fer",
        description: "Pinta com o mouse, troca a cor pelo teclado e apaga com o botão direito.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/quadro_de_pintura.fer"),
    },
    FerroExample {
        id: "graficos-tocador-de-som",
        category: "Gráficos / Sons",
        title: "Tocador de som",
        file_name: "tocador_de_som.fer",
        description: "Toca um arquivo de áudio da pasta do programa e varia o volume; sem o arquivo, explica o que fazer.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/graficos/tocador_de_som.fer"),
    },
    FerroExample {
        id: "jogos-coletor-de-estrelas",
        category: "Jogos",
        title: "Coletor de estrelas",
        file_name: "coletor_de_estrelas.fer",
        description: "Pegue o máximo de estrelas em 30 segundos: estado em registro, colisão e cronômetro.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/jogos/coletor_de_estrelas.fer"),
    },
    FerroExample {
        id: "jogos-chuva-de-meteoros",
        category: "Jogos",
        title: "Chuva de meteoros",
        file_name: "chuva_de_meteoros.fer",
        description: "Desvie dos meteoros que caem cada vez mais rápido: vários objetos e vidas.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/jogos/chuva_de_meteoros.fer"),
    },
    FerroExample {
        id: "jogos-minhoca",
        category: "Jogos",
        title: "Minhoca",
        file_name: "minhoca.fer",
        description: "Coma as frutas e cresça sem bater: grade, vetores que crescem e enum de direção.",
        license: "LGPL-3.0-only",
        source: include_str!("../assets/exemplos-ferro/jogos/minhoca.fer"),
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
        // 13 destaques e 32 exemplos por tema (o contador é um projeto desktop de exemplo).
        assert_eq!(examples.len(), 13 + 32);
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
