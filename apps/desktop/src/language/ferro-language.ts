// Linguagem Ferro (.fer) para o CodeMirror: realce (StreamLanguage),
// snippets, autocompletar e documentação de hover.

import {
  type Completion,
  type CompletionContext,
  type CompletionResult,
  snippetCompletion,
} from "@codemirror/autocomplete";
import {
  indentUnit,
  LanguageSupport,
  StreamLanguage,
  type StreamParser,
  type StringStream,
} from "@codemirror/language";
import { type EditorState, StateField } from "@codemirror/state";
import { hoverTooltip, showTooltip, type Tooltip } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import type { DesignNode, DesignSchema, ProgramaNamespace } from "../api.ts";
import { screenDeclarationsField } from "../designer/codebehind-declarations.ts";
import { resolveHelpTopicForEditor } from "../help/help-navigation.ts";
import { FERRO_STDLIB_CATALOG, FERRO_STDLIB_MODULES, parseFerroSignature } from "./ferro-stdlib-catalog.ts";
import { callContextAt } from "./signature-context.ts";

export interface FerroDocEntry {
  readonly label: string;
  readonly kind: "function" | "constant" | "type" | "keyword" | "namespace" | "enum";
  readonly signature: string;
  readonly description: string;
}

export interface FerroHoverInfo {
  readonly from: number;
  readonly to: number;
  readonly title: string;
  readonly signature: string;
  readonly description: string;
}

const FERRO_KEYWORDS = [
  "funcao",
  "inicio",
  "seja",
  "mutavel",
  "se",
  "senao",
  "enquanto",
  "faca",
  "para",
  "pare",
  "continue",
  "retorne",
  "registro",
  "enum",
  "contrato",
  "implemente",
  "escolha",
  "caso",
] as const;

const FERRO_TYPES = ["inteiro", "real", "logico", "cadeia", "caracter", "vetor", "Opcao", "Resultado"] as const;

const FERRO_BUILTINS = ["escreva", "escreval", "leia", "tamanho", "adicionar", "remover", "obter"] as const;

export const FERRO_MODULES = FERRO_STDLIB_MODULES;

const FERRO_MODULE_MEMBERS = new Map<string, readonly FerroDocEntry[]>(
  FERRO_STDLIB_CATALOG.map((lib) => [
    lib.module,
    lib.items.map<FerroDocEntry>((item) => ({
      label: item.name,
      kind: item.kind,
      signature: item.signature,
      description: item.description,
    })),
  ]),
);

const FERRO_BUILTIN_VARIANTS: Record<"Opcao" | "Resultado", readonly FerroDocEntry[]> = {
  Opcao: [
    {
      label: "Algum",
      kind: "enum",
      signature: "Opcao::Algum(valor: T) -> Opcao<T>",
      description: "Representa a presença de um valor dentro de `Opcao<T>` (equivale a `Option::Some` em Rust).",
    },
    {
      label: "Nenhum",
      kind: "enum",
      signature: "Opcao::Nenhum -> Opcao<T>",
      description: "Representa a ausência de valor em `Opcao<T>` (equivale a `Option::None` em Rust).",
    },
  ],
  Resultado: [
    {
      label: "Ok",
      kind: "enum",
      signature: "Resultado::Ok(valor: T) -> Resultado<T, E>",
      description: "Representa o resultado bem-sucedido de uma operação falível (equivale a `Result::Ok` em Rust).",
    },
    {
      label: "Erro",
      kind: "enum",
      signature: "Resultado::Erro(erro: E) -> Resultado<T, E>",
      description:
        "Representa uma falha tipada que pode ser tratada com `escolha` ou propagada com `?` (equivale a `Result::Err` em Rust).",
    },
  ],
};

