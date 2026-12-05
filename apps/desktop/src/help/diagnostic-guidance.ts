import type { DiagnosticInfo } from "../api/index.ts";
import type { ContextualHelpLevel } from "./contextual-guidance.ts";

export interface DiagnosticGuidance {
  summary?: string;
  action?: string;
  help_topic?: string;
}

const guidanceByCode: Record<string, Required<Pick<DiagnosticGuidance, "summary" | "action">>> = {
  "ferro.expected-expression": {
    summary: "Faltou escrever um valor ou cálculo neste ponto.",
    action: "Confira se há uma expressão depois do operador ou dentro dos parênteses.",
  },
  "ferro.expected-identifier": {
    summary: "Faltou um nome neste ponto, como o de uma variável, função ou campo.",
    action:
      "Use a mensagem original para identificar o nome esperado e escreva-o no ponto marcado.",
  },
  "ferro.expected-keyword": {
    summary: "Uma palavra-chave necessária está faltando.",
    action: "Confira a estrutura da instrução e complete a palavra indicada pela mensagem.",
  },
  "ferro.expected-statement": {
    summary: "Faltou uma instrução neste ponto do programa.",
    action: "Inclua uma instrução válida ou remova o separador extra.",
  },
  "ferro.unexpected-token": {
    summary: "Este símbolo ou palavra não combina com o que vem antes.",
    action: "Confira a ordem dos elementos e se falta fechar parênteses ou blocos.",
  },
  "ferro.unknown-name": {
    summary: "O nome usado não foi declarado neste programa ou neste escopo.",
    action: "Confira a escrita e declare a variável antes de usá-la.",
  },
  "ferro.unknown-function": {
    summary: "A função chamada não foi encontrada.",
    action: "Confira o nome e declare a função antes de chamá-la.",
  },
  "ferro.unknown-stdlib-function": {
    summary: "A função da biblioteca Ferro não foi reconhecida.",
    action: "Confira o nome na ajuda de sintaxe e bibliotecas da Ferro.",
  },
  "ferro.unknown-type": {
    summary: "O tipo informado não existe ou foi escrito de outra forma.",
    action: "Confira o nome do tipo na sintaxe da Ferro.",
  },
  "ferro.type-mismatch": {
    summary: "Os valores usados juntos têm tipos incompatíveis.",
    action: "Confira se a operação recebe valores do mesmo tipo ou converta o valor necessário.",
  },
  "ferro.call-arity": {
    summary: "A chamada da função recebeu uma quantidade diferente de argumentos.",
    action: "Compare os argumentos da chamada com os parâmetros da função.",
  },
  "ferro.entry-function": {
    summary: "O programa precisa de uma função de entrada chamada `inicio`.",
    action: "Declare `funcao inicio() { ... }` para indicar onde a execução começa.",
  },
  "ferro.invalid-number": {
    summary: "Este número não segue o formato aceito pela Ferro.",
    action: "Confira os dígitos e o separador decimal do literal.",
  },
  "ferro.unterminated-literal": {
    summary: "Uma cadeia começou, mas não foi fechada.",
    action: "Adicione a aspa que falta no final do texto.",
  },
};

export function diagnosticGuidance(
  { code, help_topic }: Pick<DiagnosticInfo, "code" | "help_topic">,
  level: ContextualHelpLevel,
): DiagnosticGuidance | null {
  if (level === "off") return null;
  const guidance = guidanceByCode[code];
  if (!guidance && !help_topic) return null;
  return {
    ...(guidance && {
      summary: guidance.summary,
      action: level === "complete" ? guidance.action : "",
    }),
    ...(help_topic && { help_topic }),
  };
}
