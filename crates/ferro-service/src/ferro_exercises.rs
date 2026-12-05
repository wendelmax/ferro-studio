//! Formato versionado (`schema_version = 1`) e avaliador executável para
//! lições Ferro (`.licao`), preservando o avaliador clássico `.pex`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use ferro_bytecode::ValueType;
use ferro_vm::{Io, RuntimeLimitReason, Status, Vm};
use serde::{Deserialize, Serialize};

pub const FERRO_EXERCISE_SCHEMA_VERSION: u32 = 1;
const MAX_CASE_STEPS: usize = 500_000;
const MAX_CASE_STRING_BYTES: usize = 4 * 1024 * 1024;
const MAX_CASE_OUTPUT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FerroExerciseCase {
    pub name: String,
    pub input: String,
    pub expected_output: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FerroExerciseDefinition {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub statement: String,
    pub starter_code: String,
    #[serde(default)]
    pub hints: Vec<String>,
    pub cases: Vec<FerroExerciseCase>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FerroExerciseSummary {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub statement: String,
    pub starter_code: String,
    pub hints: Vec<String>,
    pub cases: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FerroExerciseStatus {
    Passed,
    Failed,
    CompileError,
    RuntimeError,
    LimitExceeded,
}

#[derive(Debug, Clone, Serialize)]
pub struct FerroExerciseCaseOutcome {
    pub name: String,
    pub passed: bool,
    pub expected_output: String,
    pub actual_output: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FerroExerciseEvaluation {
    pub schema_version: u32,
    pub exercise_id: String,
    pub status: FerroExerciseStatus,
    pub total: usize,
    pub passed: usize,
    pub cases: Vec<FerroExerciseCaseOutcome>,
    pub diagnostics: Vec<String>,
    pub hints: Vec<String>,
}

const BUILTIN_RAW: &[&str] = &[
    include_str!("../assets/exercicios/01-dobro.licao"),
    include_str!("../assets/exercicios/02-maior-de-dois.licao"),
    include_str!("../assets/exercicios/03-soma-ate-n.licao"),
    include_str!("../assets/exercicios/04-funcao-fatorial.licao"),
    include_str!("../assets/exercicios/05-divisao-segura.licao"),
    include_str!("../assets/exercicios/06-filtrar-positivos.licao"),
    include_str!("../assets/exercicios/07-normalizar-csv.licao"),
    include_str!("../assets/exercicios/08-dias-do-mes.licao"),
    include_str!("../assets/exercicios/09-resumo-json.licao"),
    include_str!("../assets/exercicios/10-somar-lista-json.licao"),
    include_str!("../assets/exercicios/11-par-ou-impar.licao"),
    include_str!("../assets/exercicios/12-saudacao-cadeia.licao"),
    include_str!("../assets/exercicios/13-registro-ponto.licao"),
    include_str!("../assets/exercicios/14-enum-semaforo.licao"),
    include_str!("../assets/exercicios/15-contrato-generico.licao"),
    include_str!("../assets/exercicios/16-copiar-cadeia.licao"),
    include_str!("../assets/exercicios/17-contagem-enquanto.licao"),
    include_str!("../assets/exercicios/18-vetor-buscar-indice.licao"),
    include_str!("../assets/exercicios/19-registro-enum-pedido.licao"),
    include_str!("../assets/exercicios/20-arquivos-nota-rapida.licao"),
    include_str!("../assets/exercicios/21-contrato-formatavel.licao"),
];

static BUILTIN_CATALOG: LazyLock<Vec<FerroExerciseDefinition>> = LazyLock::new(|| {
    BUILTIN_RAW
        .iter()
        .map(|raw| parse_ferro_exercise_json(raw).expect("lição Ferro embutida deve ser válida"))
        .collect()
});

/// Erro tipado ao carregar, validar ou avaliar exercícios Ferro.
#[derive(Debug, thiserror::Error)]
pub enum ExerciseError {
    #[error("JSON de lição Ferro inválido: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("Versão de esquema de lição Ferro não suportada ({found}); esperado {expected}.")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("A lição Ferro precisa de um identificador `id`.")]
    MissingId,
    #[error("A lição Ferro precisa de título e enunciado.")]
    MissingTitleOrStatement,
    #[error("A lição Ferro precisa definir ao menos um caso de teste.")]
    EmptyCases,
    #[error("Exercício Ferro não encontrado: {id}")]
    NotFound { id: String },
}

pub fn parse_ferro_exercise_json(raw: &str) -> Result<FerroExerciseDefinition, ExerciseError> {
    let definition: FerroExerciseDefinition = serde_json::from_str(raw)?;
    if definition.schema_version != FERRO_EXERCISE_SCHEMA_VERSION {
        return Err(ExerciseError::UnsupportedSchemaVersion {
            found: definition.schema_version,
            expected: FERRO_EXERCISE_SCHEMA_VERSION,
        });
    }
    if definition.id.trim().is_empty() {
        return Err(ExerciseError::MissingId);
    }
    if definition.title.trim().is_empty() || definition.statement.trim().is_empty() {
        return Err(ExerciseError::MissingTitleOrStatement);
    }
    if definition.cases.is_empty() {
        return Err(ExerciseError::EmptyCases);
    }
    Ok(definition)
}

fn summarize(definition: &FerroExerciseDefinition) -> FerroExerciseSummary {
    FerroExerciseSummary {
        schema_version: definition.schema_version,
        id: definition.id.clone(),
        title: definition.title.clone(),
        statement: definition.statement.clone(),
        starter_code: definition.starter_code.clone(),
        hints: definition.hints.clone(),
        cases: definition.cases.len(),
    }
}

pub fn ferro_exercises() -> Vec<FerroExerciseSummary> {
    BUILTIN_CATALOG.iter().map(summarize).collect()
}

pub fn inspect_ferro_exercise(raw_json: &str) -> Result<FerroExerciseSummary, ExerciseError> {
    parse_ferro_exercise_json(raw_json).map(|definition| summarize(&definition))
}

pub fn check_ferro_exercise(
    id: &str,
    source: &str,
) -> Result<FerroExerciseEvaluation, ExerciseError> {
    let definition = BUILTIN_CATALOG
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| ExerciseError::NotFound { id: id.to_owned() })?;
    Ok(evaluate_ferro_exercise(definition, source))
}

pub fn check_imported_ferro_exercise(
    raw_json: &str,
    source: &str,
) -> Result<FerroExerciseEvaluation, ExerciseError> {
    let definition = parse_ferro_exercise_json(raw_json)?;
    Ok(evaluate_ferro_exercise(&definition, source))
}

pub fn evaluate_ferro_exercise(
    definition: &FerroExerciseDefinition,
    source: &str,
) -> FerroExerciseEvaluation {
    let program = match ferro_frontend::lower(source) {
        Ok(program) => program,
        Err(diagnostics) => {
            return FerroExerciseEvaluation {
                schema_version: definition.schema_version,
                exercise_id: definition.id.clone(),
                status: FerroExerciseStatus::CompileError,
                total: definition.cases.len(),
                passed: 0,
                cases: Vec::new(),
                diagnostics: diagnostics
                    .into_iter()
                    .map(|d| d.render(source, "exercicio.fer"))
                    .collect(),
                hints: Vec::new(),
            };
        }
    };
    let module = match ferro_bytecode::compile_ferro(&program) {
        Ok(module) => module,
        Err(error) => {
            return FerroExerciseEvaluation {
                schema_version: definition.schema_version,
                exercise_id: definition.id.clone(),
                status: FerroExerciseStatus::CompileError,
                total: definition.cases.len(),
                passed: 0,
                cases: Vec::new(),
                diagnostics: vec![error.message],
                hints: Vec::new(),
            };
        }
    };

    let mut outcomes = Vec::with_capacity(definition.cases.len());
    let mut passed_count = 0usize;
    let mut saw_limit = false;
    let mut saw_runtime_error = false;

    for case in &definition.cases {
        let interrupt = Arc::new(AtomicBool::new(false));
        let mut io = BoundedCaseIo::new(&case.input, MAX_CASE_OUTPUT_BYTES, Arc::clone(&interrupt));
        #[cfg(not(target_arch = "wasm32"))]
        let _case_workspace = CaseWorkspaceDir::new();
        let mut vm = Vm::new(&module, &mut io)
            .with_interrupt(interrupt)
            .with_string_memory_limit(MAX_CASE_STRING_BYTES);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(root) = _case_workspace.as_ref().and_then(|dir| dir.canonical()) {
            vm = vm.with_confined_ferro_workspace_dir(root);
        }

        match vm.step(MAX_CASE_STEPS) {
            Ok(Status::Finished) => {
                let actual = normalize_output(&io.output);
                let expected = normalize_output(&case.expected_output);
                let passed = actual == expected;
                if passed {
                    passed_count += 1;
                }
                outcomes.push(FerroExerciseCaseOutcome {
                    name: case.name.clone(),
                    passed,
                    expected_output: expected,
                    actual_output: actual,
                    error: None,
                });
            }
            Ok(Status::Running) => {
                saw_limit = true;
                outcomes.push(FerroExerciseCaseOutcome {
                    name: case.name.clone(),
                    passed: false,
                    expected_output: normalize_output(&case.expected_output),
                    actual_output: normalize_output(&io.output),
                    error: Some(format!(
                        "Limite de {MAX_CASE_STEPS} passos excedido (possível laço infinito)."
                    )),
                });
            }
            Err(error) => {
                if io.truncated
                    || matches!(
                        error.limit,
                        Some(RuntimeLimitReason::StringMemory | RuntimeLimitReason::Time)
                    )
                {
                    saw_limit = true;
                } else {
                    saw_runtime_error = true;
                }
                let message = if io.truncated {
                    format!("Limite máximo de {MAX_CASE_OUTPUT_BYTES} bytes de saída excedido.")
                } else {
                    error.message
                };
                outcomes.push(FerroExerciseCaseOutcome {
                    name: case.name.clone(),
                    passed: false,
                    expected_output: normalize_output(&case.expected_output),
                    actual_output: normalize_output(&io.output),
                    error: Some(message),
                });
            }
        }
    }

    let status = if passed_count == definition.cases.len() {
        FerroExerciseStatus::Passed
    } else if saw_limit {
        FerroExerciseStatus::LimitExceeded
    } else if saw_runtime_error {
        FerroExerciseStatus::RuntimeError
    } else {
        FerroExerciseStatus::Failed
    };

    let hints = if status == FerroExerciseStatus::Passed {
        Vec::new()
    } else {
        definition.hints.clone()
    };

    FerroExerciseEvaluation {
        schema_version: definition.schema_version,
        exercise_id: definition.id.clone(),
        status,
        total: definition.cases.len(),
        passed: passed_count,
        cases: outcomes,
        diagnostics: Vec::new(),
        hints,
    }
}

fn normalize_output(text: &str) -> String {
    text.replace("\r\n", "\n").trim().to_owned()
}

#[cfg(not(target_arch = "wasm32"))]
struct CaseWorkspaceDir {
    path: std::path::PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
impl CaseWorkspaceDir {
    fn new() -> Option<Self> {
        use std::sync::atomic::AtomicU64;
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ferro-licao-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&path).ok()?;
        Some(Self { path })
    }

    fn canonical(&self) -> Option<std::path::PathBuf> {
        std::fs::canonicalize(&self.path).ok()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for CaseWorkspaceDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct BoundedCaseIo {
    input: VecDeque<String>,
    output: String,
    max_output_bytes: usize,
    truncated: bool,
    interrupt: Arc<AtomicBool>,
}

impl BoundedCaseIo {
    fn new(input: &str, max_output_bytes: usize, interrupt: Arc<AtomicBool>) -> Self {
        Self {
            input: input.lines().map(str::to_string).collect(),
            output: String::new(),
            max_output_bytes,
            truncated: false,
            interrupt,
        }
    }
}

impl Io for BoundedCaseIo {
    fn write(&mut self, text: &str) {
        if self.truncated {
            return;
        }
        if self.output.len().saturating_add(text.len()) > self.max_output_bytes {
            self.truncated = true;
            self.interrupt.store(true, Ordering::Release);
            return;
        }
        self.output.push_str(text);
    }

    fn read_line(&mut self, _expected: ValueType) -> Option<String> {
        self.input.pop_front()
    }

    fn clear(&mut self) {
        self.output.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_the_ferro_value_copy_practice_in_the_ferro_vm() {
        let source = "funcao inicio() { seja origem: cadeia = leia(); seja copia: cadeia = origem; escreva(origem, \" | \", copia); }";
        let result = check_ferro_exercise("ferro-16-copiar-cadeia", source).unwrap();

        assert_eq!(result.status, FerroExerciseStatus::Passed);
        assert_eq!(result.total, 2);
        assert_eq!(result.passed, 2);
        assert!(
            result
                .cases
                .iter()
                .all(|case| case.actual_output.contains(" | "))
        );
    }

    #[test]
    fn evaluates_all_builtin_ferro_exercises_with_passing_and_failing_solutions() {
        let catalog = ferro_exercises();
        assert_eq!(catalog.len(), 21);
        for summary in &catalog {
            assert_eq!(summary.schema_version, FERRO_EXERCISE_SCHEMA_VERSION);
            assert!(ferro_frontend::lower(&summary.starter_code).is_ok());
        }

        let solutions = [
            (
                "ferro-01-dobro",
                "funcao inicio() { seja mutavel n: inteiro = leia(); escreva(n * 2); }",
            ),
            (
                "ferro-02-maior-de-dois",
                "funcao inicio() { seja mutavel a: inteiro = leia(); seja mutavel b: inteiro = leia(); se (a >= b) { escreva(a); } senao { escreva(b); } }",
            ),
            (
                "ferro-03-soma-ate-n",
                "funcao inicio() { seja mutavel n: inteiro = leia(); seja mutavel s: inteiro = 0; para (seja mutavel i: inteiro = 1; i <= n; i += 1) { s += i; } escreva(s); }",
            ),
            (
                "ferro-04-funcao-fatorial",
                "funcao fatorial(n: inteiro) -> inteiro { se (n <= 1) { retorne 1; } senao { retorne n * fatorial(n - 1); } } funcao inicio() { seja mutavel n: inteiro = leia(); escreva(fatorial(n)); }",
            ),
            (
                "ferro-05-divisao-segura",
                "funcao dividir(a: inteiro, b: inteiro) -> Resultado<inteiro, cadeia> { se (b == 0) { retorne Resultado::Erro(\"erro\"); } retorne Resultado::Ok(a / b); } funcao inicio() { seja mutavel a: inteiro = leia(); seja mutavel b: inteiro = leia(); escolha dividir(a, b) { caso Resultado::Ok(q) => { escreva(q); } caso Resultado::Erro(e) => { escreva(e); } } }",
            ),
            (
                "ferro-06-filtrar-positivos",
                "funcao inicio() { seja mutavel n: inteiro = leia(); seja mutavel positivos: vetor<inteiro> = []; para (seja mutavel i: inteiro = 0; i < n; i += 1) { seja mutavel v: inteiro = leia(); se (v > 0) { adicionar(positivos, v); } } escolha obter(positivos, 0) { caso Opcao::Algum(p) => { escreva(tamanho(positivos), \" \", p); } caso Opcao::Nenhum => { escreva(tamanho(positivos), \" 0\"); } } }",
            ),
            (
                "ferro-07-normalizar-csv",
                "funcao inicio() { seja mutavel linha = leia(); seja partes: vetor<cadeia> = Texto.dividir(linha, \",\"); escreva(tamanho(partes), \"|\", Texto.caixa_alta(Texto.aparar(partes[0]))); }",
            ),
            (
                "ferro-08-dias-do-mes",
                "funcao calcular_dias(ano_txt: cadeia, mes_txt: cadeia) -> Resultado<inteiro, cadeia> { seja ano: inteiro = Tipos.para_inteiro(ano_txt)?; seja mes: inteiro = Tipos.para_inteiro(mes_txt)?; retorne Calendario.dias_no_mes(ano, mes); } funcao inicio() { seja mutavel ano_txt = leia(); seja mutavel mes_txt = leia(); escolha calcular_dias(ano_txt, mes_txt) { caso Resultado::Ok(d) => { escreva(d); } caso Resultado::Erro(_) => { escreva(\"invalido\"); } } }",
            ),
            (
                "ferro-09-resumo-json",
                "funcao processar(texto: cadeia) -> Resultado<cadeia, cadeia> { seja nome: cadeia = Json.obter_cadeia(texto, \"nome\")?; seja idade: inteiro = Json.obter_inteiro(texto, \"idade\")?; retorne Resultado::Ok(nome + \":\" + Tipos.inteiro_para_cadeia(idade + 1)); } funcao inicio() { seja mutavel linha = leia(); escolha processar(linha) { caso Resultado::Ok(s) => { escreva(s); } caso Resultado::Erro(_) => { escreva(\"invalido\"); } } }",
            ),
            (
                "ferro-10-somar-lista-json",
                "funcao somar_json(texto: cadeia) -> Resultado<inteiro, cadeia> { seja lista: vetor<inteiro> = Json.obter_lista_inteiro(texto, \"valores\")?; seja mutavel total: inteiro = 0; para (seja mutavel i: inteiro = 0; i < tamanho(lista); i += 1) { total += lista[i]; } retorne Resultado::Ok(total); } funcao inicio() { seja mutavel linha = leia(); escolha somar_json(linha) { caso Resultado::Ok(s) => { escreva(s); } caso Resultado::Erro(_) => { escreva(\"invalido\"); } } }",
            ),
            (
                "ferro-11-par-ou-impar",
                "funcao inicio() { seja mutavel numero: inteiro = leia(); escreva(numero % 2 == 0); }",
            ),
            (
                "ferro-12-saudacao-cadeia",
                "funcao inicio() { seja mutavel nome = leia(); escreva(\"Ola, \", nome); }",
            ),
            (
                "ferro-13-registro-ponto",
                "registro Retangulo { largura: inteiro, altura: inteiro, } funcao area(r: Retangulo) -> inteiro { retorne r.largura * r.altura; } funcao inicio() { seja mutavel largura: inteiro = leia(); seja mutavel altura: inteiro = leia(); seja r: Retangulo = Retangulo { largura: largura, altura: altura }; escreva(area(r)); }",
            ),
            (
                "ferro-14-enum-semaforo",
                "enum Sinal { Verde, Amarelo, Vermelho, } funcao classificar(codigo: inteiro) -> Sinal { se (codigo == 1) { retorne Sinal::Verde; } senao se (codigo == 2) { retorne Sinal::Amarelo; } retorne Sinal::Vermelho; } funcao inicio() { seja mutavel codigo: inteiro = leia(); escolha classificar(codigo) { caso Sinal::Verde => { escreva(\"siga\"); } caso Sinal::Amarelo => { escreva(\"atencao\"); } caso Sinal::Vermelho => { escreva(\"pare\"); } } }",
            ),
            (
                "ferro-15-contrato-generico",
                "registro Retangulo { largura: inteiro, altura: inteiro, } registro Quadrado { lado: inteiro, } contrato Medivel { funcao medida() -> inteiro; } implemente Medivel para Retangulo { funcao medida(este: Retangulo) -> inteiro { este.largura * este.altura } } implemente Medivel para Quadrado { funcao medida(este: Quadrado) -> inteiro { este.lado * este.lado } } funcao calcular<T que implementa Medivel>(item: T) -> inteiro { item.medida() } funcao inicio() { seja retangulo = Retangulo { largura: 4, altura: 5 }; seja quadrado = Quadrado { lado: 7 }; escreval(calcular(retangulo)); escreval(calcular(quadrado)); }",
            ),
            (
                "ferro-16-copiar-cadeia",
                "funcao inicio() { seja origem: cadeia = leia(); seja copia: cadeia = origem; escreva(origem, \" | \", copia); }",
            ),
            (
                "ferro-17-contagem-enquanto",
                "funcao inicio() { seja mutavel n: inteiro = leia(); enquanto (n >= 1) { escreval(n); n -= 1; } escreval(\"Fogo!\"); }",
            ),
            (
                "ferro-18-vetor-buscar-indice",
                "funcao inicio() { seja mutavel n: inteiro = leia(); seja mutavel lista: vetor<inteiro> = []; para (seja mutavel i: inteiro = 0; i < n; i += 1) { seja v: inteiro = leia(); adicionar(lista, v); } seja k: inteiro = leia(); escolha obter(lista, k) { caso Opcao::Algum(valor) => { escreva(valor); } caso Opcao::Nenhum => { escreva(\"fora\"); } } }",
            ),
            (
                "ferro-19-registro-enum-pedido",
                "enum EstadoPedido { Novo, Enviado, Cancelado, } registro Pedido { cliente: cadeia, estado: EstadoPedido, } funcao estado_por_codigo(codigo: inteiro) -> EstadoPedido { se (codigo == 1) { retorne EstadoPedido::Novo; } senao se (codigo == 2) { retorne EstadoPedido::Enviado; } retorne EstadoPedido::Cancelado; } funcao inicio() { seja cliente: cadeia = leia(); seja codigo: inteiro = leia(); seja pedido: Pedido = Pedido { cliente: cliente, estado: estado_por_codigo(codigo) }; escolha pedido.estado { caso EstadoPedido::Novo => { escreva(pedido.cliente, \": novo\"); } caso EstadoPedido::Enviado => { escreva(pedido.cliente, \": enviado\"); } caso EstadoPedido::Cancelado => { escreva(pedido.cliente, \": cancelado\"); } } }",
            ),
            (
                "ferro-20-arquivos-nota-rapida",
                "funcao processar(conteudo: cadeia) -> Resultado<cadeia, cadeia> { seja _ok: logico = Arquivos.escrever_texto(\"nota.txt\", conteudo)?; retorne Arquivos.ler_texto(\"nota.txt\"); } funcao inicio() { seja frase: cadeia = leia(); escolha processar(frase) { caso Resultado::Ok(texto) => { escreva(texto); } caso Resultado::Erro(_) => { escreva(\"erro\"); } } }",
            ),
            (
                "ferro-21-contrato-formatavel",
                "registro Livro { titulo: cadeia, } registro Curso { nome: cadeia, } contrato Formatavel { funcao formatar() -> cadeia; } implemente Formatavel para Livro { funcao formatar(este: Livro) -> cadeia { \"Livro: \" + este.titulo } } implemente Formatavel para Curso { funcao formatar(este: Curso) -> cadeia { \"Curso: \" + este.nome } } funcao exibir<T que implementa Formatavel>(item: T) -> cadeia { item.formatar() } funcao inicio() { seja titulo: cadeia = leia(); seja curso: cadeia = leia(); escreval(exibir(Livro { titulo: titulo })); escreval(exibir(Curso { nome: curso })); }",
            ),
        ];

        for (id, source) in solutions {
            let result = check_ferro_exercise(id, source).unwrap();
            assert_eq!(
                result.status,
                FerroExerciseStatus::Passed,
                "{id}: {result:?}"
            );
            assert_eq!(result.passed, result.total);
            assert!(result.hints.is_empty());
        }

        let wrong = check_ferro_exercise(
            "ferro-01-dobro",
            "funcao inicio() { seja mutavel n: inteiro = leia(); escreva(n); }",
        )
        .unwrap();
        assert_eq!(wrong.status, FerroExerciseStatus::Failed);
        assert_eq!(wrong.passed, 1); // apenas caso zero coincide
        assert!(!wrong.hints.is_empty());
    }

    #[test]
    fn distinguishes_compile_errors_limits_and_unsupported_schema_versions() {
        let compile_err = check_ferro_exercise(
            "ferro-01-dobro",
            "funcao inicio() { escreva(inexistente); }",
        )
        .unwrap();
        assert_eq!(compile_err.status, FerroExerciseStatus::CompileError);
        assert!(!compile_err.diagnostics.is_empty());

        let infinite = check_ferro_exercise(
            "ferro-01-dobro",
            "funcao inicio() { enquanto (verdadeiro) {} }",
        )
        .unwrap();
        assert_eq!(infinite.status, FerroExerciseStatus::LimitExceeded);

        let future_schema = r#"{"schema_version": 99, "id": "x", "title": "t", "statement": "s", "starter_code": "funcao inicio() {}", "cases": [{"name": "c", "input": "", "expected_output": ""}]}"#;
        let err = inspect_ferro_exercise(future_schema).unwrap_err();
        assert!(matches!(
            err,
            ExerciseError::UnsupportedSchemaVersion {
                found: 99,
                expected: FERRO_EXERCISE_SCHEMA_VERSION,
            }
        ));
    }
}