const FERRO_TOP_LEVEL_DOCS: Record<string, FerroDocEntry> = {
  inteiro: {
    label: "inteiro",
    kind: "type",
    signature: "inteiro",
    description: "Tipo inteiro com sinal (32 bits) e verificação de overflow em tempo de execução.",
  },
  real: {
    label: "real",
    kind: "type",
    signature: "real",
    description: "Tipo numérico de ponto flutuante de precisão dupla para valores com casas decimais.",
  },
  logico: {
    label: "logico",
    kind: "type",
    signature: "logico",
    description: "Tipo booleano com dois valores possíveis: `verdadeiro` e `falso`.",
  },
  cadeia: {
    label: "cadeia",
    kind: "type",
    signature: "cadeia",
    description: 'Texto Unicode imutável com suporte a interpolação `"{expressao}"`.',
  },
  caracter: {
    label: "caracter",
    kind: "type",
    signature: "caracter",
    description: "Um único caractere Unicode delimitado por aspas simples (ex.: `'A'`).",
  },
  Opcao: {
    label: "Opcao",
    kind: "type",
    signature: "Opcao<T> { Algum(T), Nenhum }",
    description:
      "Tipo opcional nativo do Ferro, mapeado diretamente para `Option<T>` em Rust. Aceita `escolha` exaustivo e propagação com `?`.",
  },
  Resultado: {
    label: "Resultado",
    kind: "type",
    signature: "Resultado<T, E> { Ok(T), Erro(E) }",
    description:
      "Tipo de resultado falível nativo do Ferro, mapeado diretamente para `Result<T, E>` em Rust. Aceita `escolha` exaustivo e propagação com `?`.",
  },
  vetor: {
    label: "vetor",
    kind: "type",
    signature: "vetor<T>",
    description: "Coleção homogênea tipada com cópia por valor e verificação de limites em tempo de execução.",
  },
  tamanho: {
    label: "tamanho",
    kind: "function",
    signature: "tamanho(v: vetor<T>) -> inteiro",
    description: "Retorna a quantidade de elementos de um vetor tipado.",
  },
  adicionar: {
    label: "adicionar",
    kind: "function",
    signature: "adicionar(v: mutavel vetor<T>, valor: T)",
    description: "Insere `valor` ao final de um vetor mutável (equivale a `Vec::push` em Rust).",
  },
  remover: {
    label: "remover",
    kind: "function",
    signature: "remover(v: mutavel vetor<T>) -> Opcao<T>",
    description: "Remove e retorna o último elemento de um vetor mutável como `Opcao<T>` (equivale a `Vec::pop`).",
  },
  obter: {
    label: "obter",
    kind: "function",
    signature: "obter(v: vetor<T>, indice: inteiro) -> Opcao<T>",
    description:
      "Lê um elemento do vetor com segurança retornando `Opcao<T>` sem encerrar o programa fora dos limites.",
  },
  escreva: {
    label: "escreva",
    kind: "function",
    signature: "escreva(valor, ...)",
    description:
      "Função embutida que escreve um ou mais valores escalares na saída padrão sem quebra automática; continua válido para prompts e saídas sem quebra final. Para acrescentar a quebra, use `escreval`.",
  },
  escreval: {
    label: "escreval",
    kind: "function",
    signature: "escreval(valor, ...)",
    description:
      'Função embutida (nunca palavra reservada) que escreve os valores na saída padrão com quebra de linha ao final; equivale a `escreva(valor, ..., "\\n")`.',
  },
  leia: {
    label: "leia",
    kind: "function",
    signature: "leia() | leia(variavel_mutavel)",
    description:
      "`leia()` é uma expressão: lê uma linha e converte implicitamente ao tipo esperado pelo contexto (`seja n: inteiro = leia();`, `n = leia();`); sem contexto tipado devolve `cadeia`. `leia(variavel_mutavel)` continua válido e converte ao tipo da variável, sendo útil em laços com leitura repetida.",
  },
  funcao: {
    label: "funcao",
    kind: "keyword",
    signature: "funcao nome(parametro: Tipo) -> Tipo { ... }",
    description: "Declara uma função nomeada com parâmetros tipados e tipo de retorno opcional.",
  },
  seja: {
    label: "seja",
    kind: "keyword",
    signature: "seja [mutavel] nome[: Tipo] = valor;",
    description:
      "Declara um binding imutável por padrão (ou mutável com `seja mutavel`), equivalente a `let` / `let mut` em Rust. O tipo é inferido do valor inicial quando omitido; mantenha a anotação quando necessário.",
  },
  mutavel: {
    label: "mutavel",
    kind: "keyword",
    signature: "seja mutavel nome[: Tipo] = valor;",
    description: "Permite reatribuição e mutação de campos ou índices do binding.",
  },
  se: {
    label: "se",
    kind: "keyword",
    signature: "se (condicao) { ... }",
    description: "Executa o bloco quando a condição lógica avalia para `verdadeiro`.",
  },
  senao: {
    label: "senao",
    kind: "keyword",
    signature: "senao { ... } | senao se (condicao) { ... }",
    description:
      "Ramificação alternativa quando a condição do `se` anterior é `falso`; use `senao se` para encadear novas condições.",
  },
  enquanto: {
    label: "enquanto",
    kind: "keyword",
    signature: "enquanto (condicao) { ... }",
    description: "Laço de repetição pré-testado: executa o bloco enquanto a condição for `verdadeiro`.",
  },
  faca: {
    label: "faca",
    kind: "keyword",
    signature: "faca { ... } enquanto (condicao);",
    description:
      "Laço de repetição pós-testado: executa o bloco ao menos uma vez e repete enquanto a condição for `verdadeiro`.",
  },
  para: {
    label: "para",
    kind: "keyword",
    signature: "para (inicializacao; condicao; atualizacao) { ... }",
    description: "Laço contado com inicialização, condição de parada e atualização em um cabeçalho.",
  },
  pare: {
    label: "pare",
    kind: "keyword",
    signature: "pare;",
    description: "Interrompe imediatamente a execução do laço mais interno.",
  },
  continue: {
    label: "continue",
    kind: "keyword",
    signature: "continue;",
    description: "Avança diretamente para a próxima iteração do laço mais interno.",
  },
  retorne: {
    label: "retorne",
    kind: "keyword",
    signature: "retorne [expressao];",
    description: "Encerra a função atual e devolve o valor da expressão quando há tipo de retorno.",
  },
  registro: {
    label: "registro",
    kind: "keyword",
    signature: "registro Nome { campo: Tipo }",
    description: "Declara um tipo composto nominal com campos tipados (equivale a `struct` em Rust).",
  },
  enum: {
    label: "enum",
    kind: "keyword",
    signature: "enum Nome { Variante, ComPayload(Tipo) }",
    description:
      "Declara uma enumeração nominal com variantes simples ou com payload tipado (equivale a `enum` em Rust).",
  },
  contrato: {
    label: "contrato",
    kind: "keyword",
    signature: "contrato Nome { funcao operacao(...); }",
    description:
      "Declara operações que um registro deve oferecer. Uma função genérica pode exigir que seu tipo T implemente este contrato.",
  },
  implemente: {
    label: "implemente",
    kind: "keyword",
    signature: "implemente Contrato para Registro { ... }",
    description:
      "Associa as operações de um contrato a um registro. Cada operação recebe o próprio registro pelo parâmetro `este`.",
  },
  escolha: {
    label: "escolha",
    kind: "keyword",
    signature: "escolha valor { caso Tipo::Variante => { ... } }",
    description:
      "Despacho exaustivo sobre variantes de um `enum`, `Opcao<T>` ou `Resultado<T, E>` (equivale a `match` em Rust).",
  },
  caso: {
    label: "caso",
    kind: "keyword",
    signature: "caso padrao => { ... }",
    description: "Define um braço de correspondência dentro de um bloco `escolha` (use `caso _` como ramo curinga).",
  },
  Matematica: {
    label: "Matematica",
    kind: "namespace",
    signature: "modulo Matematica",
    description: "Constantes (`PI`, `E`) e funções matemáticas tipadas de Ferro.",
  },
  Texto: {
    label: "Texto",
    kind: "namespace",
    signature: "modulo Texto",
    description:
      "Manipulação segura de cadeias Unicode (`char`), busca opcional (`Opcao`), fatiamento (`Resultado`) e orçamento de memória.",
  },
  Tipos: {
    label: "Tipos",
    kind: "namespace",
    signature: "modulo Tipos",
    description: "Conversões explícitas e validação entre tipos, com `Resultado<T, cadeia>` para conversões falíveis.",
  },
  Util: {
    label: "Util",
    kind: "namespace",
    signature: "modulo Util",
    description:
      "Utilitários determinísticos e seguros (`Util.sorteia`, `Util.definir_semente`, `Util.tempo_decorrido`, `Util.aguarde`).",
  },
  Calendario: {
    label: "Calendario",
    kind: "namespace",
    signature: "modulo Calendario",
    description: "Data e hora UTC determinísticas, constantes de dias/meses e cálculos gregorianos.",
  },
  Arquivos: {
    label: "Arquivos",
    kind: "namespace",
    signature: "modulo Arquivos",
    description:
      "Leitura e escrita de arquivos UTF-8 confinada ao workspace, com limite de 2 MiB e tratamento via `Resultado<T, cadeia>`.",
  },
  Dialogo: {
    label: "Dialogo",
    kind: "namespace",
    signature: "modulo Dialogo",
    description:
      "Caixas do sistema para as telas desktop: aviso, confirmação e escolha de arquivo para abrir ou salvar (com o `<DialogoArquivo>` da tela).",
  },
  AreaTransferencia: {
    label: "AreaTransferencia",
    kind: "namespace",
    signature: "modulo AreaTransferencia",
    description: "Copiar e colar texto pela área de transferência do sistema, nas telas desktop.",
  },
  Notificacao: {
    label: "Notificacao",
    kind: "namespace",
    signature: "modulo Notificacao",
    description: "Avisos do sistema, fora da janela, para as telas desktop.",
  },
  Telas: {
    label: "Telas",
    kind: "namespace",
    signature: "modulo Telas",
    description:
      "Abrir outra tela do projeto por cima da atual (`Telas.abrir`) e fechar a tela atual com resposta (`Telas.concluir`) ou sem (`Telas.fechar`).",
  },
  Json: {
    label: "Json",
    kind: "namespace",
    signature: "modulo Json",
    description:
      "Validação, consulta, formatação e construção imutável de JSON (RFC 8259) zero-dependência com `Resultado<T, cadeia>`.",
  },
  Internet: {
    label: "Internet",
    kind: "namespace",
    signature: "modulo Internet",
    description: "Requisições HTTP/HTTPS seguras com consentimento explícito, timeout/cancelamento e limite de 1 MiB.",
  },
  Graficos: {
    label: "Graficos",
    kind: "namespace",
    signature: "modulo Graficos",
    description: "Janela gráfica nativa, formas, texto, imagens e GIFs com ponte tipada para o host da VM.",
  },
  Teclado: {
    label: "Teclado",
    kind: "namespace",
    signature: "modulo Teclado",
    description:
      "Leitura e consulta tipada de teclas na janela gráfica (`Resultado<inteiro, cadeia>` para espera bloqueante).",
  },
  Mouse: {
    label: "Mouse",
    kind: "namespace",
    signature: "modulo Mouse",
    description: "Consulta de botões, posição e cursor do mouse na janela gráfica.",
  },
  Sons: {
    label: "Sons",
    kind: "namespace",
    signature: "modulo Sons",
    description: "Carregamento confinado ao workspace e controle de reprodução de áudio no host nativo da VM.",
  },
};

