import type { LearningMode } from "./learning-mode.ts";

export interface LearningExample {
  code: string;
  caption: string;
  provenance: "editorial";
}

export interface LearningConcept {
  id: string;
  title: string;
  definition: string;
  whatChanged: string;
  whyItMatters: string;
  practice: string;
  practiceFerroExerciseId?: string;
  ferroExample: LearningExample;
  provenance: "manual-selection";
}

const example = (code: string, caption: string): LearningExample => ({
  code,
  caption,
  provenance: "editorial",
});

const fundamentals: LearningConcept[] = [
  {
    id: "variables",
    title: "Variáveis",
    definition:
      "Uma variável associa um nome a um valor que o programa pode consultar. O tipo indica quais valores cabem nela.",
    whatChanged: "Você dá um nome ao valor e pode consultar esse nome em outras instruções.",
    whyItMatters:
      "Nomes claros ajudam a acompanhar os dados e a entender o que o algoritmo está fazendo.",
    practice:
      "Leia o nome de uma pessoa em uma variável cadeia e escreva a saudação com esse nome na tela.",
    practiceFerroExerciseId: "ferro-12-saudacao-cadeia",
    ferroExample: example("seja idade = 16;\nescreva(idade);", "Exemplo Ferro (.fer)"),
    provenance: "manual-selection",
  },
  {
    id: "conditionals",
    title: "Decisões",
    definition:
      "Uma condição escolhe qual bloco executar. O bloco senao é opcional e roda quando a condição é falsa.",
    whatChanged:
      "O fluxo deixa de ser apenas sequencial: uma condição escolhe qual caminho será executado.",
    whyItMatters:
      "Decisões permitem que o mesmo programa responda de formas diferentes conforme os dados.",
    practice: "Leia um número inteiro e escreva verdadeiro se for par ou falso se for ímpar.",
    practiceFerroExerciseId: "ferro-11-par-ou-impar",
    ferroExample: example(
      'se (idade >= 18) {\n    escreva("Maior de idade");\n} senao {\n    escreva("Menor de idade");\n}',
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
  {
    id: "loops",
    title: "Repetições",
    definition:
      "Uma repetição executa um bloco várias vezes. No enquanto e no para, a condição é verificada antes de cada passagem.",
    whatChanged: "Um bloco pode voltar a executar enquanto uma condição continuar verdadeira.",
    whyItMatters:
      "Repetições evitam copiar instruções e tornam simples percorrer sequências de dados.",
    practice: "Leia um inteiro N e some todos os números de 1 até N usando um laço.",
    practiceFerroExerciseId: "ferro-03-soma-ate-n",
    ferroExample: example(
      "seja mutavel contador = 0;\nenquanto (contador < 3) {\n    escreva(contador);\n    contador += 1;\n}",
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
];

const bridgeConcepts: LearningConcept[] = [
  {
    id: "mutability",
    title: "Mutabilidade",
    definition:
      "Uma variável guarda um valor. No Ferro, ela não pode ser alterada depois de criada, a menos que seja declarada como mutável.",
    whatChanged:
      "Use `seja` para um valor que não muda ou `seja mutavel` quando precisar atualizá-lo.",
    whyItMatters:
      "Tornar mudanças explícitas ajuda a localizar efeitos no código e deixa mais estados protegidos contra alterações acidentais.",
    practice:
      "Declare `tentativas` como mutável e incremente seu valor com `+= 1`. Depois remova `mutavel` e observe o diagnóstico do Ferro.",
    ferroExample: example("seja mutavel tentativas = 0;\ntentativas += 1;", "Exemplo Ferro (.fer)"),
    provenance: "manual-selection",
  },
  {
    id: "ownership",
    title: "Cadeias como valores",
    definition:
      "Uma cadeia representa um texto. Ao atribuí-la a outra variável, o Ferro mantém os dois nomes disponíveis para uso.",
    whatChanged:
      "Atribuir uma cadeia cria uma cópia de valor: a variável original continua disponível depois da atribuição.",
    whyItMatters:
      "Esse comportamento permite reutilizar valores com clareza, sem transferir a disponibilidade de uma variável para outra.",
    practice:
      "Atribua a cadeia `origem` a `copia` e escreva os dois nomes para observar que ambos continuam disponíveis.",
    practiceFerroExerciseId: "ferro-16-copiar-cadeia",
    ferroExample: example(
      'seja origem = "Olá";\nseja copia = origem;\nescreva(origem, " | ", copia);',
      "Exemplo Ferro (.fer): os dois nomes continuam disponíveis",
    ),
    provenance: "manual-selection",
  },
  {
    id: "borrowing",
    title: "Parâmetros de texto",
    definition:
      "Uma função pode receber informações por parâmetro e usá-las para produzir um resultado.",
    whatChanged:
      "A função `tamanho` recebe uma cadeia e escreve seu comprimento sem alterar o texto recebido.",
    whyItMatters:
      "Parâmetros deixam explícito quais informações uma função precisa para realizar sua tarefa.",
    practice: "Em `.fer`, crie uma função que receba uma cadeia e escreva seu tamanho.",
    ferroExample: example(
      "funcao mostrarTamanho(texto: cadeia) {\n    escreva(tamanho(texto));\n}",
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
  {
    id: "functions",
    title: "Funções tipadas",
    definition:
      "Funções declaram os tipos de cada parâmetro e do valor que devolvem, para que o Ferro verifique se as chamadas são compatíveis.",
    whatChanged:
      "Em vez de depender de variáveis globais, a função recebe entradas tipadas e devolve um valor explícito.",
    whyItMatters:
      "Assinaturas explícitas documentam o contrato da função e permitem ao compilador detectar argumentos incompatíveis antes da execução.",
    practice: "Implemente o fatorial em `.fer` usando uma função com parâmetros e retorno tipados.",
    practiceFerroExerciseId: "ferro-04-funcao-fatorial",
    ferroExample: example(
      "funcao dobro(valor: inteiro) -> inteiro {\n    retorne valor * 2;\n}",
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
  {
    id: "option-result",
    title: "Opcao<T>, Resultado<T, E> e escolha",
    definition:
      "Ferro representa valores que podem estar ausentes com `Opcao<T>` e resultados que podem falhar com `Resultado<T, E>`.",
    whatChanged:
      "Em vez de retornar valores mágicos como `-1` ou lançar exceções ocultas, o tipo de retorno exige tratar sucesso e falha explicitamente.",
    whyItMatters:
      "Tratar cada caso em `escolha` ajuda o programa a responder corretamente quando um valor está ausente ou uma operação falha.",
    practice:
      "Escreva uma função `dividir(a: inteiro, b: inteiro) -> Resultado<inteiro, cadeia>` em `.fer` e trate `Resultado::Ok` e `Resultado::Erro` com `escolha`.",
    practiceFerroExerciseId: "ferro-05-divisao-segura",
    ferroExample: example(
      'escolha obter(notas, 0) {\n    caso Opcao::Algum(n) => { escreva(n); }\n    caso Opcao::Nenhum => { escreva("vazio"); }\n}',
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
  {
    id: "collections",
    title: "Vetores dinâmicos",
    definition:
      "Um `vetor<T>` armazena uma sequência de valores do mesmo tipo que pode crescer conforme o programa adiciona itens.",
    whatChanged:
      "Em vez de tamanhos fixos rígidos, a coleção cresce com `adicionar` (`push`) e acessa índices com retorno `Opcao<T>`.",
    whyItMatters:
      "Acesso verificado e tipagem homogênea previnem leituras fora dos limites e tornam previsível o uso de memória.",
    practice:
      "Filtre os números positivos lidos para um `vetor<inteiro>` e escreva quantos valores foram guardados.",
    practiceFerroExerciseId: "ferro-06-filtrar-positivos",
    ferroExample: example(
      "seja mutavel itens: vetor<inteiro> = [];\nadicionar(itens, 10);\nescreva(tamanho(itens));",
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
  {
    id: "records-enums",
    title: "Registros e enums",
    definition:
      "`registro` agrupa campos relacionados; `enum` representa um conjunto de alternativas possíveis.",
    whatChanged:
      "Dados relacionados deixam de ficar em variáveis soltas e passam a formar tipos próprios verificados pelo compilador.",
    whyItMatters:
      "Esses tipos deixam explícitos os dados de cada elemento e as alternativas que o programa pode encontrar.",
    practice: "Construa um `registro Retangulo` em `.fer` e calcule sua área em uma função tipada.",
    practiceFerroExerciseId: "ferro-13-registro-ponto",
    ferroExample: example(
      "registro Ponto {\n    x: inteiro,\n    y: inteiro,\n}",
      "Exemplo Ferro (.fer)",
    ),
    provenance: "manual-selection",
  },
];

const bridge = [...fundamentals, ...bridgeConcepts];
export function conceptsForMode(mode: LearningMode): LearningConcept[] {
  return mode === "beginner" ? fundamentals : bridge;
}

export function findLearningConcept(id: string): LearningConcept | undefined {
  return bridge.find((concept) => concept.id === id);
}

export function resolveConceptForMode(mode: LearningMode, id: string): LearningConcept {
  const concepts = conceptsForMode(mode);
  return concepts.find((concept) => concept.id === id) ?? concepts[0];
}
