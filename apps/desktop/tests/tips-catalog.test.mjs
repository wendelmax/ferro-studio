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

await test();

async function test() {
	let passed = 0;
	let failed = 0;

	function assert(condition, msg) {
		if (condition) {
			passed++;
		} else {
			failed++;
			console.error("FAIL: " + msg);
		}
	}

	// SYNTAX_CONSTRUCT_IDS.length === 91
	assert(SYNTAX_CONSTRUCT_IDS.length === 91, `Expected length 91, got ${SYNTAX_CONSTRUCT_IDS.length}`);

	// new Set(SYNTAX_CONSTRUCT_IDS).size === SYNTAX_CONSTRUCT_IDS.length
	assert(new Set(SYNTAX_CONSTRUCT_IDS).size === SYNTAX_CONSTRUCT_IDS.length, "Ids must be unique");

	// para cada id em EXPECTED, SYNTAX_CONSTRUCT_IDS.includes(id)
	for (const id of EXPECTED) {
		assert(SYNTAX_CONSTRUCT_IDS.includes(id), `Missing id: ${id}`);
	}

	// SYNTAX_CONSTRUCT_IDS.every((id) => EXPECTED.includes(id))
	assert(SYNTAX_CONSTRUCT_IDS.every((id) => EXPECTED.includes(id)), "Extra ids found in SYNTAX_CONSTRUCT_IDS");

	console.log(`Results: ${passed} passed, ${failed} failed`);
	if (failed === 0) {
		console.log("ALL TESTS PASSED");
	} else {
		console.log(`${failed} TESTS FAILED`);
	}
}