export const FERRO_SNIPPETS: Completion[] = [
  snippetCompletion("funcao ${nome}(${param}: ${inteiro}) -> ${inteiro} {\n    ${}\n}", {
    label: "funcao",
    detail: "declaração de função Ferro",
    type: "keyword",
  }),
  snippetCompletion("seja ${nome} = ${0};", {
    label: "seja",
    detail: "binding imutável com inferência",
    type: "keyword",
  }),
  snippetCompletion("seja mutavel ${nome} = ${0};", {
    label: "seja mutavel",
    detail: "binding mutável com inferência",
    type: "keyword",
  }),
  snippetCompletion("se (${condicao}) {\n    ${}\n}", {
    label: "se",
    detail: "condicional se",
    type: "keyword",
  }),
  snippetCompletion("se (${condicao}) {\n    ${}\n} senao {\n    \n}", {
    label: "se senao",
    detail: "condicional se/senao",
    type: "keyword",
  }),
  snippetCompletion("se (${condicao1}) {\n    ${}\n} senao se (${condicao2}) {\n    ${}\n} senao {\n    ${}\n}", {
    label: "se senao se",
    detail: "condicionais se/senao se encadeadas",
    type: "keyword",
  }),
  snippetCompletion("enquanto (${condicao}) {\n    ${}\n}", {
    label: "enquanto",
    detail: "laço enquanto",
    type: "keyword",
  }),
  snippetCompletion("para (seja mutavel ${i} = 0; ${i} < ${n}; ${i} += 1) {\n    ${}\n}", {
    label: "para",
    detail: "laço contado Ferro",
    type: "keyword",
  }),
  snippetCompletion("registro ${Nome} {\n    ${campo}: ${inteiro}\n}", {
    label: "registro",
    detail: "declaração de registro (struct)",
    type: "keyword",
  }),
  snippetCompletion("enum ${Nome} {\n    ${Variante}\n}", {
    label: "enum",
    detail: "declaração de enum",
    type: "keyword",
  }),
  snippetCompletion("contrato ${Nome} {\n    funcao ${operacao}(${parametro}: ${Tipo}) -> ${Resultado};\n}", {
    label: "contrato",
    detail: "declaração de contrato",
    type: "keyword",
  }),
  snippetCompletion(
    "implemente ${Contrato} para ${Registro} {\n    funcao ${operacao}(este: ${Registro}) -> ${Resultado} {\n        ${}\n    }\n}",
    {
      label: "implemente",
      detail: "implementação de contrato para um registro",
      type: "keyword",
    },
  ),
  snippetCompletion(
    "escolha ${valor} {\n    caso ${Opcao::Algum(v)} => {\n        ${}\n    }\n    caso ${Opcao::Nenhum} => {\n        \n    }\n}",
    {
      label: "escolha",
      detail: "escolha exaustiva (match)",
      type: "keyword",
    },
  ),
];

