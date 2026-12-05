export type TipCategory = "ide" | "syntax";

export interface IdeTip {
  id: string;
  badge: string;
  title: string;
  shortcut: string;
  visual: string;
  description: string;
  category: "ide";
}

export interface SyntaxTip {
  id: string;
  badge: string;
  title: string;
  visual: string;
  description: string;
  snippet: string;
  helpTopic?: string;
  covers: readonly string[];
  category: "syntax";
}

export type TipItem = IdeTip | SyntaxTip;

export type SyntaxConstructId = (typeof SYNTAX_CONSTRUCT_IDS)[number];

export const SYNTAX_CONSTRUCT_IDS: readonly string[] = [
  "literal.inteiro",
  "literal.real",
  "literal.cadeia",
  "literal.caracter",
  "literal.logico",
  "comentario.linha",
  "comentario.bloco",
  "vinculo.imutavel",
  "vinculo.mutavel",
  "tipo.inteiro",
  "tipo.real",
  "tipo.logico",
  "tipo.cadeia",
  "tipo.caracter",
  "tipo.vazio",
  "tipo.vetor",
  "tipo.registro",
  "tipo.enum",
  "tipo.opcao",
  "tipo.resultado",
  "io.escreva",
  "io.escreval",
  "io.leia",
  "operador.adicao",
  "operador.subtracao",
  "operador.multiplicacao",
  "operador.divisao",
  "operador.modulo",
  "operador.negacao",
  "operador.positivo",
  "operador.logico.e",
  "operador.logico.ou",
  "operador.logico.nao",
  "operador.bitwise.and",
  "operador.bitwise.or",
  "operador.bitwise.xor",
  "operador.bitwise.not",
  "operador.bitwise.shift",
  "operador.relacional.igualdade",
  "operador.relacional.desigualdade",
  "operador.relacional.ordem",
  "atribuicao.simples",
  "atribuicao.composta",
  "precedencia",
  "interpolacao",
  "operador.tentativa",
  "acesso.campo",
  "acesso.indice",
  "condicional.se",
  "condicional.senao",
  "condicional.senao_se",
  "escolha.caso",
  "escolha.coringa",
  "laco.enquanto",
  "laco.faca_enquanto",
  "laco.para",
  "laco.pare",
  "laco.continue",
  "retorno",
  "expressao_final",
  "funcao",
  "inicio",
  "parametro.tipado",
  "parametro.mutavel",
  "registro",
  "enum",
  "contrato",
  "implemente",
  "generico",
  "chamada.modulo",
  "tela.codigo",
  "vetor.literal",
  "vetor.vazio",
  "vetor.adicionar",
  "vetor.remover",
  "vetor.obter",
  "vetor.tamanho",
  "atribuicao.indice",
  "stdlib.Matematica",
  "stdlib.Texto",
  "stdlib.Tipos",
  "stdlib.Util",
  "stdlib.Calendario",
  "stdlib.Arquivos",
  "stdlib.Dialogo",
  "stdlib.AreaTransferencia",
  "stdlib.Notificacao",
  "stdlib.Telas",
  "stdlib.Json",
  "stdlib.Internet",
  "stdlib.Graficos",
  "stdlib.Teclado",
  "stdlib.Mouse",
  "stdlib.Sons",
];
