import test from "node:test";
import assert from "node:assert/strict";
import { SYNTAX_CONSTRUCT_IDS } from "../src/tips-catalog.ts";

const EXPECTED = [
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

test("SYNTAX_CONSTRUCT_IDS has exactly 91 ids", () => {
	assert.strictEqual(SYNTAX_CONSTRUCT_IDS.length, 91);
});

test("SYNTAX_CONSTRUCT_IDS ids are unique", () => {
	assert.strictEqual(new Set(SYNTAX_CONSTRUCT_IDS).size, SYNTAX_CONSTRUCT_IDS.length);
});

test("every EXPECTED id is in SYNTAX_CONSTRUCT_IDS", () => {
	for (const id of EXPECTED) {
		assert.strictEqual(SYNTAX_CONSTRUCT_IDS.includes(id), true, `Missing id: ${id}`);
	}
});

test("SYNTAX_CONSTRUCT_IDS has no extra ids beyond EXPECTED", () => {
	assert.strictEqual(
		SYNTAX_CONSTRUCT_IDS.every((id) => EXPECTED.includes(id)),
		true,
		"Extra ids found in SYNTAX_CONSTRUCT_IDS"
	);
});