const FERRO_WORDS: Completion[] = [
  ...FERRO_KEYWORDS.map((label) => ({
    label,
    type: "keyword",
    ...(FERRO_TOP_LEVEL_DOCS[label]
      ? { detail: FERRO_TOP_LEVEL_DOCS[label].signature, info: FERRO_TOP_LEVEL_DOCS[label].description }
      : {}),
  })),
  ...FERRO_TYPES.map((label) => ({
    label,
    type: "type",
    ...(FERRO_TOP_LEVEL_DOCS[label]
      ? { detail: FERRO_TOP_LEVEL_DOCS[label].signature, info: FERRO_TOP_LEVEL_DOCS[label].description }
      : {}),
  })),
  ...FERRO_MODULES.map((label) => ({
    label,
    type: "namespace",
    detail: FERRO_TOP_LEVEL_DOCS[label].signature,
    info: FERRO_TOP_LEVEL_DOCS[label].description,
  })),
  { label: "verdadeiro", type: "constant" },
  { label: "falso", type: "constant" },
  ...FERRO_BUILTINS.map((label) => ({
    label,
    type: "function",
    apply: `${label}(`,
    detail: FERRO_TOP_LEVEL_DOCS[label].signature,
    info: FERRO_TOP_LEVEL_DOCS[label].description,
  })),
];

const ferroKeywords = new Set<string>(FERRO_KEYWORDS);
const ferroTypes = new Set<string>(FERRO_TYPES);
const ferroBuiltins = new Set<string>(FERRO_BUILTINS);
const ferroModules = new Set<string>(FERRO_MODULES);

interface FerroState {
  inComment: boolean;
  afterDot: boolean;
  afterColonColon: boolean;
  inString: boolean;
  inInterpolation: boolean;
  inNestedString: boolean;
}

/** Índice do `}` que fecha uma interpolação, ou -1 se o trecho for literal. */
function interpolationEnd(line: string, from: number): number {
  for (let i = from; i < line.length; i += 1) {
    const ch = line[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (ch === "}") return i > from ? i : -1;
  }
  return -1;
}

/** Verdadeiro quando um `{` pode fechar em uma linha seguinte da mesma cadeia. */
function interpolationContinuesOnNextLine(line: string, from: number): boolean {
  for (let i = from; i < line.length; i += 1) {
    const ch = line[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (ch === '"' || ch === "}") return false;
  }
  return true;
}

function classifyFerroToken(stream: StringStream, state: FerroState): string | null {
  if (stream.match(/^\d+(?:\.\d+)?/)) return "number";
  const word = stream.match(/^[A-Za-z_][A-Za-z0-9_]*/) as RegExpMatchArray | null;
  if (word) {
    const text = word[0];
    if (state.afterDot || state.afterColonColon) return "propertyName";
    if (text === "verdadeiro" || text === "falso") return "bool";
    if (ferroTypes.has(text)) return "typeName";
    if (ferroKeywords.has(text)) return "keyword";
    if (ferroBuiltins.has(text)) return "builtin";
    if (ferroModules.has(text)) return "namespace";
    if (stream.match(/^\s*\(/, false)) return "function";
    return "variableName";
  }
  if (stream.match("::")) {
    state.afterColonColon = true;
    return "punctuation";
  }
  if (stream.eat(".")) {
    state.afterDot = true;
    return "punctuation";
  }
  if (stream.match("->") || stream.match("=>")) return "operator";
  if (stream.match(/^[+\-*/%=<>!&|^~?]+/)) return "operator";
  return null;
}

function scanFerroString(stream: StringStream, state: FerroState): string | null {
  let consumed = false;
  while (!stream.eol()) {
    const ch = stream.peek();
    if (state.inNestedString) {
      if (ch === "\\") {
        stream.next();
        if (!stream.eol()) stream.next();
        consumed = true;
        continue;
      }
      if (ch === '"') {
        if (consumed) return "string";
        stream.next();
        state.inNestedString = false;
        return "string";
      }
      stream.next();
      consumed = true;
      continue;
    }
    if (state.inInterpolation && ch === '"') {
      if (consumed) return "string";
      stream.next();
      state.inNestedString = true;
      return "string";
    }
    if (state.inInterpolation && ch === "}") {
      if (consumed) return "string";
      stream.next();
      state.inInterpolation = false;
      return "interpolation";
    }
    if (state.inInterpolation) {
      if (stream.eatSpace()) return null;
      if (!consumed) {
        const token = classifyFerroToken(stream, state);
        if (token) {
          if (token !== "punctuation") {
            state.afterDot = false;
            state.afterColonColon = false;
          }
          return token;
        }
      }
    }
    if (ch === '"') {
      if (consumed) return "string";
      stream.next();
      state.inString = false;
      return "string";
    }
    if (
      !state.inInterpolation &&
      ch === "{" &&
      (interpolationEnd(stream.string, stream.pos + 1) >= 0 ||
        interpolationContinuesOnNextLine(stream.string, stream.pos + 1))
    ) {
      if (consumed) return "string";
      stream.next();
      state.inInterpolation = true;
      return "interpolation";
    }
    if (ch === "\\") {
      stream.next();
      if (!stream.eol()) stream.next();
      consumed = true;
      continue;
    }
    stream.next();
    consumed = true;
  }
  return consumed ? "string" : null;
}

const ferroParser: StreamParser<FerroState> = {
  name: "ferro-rust",
  startState: () => ({
    inComment: false,
    afterDot: false,
    afterColonColon: false,
    inString: false,
    inInterpolation: false,
    inNestedString: false,
  }),
  token(stream, state) {
    if (state.inString) return scanFerroString(stream, state);
    if (state.inComment) {
      if (stream.skipTo("*/")) {
        stream.next();
        stream.next();
        state.inComment = false;
      } else {
        stream.skipToEnd();
      }
      return "comment";
    }
    if (stream.eatSpace()) return null;
    if (stream.match("//")) {
      stream.skipToEnd();
      return "comment";
    }
    if (stream.match("/*")) {
      state.inComment = true;
      return "comment";
    }

    if (stream.peek() === '"') {
      stream.next();
      state.inString = true;
      return scanFerroString(stream, state);
    }
    if (stream.match(/^'(?:\\.|[^'\\])*'?/)) return "string";
    const token = classifyFerroToken(stream, state);
    if (token !== "punctuation") {
      state.afterDot = false;
      state.afterColonColon = false;
    }
    if (token) return token;
    stream.next();
    return null;
  },
  languageData: {
    commentTokens: { line: "//", block: { open: "/*", close: "*/" } },
    closeBrackets: { brackets: ["(", "[", "{", '"', "'"] },
    indentOnInput: /^\s*\}$/,
  },
  tokenTable: {
    builtin: tags.standard(tags.function(tags.variableName)),
    namespace: tags.namespace,
    function: tags.function(tags.variableName),
    interpolation: tags.special(tags.string),
    punctuation: tags.punctuation,
  },
};
const ferroLanguage = StreamLanguage.define(ferroParser);

function ferroDeclaredEnums(text: string): Map<string, string[]> {
  const enums = new Map<string, string[]>();
  const pattern = /\benum\s+([A-Za-z_]\w*)\s*\{([^}]*)\}/g;
  for (const match of text.matchAll(pattern)) {
    const name = match[1];
    const body = match[2];
    const variants: string[] = [];
    for (const part of body.split(",")) {
      const variant = part.trim().match(/^([A-Za-z_]\w*)/);
      if (variant) variants.push(variant[1]);
    }
    enums.set(name, variants);
  }
  return enums;
}

function ferroDeclaredSymbols(text: string): Completion[] {
  const seen = new Set<string>();
  const symbols: Completion[] = [];
  const add = (label: string, type: string) => {
    if (
      seen.has(label) ||
      ferroKeywords.has(label) ||
      ferroTypes.has(label) ||
      ferroBuiltins.has(label) ||
      ferroModules.has(label)
    ) {
      return;
    }
    seen.add(label);
    symbols.push({ label, type });
  };
  for (const match of text.matchAll(/\bfuncao\s+([A-Za-z_]\w*)/g)) add(match[1], "function");
  for (const match of text.matchAll(/\b(?:registro|enum|contrato)\s+([A-Za-z_]\w*)/g)) add(match[1], "type");
  for (const match of text.matchAll(/\bseja\s+(?:mutavel\s+)?([A-Za-z_]\w*)/g)) add(match[1], "variable");
  return symbols;
}

function toMemberCompletion(entry: FerroDocEntry): Completion {
  return {
    label: entry.label,
    type: entry.kind,
    detail: entry.signature,
    info: entry.description,
    ...(entry.kind === "function" ? { apply: `${entry.label}(` } : {}),
  };
}

function normalizedCompletionText(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLocaleLowerCase();
}

/** Gives exact and prefix matches a stable advantage over tolerant substring matches. */
export function rankFerroCompletions(options: readonly Completion[], query: string): Completion[] {
  const normalizedQuery = normalizedCompletionText(query);
  if (!normalizedQuery) return options.map((option) => ({ ...option }));
  return options.map((option) => {
    const label = normalizedCompletionText(option.label);
    let boost = -20;
    if (label === normalizedQuery) boost = 120;
    else if (label.startsWith(normalizedQuery)) boost = 80;
    else if (label.includes(normalizedQuery)) boost = 35;
    else {
      let cursor = 0;
      for (const character of label) {
        if (character === normalizedQuery[cursor]) cursor++;
        if (cursor === normalizedQuery.length) break;
      }
      if (cursor === normalizedQuery.length) boost = 10;
    }
    return { ...option, boost };
  });
}

type ScreenComponentCompletions = (
  windowType: string,
  componentPath: readonly string[],
) => Promise<readonly Completion[]>;

export function screenComponentCompletions(tree: DesignNode, windowType: string): Completion[] {
  const rootName = tree.attributes.find((attribute) => attribute.name === "Nome")?.value ?? "Janela";
  if (rootName !== windowType) return [];
  const options: Completion[] = [];
  const visit = (node: DesignNode) => {
    if (node.tag === "Item" || node.tag === "DadosExemplo") return;
    const name = node.attributes.find((attribute) => attribute.name === "Nome")?.value;
    if (name && node !== tree)
      options.push({
        label: name,
        type: "property",
        detail: node.tag,
        info: `Componente ${node.tag} declarado nesta tela.`,
      });
    node.children.forEach(visit);
  };
  visit(tree);
  return options;
}

function ferroFieldName(name: string): string {
  return name.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`).replace(/^_/, "");
}

export function screenPropertyCompletions(
  tree: DesignNode,
  schema: DesignSchema,
  windowType: string,
  componentPath: readonly string[],
): Completion[] {
  const rootName = tree.attributes.find((attribute) => attribute.name === "Nome")?.value ?? "Janela";
  if (rootName !== windowType || componentPath.length !== 1) return [];
  const find = (node: DesignNode): DesignNode | null => {
    if (node.tag === "Item" || node.tag === "DadosExemplo") return null;
    if (node.attributes.some((attribute) => attribute.name === "Nome" && attribute.value === componentPath[0]))
      return node;
    for (const child of node.children) {
      const found = find(child);
      if (found) return found;
    }
    return null;
  };
  const component = find(tree);
  if (!component || component === tree) return [];
  const element = schema.elements.find(({ name }) => name === component.tag);
  if (!element) return [];
  const componentLabel = element.label || element.name;
  const options = element.attributes
    .filter(
      (attribute) =>
        attribute.name !== "Formato" &&
        ["integer", "text", "bool", "choice", "path"].includes(attribute.type) &&
        ["any", "free"].includes(attribute.placement),
    )
    .map((attribute) => {
      const ty = attribute.type === "integer" ? "inteiro" : attribute.type === "bool" ? "logico" : "cadeia";
      const detail = attribute.type === "choice" ? `${componentLabel}: ${ty} (opção)` : `${componentLabel}: ${ty}`;
      const choices = attribute.choices?.length ? ` Opções: ${attribute.choices.join(", ")}.` : "";
      return {
        label: ferroFieldName(attribute.name),
        type: "property",
        detail,
        info: `${attribute.description}${choices}`,
      };
    });
  if (element.layout === "items")
    options.push({
      label: "itens",
      type: "property",
      detail: `${componentLabel}: vetor<cadeia>`,
      info: "Itens de texto do componente.",
    });
  return options;
}

function windowReceiverType(text: string, position: number, receiver: string): string | null {
  const before = text.slice(0, position);
  const functions = [
    ...before.matchAll(/\bfuncao\s+[A-Za-z_]\w*\s*\(([^)]*)\)\s*(?:->[^{]+)?\{/g),
  ];
  const current = functions[functions.length - 1];
  if (!current) return null;

  const parameters = new Map<string, string>();
  for (const parameter of current[1].split(",")) {
    const match = /\s*([A-Za-z_]\w*)\s*:\s*([A-Za-z_]\w*)\s*$/.exec(parameter);
    if (match) parameters.set(match[1], match[2]);
  }
  const directType = parameters.get(receiver);
  if (directType) return directType;

  // O code-behind costuma copiar o parâmetro da janela para uma variável
  // mutável antes de alterar controles: `seja mutavel t: Janela = tela;`.
  // Mantém a associação ao tipo da janela apenas para aliases desses parâmetros.
  const windowTypes = new Set(parameters.values());
  const aliases = new Map([...parameters].filter(([, type]) => windowTypes.has(type)));
  const bodyStart = (current.index ?? 0) + current[0].length;
  const body = before.slice(bodyStart);
  const declarations = /\bseja\s+(?:mutavel\s+)?([A-Za-z_]\w*)(?:\s*:\s*([A-Za-z_]\w*))?(?:\s*=\s*([A-Za-z_]\w*))?/g;
  for (const declaration of body.matchAll(declarations)) {
    const [, name, declaredType, initialValue] = declaration;
    const inheritedType = initialValue ? aliases.get(initialValue) : undefined;
    const type = declaredType ?? inheritedType;
    if (type && windowTypes.has(type)) aliases.set(name, type);
  }
  return aliases.get(receiver) ?? null;
}

export function completeFerro(
  context: CompletionContext,
  programNamespaces: () => readonly ProgramaNamespace[],
  screenComponents?: ScreenComponentCompletions,
): CompletionResult | Promise<CompletionResult | null> | null {
  const text = context.state.doc.toString();

  // Membro de biblioteca padrão Ferro: `Matematica.`, `Texto.`, `Tipos.`
  const member = context.matchBefore(/(?:[A-Za-z_]\w*\.)+[A-Za-z_]\w*|(?:[A-Za-z_]\w*\.)+/);
  if (member) {
    const parts = member.text.split(".");
    const trailingDot = member.text.endsWith(".");
    const query = trailingDot ? "" : (parts.pop() ?? "");
    const scopes = trailingDot ? parts.slice(0, -1) : parts;
    const [scope, ...path] = scopes;
    const entries = path.length === 0 ? FERRO_MODULE_MEMBERS.get(scope) : undefined;
    if (entries) {
      return {
        from: member.from + member.text.length - query.length,
        options: rankFerroCompletions(entries.map(toMemberCompletion), query),
        validFor: /^\w*$/,
      };
    }
    if (path.length <= 1 && screenComponents) {
      const windowType = windowReceiverType(text, context.pos, scope);
      if (windowType) {
        const from = member.from + member.text.length - query.length;
        return screenComponents(windowType, path).then((options) =>
          options.length ? { from, options: [...options], validFor: /^\w*$/ } : null,
        );
      }
    }
    const namespace = programNamespaces().find(({ name }) => name === scope);
    if (namespace && path.length > 0) {
      const members = namespace.members?.[path.join(".")];
      if (!members) return null;
      return {
        from: member.from + member.text.length - query.length,
        options: rankFerroCompletions(
          members.map((label) => ({ label, type: "property" })),
          query,
        ),
        validFor: /^\w*$/,
      };
    }
    if (namespace) {
      return {
        from: member.from + member.text.length - query.length,
        options: rankFerroCompletions(
          [
            ...namespace.functions.map((label) => ({ label, type: "function", apply: `${label}(` })),
            ...namespace.constants.map((label) => ({ label, type: "constant" })),
          ],
          query,
        ),
        validFor: /^\w*$/,
      };
    }
  }

  // Variante de enum nativo ou declarado: `Opcao::`, `Resultado::`, `MeuEnum::`
  const variant = context.matchBefore(/[A-Za-z_]\w*::\w*/);
  if (variant) {
    const [enumName] = variant.text.split("::");
    const from = variant.from + enumName.length + 2;
    if (enumName === "Opcao" || enumName === "Resultado") {
      return {
        from,
        options: FERRO_BUILTIN_VARIANTS[enumName].map((entry) => ({
          label: entry.label,
          type: "enum",
          detail: entry.signature,
          info: entry.description,
          ...(entry.label === "Nenhum" ? {} : { apply: `${entry.label}(` }),
        })),
        validFor: /^\w*$/,
      };
    }
    const userVariants = ferroDeclaredEnums(text).get(enumName);
    if (userVariants) {
      return {
        from,
        options: userVariants.map((label) => ({
          label,
          type: "enum",
          detail: `${enumName}::${label}`,
        })),
        validFor: /^\w*$/,
      };
    }
  }

  const word = context.matchBefore(/[A-Za-z_]\w*/);
  if (!word && !context.explicit) return null;
  const from = word?.from ?? context.pos;
  const locals = ferroDeclaredSymbols(text);
  const namespaces = programNamespaces()
    .filter(({ name }) => !ferroModules.has(name))
    .map(({ name }) => ({ label: name, type: "namespace" }));
  return {
    from,
    options: rankFerroCompletions([...FERRO_SNIPPETS, ...FERRO_WORDS, ...locals, ...namespaces], word?.text ?? ""),
    validFor: /^\w*$/,
  };
}

export interface FerroSignatureHelp {
  readonly signature: string;
  readonly description: string;
  readonly parameters: readonly { name: string; type: string }[];
  readonly returns: string | null;
}

function localFunctionSignature(source: string, name: string): { signature: string; description: string } | null {
  const visible = source.split("");
  let quote: "'" | '"' | null = null;
  let escaped = false;
  let lineComment = false;
  let blockComment = false;
  const hide = (index: number) => {
    if (visible[index] !== "\n" && visible[index] !== "\r") visible[index] = " ";
  };
  for (let i = 0; i < source.length; i++) {
    const ch = source[i];
    const next = source[i + 1];
    if (lineComment) {
      hide(i);
      if (ch === "\n" || ch === "\r") lineComment = false;
      continue;
    }
    if (blockComment) {
      hide(i);
      if (ch === "*" && next === "/") {
        hide(++i);
        blockComment = false;
      }
      continue;
    }
    if (quote) {
      hide(i);
      if (escaped) escaped = false;
      else if (ch === "\\") escaped = true;
      else if (ch === quote) quote = null;
      continue;
    }
    if (ch === "/" && next === "/") {
      lineComment = true;
      hide(i++);
      hide(i);
    } else if (ch === "/" && next === "*") {
      blockComment = true;
      hide(i++);
      hide(i);
    } else if (ch === "'" || ch === '"') {
      quote = ch;
      hide(i);
    }
  }
  const searchable = visible.join("");
  const declaration = /\bfuncao\s+([\p{L}_][\p{L}\p{N}_]*)\s*\(/gu;
  for (const match of searchable.matchAll(declaration)) {
    if (match[1] !== name) continue;
    const start = match.index ?? 0;
    const open = searchable.indexOf("(", start + match[0].length - 1);
    let depth = 0;
    let close = -1;
    for (let i = open; i < searchable.length; i++) {
      if (searchable[i] === "(") depth++;
      else if (searchable[i] === ")" && --depth === 0) {
        close = i;
        break;
      }
    }
    if (close < 0) continue;
    const tail = searchable.slice(close + 1);
    const returnMatch = /^\s*->([^{;\n\r]*)/u.exec(tail);
    const after = returnMatch ? `-> ${returnMatch[1].trim()}` : "";
    const header = source.slice(start + "funcao ".length, close + 1);
    const signature = `${header}${after ? ` ${after}` : ""}`;
    const before = source.slice(0, start).trimEnd();
    const documentation = before
      .match(/(?:^|\n)((?:\s*\/\/[^\n]*\n?)+)$/u)?.[1]
      .split("\n")
      .map((line) => line.replace(/^\s*\/\/\s?/, ""))
      .join("\n")
      .trim();
    return { signature, description: documentation || "Função declarada neste arquivo." };
  }
  return null;
}

/** Signature metadata shared by the standard library, project namespaces, and local functions. */
export function ferroSignatureForCall(
  source: string,
  name: string,
  programNamespaces: readonly ProgramaNamespace[] = [],
): FerroSignatureHelp | null {
  let entry: { signature: string; description: string } | undefined;
  const namespaceSeparator = name.lastIndexOf("::");
  if (namespaceSeparator >= 0) {
    const type = name.slice(0, namespaceSeparator);
    const member = name.slice(namespaceSeparator + 2);
    if (type === "Opcao" || type === "Resultado") {
      const variant = FERRO_BUILTIN_VARIANTS[type].find(
        (item) => item.label === member && item.signature.includes("("),
      );
      if (variant) entry = { signature: variant.signature, description: variant.description };
    }
  } else {
    const dot = name.indexOf(".");
    if (dot >= 0) {
      const scope = name.slice(0, dot);
      const member = name.slice(dot + 1);
      const library = FERRO_MODULE_MEMBERS.get(scope)?.find(
        (item) => item.label === member && item.kind === "function",
      );
      if (library) entry = { signature: library.signature, description: library.description };
      if (!entry) {
        const namespace = programNamespaces.find((item) => item.name === scope);
        const project = namespace?.functionSignatures?.[member];
        if (project) entry = project;
      }
    } else {
      const builtin = FERRO_TOP_LEVEL_DOCS[name];
      if (builtin?.kind === "function") entry = { signature: builtin.signature, description: builtin.description };
      if (!entry) entry = localFunctionSignature(source, name) ?? undefined;
    }
  }
  if (!entry) return null;
  const parsed = parseFerroSignature(entry.signature);
  return { ...entry, parameters: parsed.parameters, returns: parsed.returns };
}

function signatureHelpTooltip(info: FerroSignatureHelp, argument: number, position: number): Tooltip {
  return {
    pos: position,
    above: true,
    create() {
      const dom = document.createElement("div");
      dom.className = "cm-ferro-signature-help";
      dom.setAttribute("role", "tooltip");
      dom.setAttribute("aria-live", "polite");
      const signature = document.createElement("code");
      signature.className = "cm-ferro-signature-help-signature";
      const open = info.signature.indexOf("(");
      const close = info.signature.lastIndexOf(")");
      if (open < 0 || close < open) signature.textContent = info.signature;
      else {
        signature.append(document.createTextNode(info.signature.slice(0, open + 1)));
        const raw = info.signature.slice(open + 1, close);
        const chunks: { from: number; to: number }[] = [];
        let depth = 0;
        let from = 0;
        for (let i = 0; i <= raw.length; i++) {
          const ch = raw[i];
          if (ch === "<" || ch === "(" || ch === "[") depth++;
          else if (ch === ">" || ch === ")" || ch === "]") depth = Math.max(0, depth - 1);
          if ((ch === "," && depth === 0) || i === raw.length) {
            if (raw.slice(from, i).trim()) chunks.push({ from, to: i });
            from = i + 1;
          }
        }
        let cursor = 0;
        chunks.forEach((chunk, index) => {
          signature.append(document.createTextNode(raw.slice(cursor, chunk.from)));
          const parameter = document.createElement("span");
          parameter.textContent = raw.slice(chunk.from, chunk.to);
          if (index === argument) {
            parameter.className = "cm-ferro-signature-help-active";
            parameter.setAttribute("aria-current", "true");
          }
          signature.append(parameter);
          cursor = chunk.to;
        });
        signature.append(document.createTextNode(`${raw.slice(cursor)}${info.signature.slice(close)}`));
      }
      dom.append(signature);
      if (info.description) {
        const description = document.createElement("div");
        description.className = "cm-ferro-signature-help-description";
        description.textContent = info.description;
        dom.append(description);
      }
      return { dom };
    },
  };
}

function signatureHelpField(programNamespaces: () => readonly ProgramaNamespace[]) {
  const current = (state: EditorState): Tooltip | null => {
    const position = state.selection.main.head;
    const source = state.doc.toString();
    const context = callContextAt(source, position);
    if (!context) return null;
    const info = ferroSignatureForCall(source, context.name, programNamespaces());
    return info ? signatureHelpTooltip(info, context.argument, context.open) : null;
  };
  return StateField.define<Tooltip | null>({
    create: current,
    update(value, transaction) {
      return transaction.docChanged || transaction.selection ? current(transaction.state) : value;
    },
    provide: (field) => showTooltip.from(field),
  });
}

/** Resolve documentação contextual para hover sobre símbolos Ferro. */
export function ferroHoverInfo(doc: string, pos: number): FerroHoverInfo | null {
  const isIdent = (ch: string | undefined) => !!ch && /[A-Za-z0-9_]/.test(ch);
  let start = pos;
  let end = pos;
  if (!isIdent(doc[start]) && start > 0 && isIdent(doc[start - 1])) {
    start -= 1;
    end = start;
  }
  if (!isIdent(doc[start])) return null;
  while (start > 0 && isIdent(doc[start - 1])) start -= 1;
  while (end < doc.length && isIdent(doc[end])) end += 1;
  const word = doc.slice(start, end);

  // Acesso qualificado `Modulo.membro`
  if (start >= 2 && doc[start - 1] === ".") {
    let modStart = start - 1;
    while (modStart > 0 && isIdent(doc[modStart - 1])) modStart -= 1;
    const modName = doc.slice(modStart, start - 1);
    const members = FERRO_MODULE_MEMBERS.get(modName);
    if (members) {
      const entry = members.find((item) => item.label === word);
      if (entry) {
        return {
          from: modStart,
          to: end,
          title: `${modName}.${entry.label}`,
          signature: entry.signature,
          description: entry.description,
        };
      }
    }
  }

  // Variante qualificada `Opcao::Algum`, `Resultado::Erro`
  if (start >= 3 && doc.slice(start - 2, start) === "::") {
    let enumStart = start - 2;
    while (enumStart > 0 && isIdent(doc[enumStart - 1])) enumStart -= 1;
    const enumName = doc.slice(enumStart, start - 2);
    if (enumName === "Opcao" || enumName === "Resultado") {
      const entry = FERRO_BUILTIN_VARIANTS[enumName].find((item) => item.label === word);
      if (entry) {
        return {
          from: enumStart,
          to: end,
          title: `${enumName}::${entry.label}`,
          signature: entry.signature,
          description: entry.description,
        };
      }
    }
  }

  const top = FERRO_TOP_LEVEL_DOCS[word];
  if (!top) return null;
  return {
    from: start,
    to: end,
    title: top.label,
    signature: top.signature,
    description: top.description,
  };
}

const ferroHoverExtension = hoverTooltip((view, pos): Tooltip | null => {
  const doc = view.state.doc.toString();
  const info = ferroHoverInfo(doc, pos);
  if (!info) return null;
  const helpTopicId = resolveHelpTopicForEditor(doc, pos);
  return {
    pos: info.from,
    end: info.to,
    above: true,
    create() {
      const dom = document.createElement("div");
      dom.className = "cm-ferro-hover";
      const sig = document.createElement("div");
      sig.className = "cm-ferro-hover-signature";
      sig.textContent = info.signature;
      const desc = document.createElement("div");
      desc.className = "cm-ferro-hover-description";
      desc.textContent = info.description;
      dom.append(sig, desc);
      if (helpTopicId) {
        const footer = document.createElement("div");
        footer.className = "cm-ferro-hover-footer";
        const helpButton = document.createElement("button");
        helpButton.type = "button";
        helpButton.className = "cm-ferro-hover-help";
        helpButton.textContent = "Ver na Ajuda (F1)";
        helpButton.onclick = (event) => {
          event.preventDefault();
          view.dom.dispatchEvent(
            new CustomEvent("ferro-open-help", {
              bubbles: true,
              detail: { topicId: helpTopicId },
            }),
          );
        };
        footer.append(helpButton);
        dom.append(footer);
      }
      return { dom };
    },
  };
});

/** Suporte de edição para o dialeto Ferro (realce, snippets, autocompletar e hover). */
export function ferroRust(
  programNamespaces: () => readonly ProgramaNamespace[] = () => [],
  screenComponents?: ScreenComponentCompletions,
): LanguageSupport {
  return new LanguageSupport(ferroLanguage, [
    indentUnit.of("    "),
    screenDeclarationsField,
    signatureHelpField(programNamespaces),
    ferroLanguage.data.of({
      autocomplete: (context: CompletionContext) => completeFerro(context, programNamespaces, screenComponents),
    }),
    ferroHoverExtension,
  ]);
}
