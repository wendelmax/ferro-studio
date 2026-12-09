use std::collections::BTreeMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferro_frontend::{LowerOptions, lower_with};
use ferro_hir::SourceId;
use ferro_service::{
    ConditionalBreakpoint, DebugInfo, Host, RunObserver, RunOptions, RunOutcome,
    source_revision_hash, start_ferro_rs, start_programa_with_host,
};

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Output(String),
    Input(&'static str),
    Paused(DebugInfo),
    Finished(RunOutcome),
}

struct Recorder(Mutex<Sender<Event>>);

impl RunObserver for Recorder {
    fn output(&self, text: &str) {
        let _ = self.0.lock().unwrap().send(Event::Output(text.to_owned()));
    }
    fn clear(&self) {}
    fn input_requested(&self, expected: &'static str) {
        let _ = self.0.lock().unwrap().send(Event::Input(expected));
    }
    fn paused(&self, info: DebugInfo) {
        let _ = self.0.lock().unwrap().send(Event::Paused(info));
    }
    fn finished(&self, outcome: RunOutcome) {
        let _ = self.0.lock().unwrap().send(Event::Finished(outcome));
    }
}

fn run_outcome(rx: &mpsc::Receiver<Event>) -> RunOutcome {
    loop {
        match rx
            .recv_timeout(Duration::from_secs(6))
            .expect("resultado da VM")
        {
            Event::Output(_) => {}
            Event::Finished(outcome) => return outcome,
            Event::Paused(_) => panic!("não havia ponto de parada"),
            Event::Input(_) => panic!("não havia leia"),
        }
    }
}

fn run_vm_to_output(source: &str) -> (String, RunOutcome) {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(source, RunOptions::default(), observer).expect("iniciar VM");
    let mut output = String::new();
    let outcome = loop {
        match rx
            .recv_timeout(Duration::from_secs(5))
            .expect("evento da VM")
        {
            Event::Output(text) => output.push_str(&text),
            Event::Finished(outcome) => break outcome,
            Event::Paused(_) => panic!("não havia ponto de parada"),
            Event::Input(_) => panic!("não havia leia"),
        }
    };
    handle.join();
    (output, outcome)
}

#[test]
fn ferro_debugger_returns_located_diagnostics_before_starting_the_vm() {
    let (source, code) = (
        "funcao inicio() { escreva(faltante); }",
        "ferro.unknown-name",
    );
    let (tx, _rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let Err(diagnostics) = start_ferro_rs(source, RunOptions::default(), observer) else {
        panic!("fonte não suportada não deveria iniciar")
    };
    assert_eq!(diagnostics[0].code, code);
    assert_eq!(diagnostics[0].start.line, 1);
}

#[test]
fn ferro_debugger_rejects_multiple_syntax_errors_before_starting_the_vm() {
    let source = "funcao primeira() { seja a: inteiro = ; }\nfuncao segunda() { seja b: inteiro = ; }\nfuncao terceira() { seja c: inteiro = ; }\nfuncao inicio() {}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let Err(diagnostics) = start_ferro_rs(source, RunOptions::default(), observer) else {
        panic!("fonte com erros de sintaxe não deveria iniciar a VM")
    };

    assert_eq!(diagnostics.len(), 3, "{diagnostics:#?}");
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.start.line)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert!(rx.try_recv().is_err(), "a VM não deve emitir eventos");
}

#[test]
fn ferro_debugger_executes_typed_helper_functions_and_forward_calls() {
    let source = "funcao dobro(valor: inteiro) -> inteiro { retorne somar(valor, valor); } funcao somar(a: inteiro, b: inteiro) -> inteiro { retorne a + b; } funcao inicio() { escreva(dobro(21)); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "42");
}

#[test]
fn ferro_debugger_executes_record_field_updates_in_the_vm() {
    let source = "registro Estado { contador: inteiro } funcao inicio() { seja mutavel estado: Estado = Estado { contador: 2 }; estado.contador += 3; escreva(estado.contador); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "5");
}

#[test]
fn ferro_debugger_reads_records_stored_in_vectors() {
    let source = "registro Pessoa { idade: inteiro } funcao inicio() { seja pessoas: vetor<Pessoa> = [Pessoa { idade: 16 }, Pessoa { idade: 17 }]; escreva(pessoas[0].idade); escreva(pessoas[1].idade); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "1617");
}

#[test]
fn ferro_debugger_keeps_copied_records_independent() {
    let source = "registro Pessoa { nome: cadeia } funcao inicio() { seja mutavel original: Pessoa = Pessoa { nome: \"Ana\" }; seja mutavel copia: Pessoa = original; copia.nome = \"Bia\"; escreva(original.nome); escreva(copia.nome); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "AnaBia");
}

#[test]
fn ferro_debugger_passes_and_returns_records_by_value() {
    let source = "registro Estado { contador: inteiro } funcao incrementar(mutavel estado: Estado) -> Estado { estado.contador += 1; retorne estado; } funcao inicio() { seja original: Estado = Estado { contador: 4 }; seja proximo: Estado = incrementar(original); escreva(original.contador); escreva(proximo.contador); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "45");
}

#[test]
fn ferro_debugger_matches_all_enum_variants_and_binds_payloads() {
    let source = "enum Evento { Incrementar, Definir(inteiro) } funcao inicio() { seja evento: Evento = Evento::Definir(7); escolha evento { caso Evento::Incrementar => { escreva(0); } caso Evento::Definir(valor) => { escreva(valor); } } }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "7");
}

#[test]
fn ferro_debugger_expands_records_and_shows_enum_variant_payloads() {
    let source = "registro Detalhe { valor: inteiro }\nregistro Estado { contador: inteiro, detalhe: Detalhe }\nenum Evento { Incrementar, Definir(inteiro) }\nfuncao inicio() {\n seja estado: Estado = Estado { contador: 3, detalhe: Detalhe { valor: 9 } };\n seja evento: Evento = Evento::Definir(7);\n escolha evento { caso Evento::Incrementar => {} caso Evento::Definir(valor) => {} }\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![7],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("programa depurável");
    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa na escolha")
    else {
        panic!("esperava pausa")
    };
    assert!(info.breakpoint_hit);
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "estado" && variable.ty == "Estado")
    );
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "estado.contador" && variable.value == "3")
    );
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "estado.detalhe.valor" && variable.value == "9")
    );
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "evento" && variable.value == "Evento::Definir")
    );
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "evento.Definir[0]" && variable.value == "7")
    );
    handle.stop();
    handle.join();
}

#[test]
fn ferro_debugger_exposes_helper_parameters_and_call_frames() {
    let source = "funcao dobrar(valor: inteiro) -> inteiro {\n retorne valor * 2;\n}\nfuncao inicio() {\n seja base: inteiro = 21;\n escreva(dobrar(base));\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![2],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("programa depurável");
    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa dentro da função")
    else {
        panic!("esperava pausa")
    };
    assert_eq!(
        info.stack.first().map(|frame| frame.function.as_str()),
        Some("dobrar")
    );
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "valor" && variable.value == "21")
    );
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn pause_on_start_is_not_reported_as_a_breakpoint_hit() {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        "funcao inicio() { escreva(1); }",
        RunOptions {
            pause_on_start: true,
            ..RunOptions::default()
        },
        observer,
    )
    .expect("programa depurável");
    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa inicial")
    else {
        panic!("esperava evento de pausa")
    };
    assert!(!info.breakpoint_hit);
    handle.stop();
    handle.join();
}

#[test]
fn conditional_breakpoint_evaluates_active_local_and_false_continues() {
    let source = "funcao inicio() {\n seja mutavel contador: inteiro = 0;\n contador += 1;\n escreva(contador);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            conditional_breakpoints: vec![ConditionalBreakpoint {
                line: 3,
                condition: "contador > 0".into(),
            }],
            breakpoint_source: Some(source.to_owned()),
            breakpoint_source_revision: Some(source_revision_hash(source)),
            ..RunOptions::default()
        },
        observer,
    )
    .expect("run com breakpoint condicional");
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn conditional_breakpoint_rejects_a_different_document_revision_before_starting() {
    let source = "funcao inicio() { escreva(1); }";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let Err(diagnostics) = start_ferro_rs(
        source,
        RunOptions {
            conditional_breakpoints: vec![ConditionalBreakpoint {
                line: 1,
                condition: "verdadeiro".into(),
            }],
            breakpoint_source: Some(source.to_owned()),
            breakpoint_source_revision: Some(source_revision_hash(source).wrapping_add(1)),
            ..RunOptions::default()
        },
        observer,
    ) else {
        panic!("revisão obsoleta não deveria iniciar")
    };
    assert_eq!(diagnostics[0].code, "ferro.stale-breakpoint-condition");
    assert!(rx.try_recv().is_err());
}

#[test]
fn conditional_breakpoint_pauses_when_true() {
    let source = "funcao inicio() {\n seja contador: inteiro = 0;\n escreva(contador);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            conditional_breakpoints: vec![ConditionalBreakpoint {
                line: 3,
                condition: "contador == 0".into(),
            }],
            breakpoint_source: Some(source.to_owned()),
            breakpoint_source_revision: Some(source_revision_hash(source)),
            ..RunOptions::default()
        },
        observer,
    )
    .expect("run com condição verdadeira");
    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa condicional")
    else {
        panic!("esperava breakpoint condicional")
    };
    assert!(info.breakpoint_hit);
    assert!(info.breakpoint_condition_error.is_none());
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn invalid_conditional_breakpoint_pauses_with_error_and_recovers() {
    let source = "funcao inicio() {\n seja contador: inteiro = 0;\n escreva(contador);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            conditional_breakpoints: vec![ConditionalBreakpoint {
                line: 3,
                condition: "ausente".into(),
            }],
            breakpoint_source: Some(source.to_owned()),
            breakpoint_source_revision: Some(source_revision_hash(source)),
            ..RunOptions::default()
        },
        observer,
    )
    .expect("run com condição inválida recuperável");
    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa por erro")
    else {
        panic!("esperava pausa com diagnóstico da condição")
    };
    assert!(!info.breakpoint_hit);
    assert!(
        info.breakpoint_condition_error
            .as_deref()
            .is_some_and(|e| e.contains("ausente"))
    );
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn ferro_debugger_inspects_each_concrete_contract_implementation() {
    let source = r#"registro Caixa { valor: inteiro }
registro Bolsa { peso: inteiro }
contrato Medivel {
    funcao medir() -> inteiro;
}
implemente Medivel para Caixa {
    funcao medir(este: Caixa) -> inteiro {
        este.valor
    }
}
implemente Medivel para Bolsa {
    funcao medir(este: Bolsa) -> inteiro {
        este.peso * 2
    }
}
funcao ler<Item que implementa Medivel>(item: Item) -> inteiro {
    item.medir()
}
funcao inicio() {
    seja caixa = Caixa { valor: 42 };
    seja bolsa = Bolsa { peso: 8 };
    escreva(ler(caixa), "|", ler(bolsa));
}"#;
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![8, 13],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("programa com duas implementações depurável");

    let Event::Paused(first) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa na implementação de Caixa")
    else {
        panic!("esperava pausa na implementação de Caixa")
    };
    assert_eq!(
        first.stack.first().map(|frame| frame.function.as_str()),
        Some("Medivel.Caixa.medir")
    );
    assert!(first.variables.iter().any(|variable| {
        variable.name == "este.valor" && variable.value == "42" && variable.ty == "inteiro"
    }));

    handle.continue_run();
    let Event::Paused(second) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa na implementação de Bolsa")
    else {
        panic!("esperava pausa na implementação de Bolsa")
    };
    assert_eq!(
        second.stack.first().map(|frame| frame.function.as_str()),
        Some("Medivel.Bolsa.medir")
    );
    assert!(second.variables.iter().any(|variable| {
        variable.name == "este.peso" && variable.value == "8" && variable.ty == "inteiro"
    }));

    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn ferro_debugger_executes_vector_indexing_and_tamanho() {
    let source = "funcao inicio() {\n seja mutavel valores: vetor<inteiro> = [2, 4];\n valores[1] = 5;\n escreva(valores[0] + valores[1]);\n escreva(tamanho(valores));\n}";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "72");
}

#[test]
fn ferro_debugger_exposes_vector_elements_in_a_paused_snapshot() {
    let source =
        "funcao inicio() {\n seja valores: vetor<inteiro> = [7, 8];\n escreva(valores[0]);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![3],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("programa com vetor depurável");
    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa antes de acessar vetor")
    else {
        panic!("esperava pausa")
    };
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "valores[0]" && variable.value == "7")
    );
    assert!(
        info.variables
            .iter()
            .any(|variable| variable.name == "valores[1]" && variable.value == "8")
    );
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn ferro_debugger_localizes_vector_out_of_bounds_runtime_error() {
    let source =
        "funcao inicio() {\n seja valores: vetor<inteiro> = [7];\n escreva(valores[1]);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(source, RunOptions::default(), observer)
        .expect("programa deve iniciar antes do bounds check");
    let RunOutcome::Error { start, message, .. } = run_outcome(&rx) else {
        panic!("esperava erro de índice")
    };
    assert_eq!(start.line, 3);
    assert!(message.contains("fora do intervalo"));
    handle.join();
}

#[test]
fn ferro_vector_parameter_mutation_does_not_change_the_callers_copy() {
    let source = "funcao alterar(mutavel valores: vetor<inteiro>) -> inteiro { valores[0] = 9; retorne valores[0]; } funcao inicio() { seja mutavel original: vetor<inteiro> = [1]; escreva(alterar(original)); escreva(original[0]); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "91");
}

#[test]
fn ferro_vector_assignment_and_return_keep_independent_values() {
    let source = "funcao criar() -> vetor<inteiro> { seja mutavel valores: vetor<inteiro> = [3]; retorne valores; } funcao inicio() { seja mutavel original: vetor<inteiro> = [1, 2]; seja mutavel copia: vetor<inteiro> = original; copia[1] = 8; seja retorno: vetor<inteiro> = criar(); escreva(original[1]); escreva(copia[1]); escreva(retorno[0]); }";
    let (output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "283");
}

#[test]
fn ferro_debugger_maps_semantic_diagnostics_to_utf16_editor_spans() {
    let source = "funcao inicio() { escreva(\"🦀\"); escreva(faltante); }";
    let expected_start = source
        .split("faltante")
        .next()
        .unwrap()
        .encode_utf16()
        .count() as u32;
    let (tx, _rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let Err(diagnostics) = start_ferro_rs(source, RunOptions::default(), observer) else {
        panic!("nome ausente não deveria iniciar a VM")
    };

    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "ferro.unknown-name")
        .expect("diagnóstico de nome desconhecido");
    assert_eq!(diagnostic.start.offset, expected_start);
    assert_eq!(
        diagnostic.end.offset,
        expected_start + "faltante".encode_utf16().count() as u32
    );
}

#[test]
fn ferro_debugger_reports_type_mismatch_before_starting_the_vm() {
    let source = "funcao inicio() { seja idade: inteiro = \"dez\"; }";
    let (tx, _rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let Err(diagnostics) = start_ferro_rs(source, RunOptions::default(), observer) else {
        panic!("inicializador incompatível não deveria iniciar a VM")
    };

    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "ferro.type-mismatch")
        .expect("diagnóstico de tipos incompatíveis");
    assert_eq!(diagnostic.start.line, 1);
    assert!(diagnostic.end.offset > diagnostic.start.offset);
}

#[test]
fn ferro_debugger_shows_only_the_binding_active_in_each_scope() {
    let source = "funcao inicio() {\n seja valor: inteiro = 1;\n se (verdadeiro) {\n seja valor: inteiro = 2;\n escreva(valor);\n }\n escreva(valor);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![5, 7],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("programa com shadowing deve ser depurável");

    let Event::Paused(inner) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa interna")
    else {
        panic!("esperava pausa no bloco interno")
    };
    let visible: Vec<_> = inner
        .variables
        .iter()
        .filter(|v| v.name == "valor")
        .collect();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].value, "2");
    handle.continue_run();

    let Event::Paused(outer) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa externa")
    else {
        panic!("esperava pausa no escopo externo")
    };
    let visible: Vec<_> = outer
        .variables
        .iter()
        .filter(|v| v.name == "valor")
        .collect();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].value, "1");
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn ferro_debugger_restores_shadowed_binding_after_counted_loop() {
    let source = "funcao inicio() {\n seja mutavel i: inteiro = 9;\n para (seja mutavel i: inteiro = 0; i < 1; i += 1) {\n escreva(i);\n }\n escreva(i);\n}";
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![4, 6],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("laço com binding sombreado deve ser depurável");

    for expected in ["0", "9"] {
        let Event::Paused(info) = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("pausa no laço ou depois dele")
        else {
            panic!("esperava breakpoint")
        };
        let visible: Vec<_> = info.variables.iter().filter(|v| v.name == "i").collect();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].value, expected);
        handle.continue_run();
    }
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn ferro_debugger_reuses_typed_input_channel_without_repeating_pause() {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let source = "funcao inicio() {\n seja mutavel resposta: inteiro = 0;\n leia(resposta);\n escreva(resposta);\n}";
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![3],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("compilar e iniciar depuração");

    let Event::Paused(_) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("breakpoint antes de leia")
    else {
        panic!("esperava pausa")
    };
    handle.continue_run();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5))
            .expect("pedido de entrada"),
        Event::Input("inteiro")
    );
    handle.send_input("42".into());
    let mut output = String::new();
    loop {
        match rx
            .recv_timeout(Duration::from_secs(5))
            .expect("evento final")
        {
            Event::Output(text) => output.push_str(&text),
            Event::Finished(RunOutcome::Finished) => break,
            Event::Finished(other) => panic!("resultado inesperado: {other:?}"),
            Event::Paused(_) => panic!("não deve repetir a pausa ao aguardar leia"),
            Event::Input(_) => panic!("não deve repetir a solicitação de entrada"),
        }
    }
    assert_eq!(output, "42");
    handle.join();
}

#[test]
fn ferro_debugger_pause_reports_hir_node_and_bytecode_offset() {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        "funcao inicio() { escreva(leia()); }",
        RunOptions {
            breakpoints: vec![1],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("iniciar debugger com breakpoint no leia");

    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa no leia")
    else {
        panic!("esperava pausa no leia")
    };
    let mapping = info.mapping.expect("pausa deve trazer o mapeamento");
    assert_eq!(mapping.hir_node, "Read");
    assert!(mapping.bytecode_offset < u32::MAX);
    assert_eq!(mapping.hir_start.line, mapping.hir_end.line);

    handle.continue_run();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5))
            .expect("pedido de entrada"),
        Event::Input("cadeia")
    );
    handle.send_input("Ada".into());
    let mut output = String::new();
    loop {
        match rx
            .recv_timeout(Duration::from_secs(5))
            .expect("evento final")
        {
            Event::Output(text) => output.push_str(&text),
            Event::Finished(RunOutcome::Finished) => break,
            Event::Finished(other) => panic!("resultado inesperado: {other:?}"),
            Event::Paused(_) => panic!("não deve repetir a pausa ao aguardar leia"),
            Event::Input(_) => panic!("não deve repetir a solicitação de entrada"),
        }
    }
    assert_eq!(output, "Ada");
    handle.join();
}

#[test]
fn ferro_debugger_applies_string_memory_limit_to_chain_input() {
    const STRING_LIMIT: usize = 16 * 1024 * 1024;
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        "funcao inicio() {\n seja mutavel texto: cadeia = \"\";\n leia(texto);\n}",
        RunOptions::default(),
        observer,
    )
    .expect("iniciar debugger com leitura de cadeia");

    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5))
            .expect("pedido de entrada"),
        Event::Input("cadeia")
    );
    handle.send_input("x".repeat(STRING_LIMIT + 1));

    assert_eq!(
        run_outcome(&rx),
        RunOutcome::RuntimeLimit {
            reason: ferro_service::RunLimitReason::StringMemory,
        }
    );
    handle.join();
}

#[test]
fn ferro_vm_debug_output_matches_generated_rust_for_core_statements() {
    if !ferro_service::rust_toolchain_available() {
        eprintln!("rustc indisponível; teste diferencial ignorado neste ambiente");
        return;
    }
    let sources = [
        (
            "funcao inicio() {\n seja mutavel total: inteiro = 0;\n para (seja mutavel n: inteiro = 1; n <= 4; n += 1) {\n total += n;\n }\n se (total == 10 && verdadeiro) {\n escreva(total);\n } senao {\n escreva(0);\n }\n}",
            "10",
        ),
        (
            "funcao inicio() { escreva(2147483647 + 1); }",
            "-2147483648",
        ),
        (
            "funcao inicio() { escreva(\"Olá \" + \"Rust\"); }",
            "Olá Rust",
        ),
        (
            "funcao inicio() {\n seja mutavel n: inteiro = 0;\n enquanto (n < 3) {\n n += 1;\n se (n == 2) { continue; }\n escreva(n);\n }\n}",
            "13",
        ),
        (
            "funcao inicio() { se (falso && verdadeiro) { escreva(1); } senao { escreva(2); } }",
            "2",
        ),
        (
            "funcao repetir(texto: cadeia) -> cadeia { retorne texto + texto; } funcao inicio() { seja original: cadeia = \"oi\"; escreva(repetir(original)); escreva(original); }",
            "oioioi",
        ),
        (
            "funcao fatorial(n: inteiro) -> inteiro { se (n <= 1) { retorne 1; } senao { retorne n * fatorial(n - 1); } } funcao inicio() { escreva(fatorial(5)); }",
            "120",
        ),
        (
            "registro Pessoa { nome: cadeia } enum Mensagem { Texto(cadeia) } funcao inicio() { seja nome: cadeia = \"Ana\"; seja pessoa: Pessoa = Pessoa { nome: nome }; escreva(nome); escreva(pessoa.nome); seja texto: cadeia = \"oi\"; seja mensagem: Mensagem = Mensagem::Texto(texto); escreva(texto); escolha mensagem { caso Mensagem::Texto(conteudo) => { escreva(conteudo); } } }",
            "AnaAnaoioi",
        ),
        (
            "registro Estado { valor: inteiro } enum Envelope { Dados(Estado) } funcao inicio() { seja mutavel original: Estado = Estado { valor: 1 }; seja envelope: Envelope = Envelope::Dados(original); original.valor = 2; escolha envelope { caso Envelope::Dados(estado) => { escreva(estado.valor); } } escreva(original.valor); }",
            "12",
        ),
    ];
    for (source, expected) in sources {
        let generated = ferro_service::run_ferro_rs(source).expect("compilar Rust gerado");
        let ferro_service::FerroRustRunResult::Executed {
            stdout,
            exit_code: Some(0),
            ..
        } = generated
        else {
            panic!("Rust gerado não concluiu: {generated:?}");
        };
        let (vm_output, outcome) = run_vm_to_output(source);
        assert_eq!(outcome, RunOutcome::Finished);
        assert_eq!(stdout, expected);
        assert_eq!(vm_output, stdout);
    }
}

#[test]
fn ferro_vm_and_generated_rust_match_across_binary_operator_families() {
    if !ferro_service::rust_toolchain_available() {
        eprintln!("rustc indisponível; teste diferencial ignorado neste ambiente");
        return;
    }
    let cases = [
        (
            "funcao inicio() { escreva(7 - 10); escreva(\"|\"); escreva(4 * 3); escreva(\"|\"); escreva(20 / 3); escreva(\"|\"); escreva(20 % 3); }",
            "-3|12|6|2",
        ),
        (
            "funcao inicio() { seja mutavel valor: inteiro = 15; valor -= 4; valor *= 2; valor /= 3; valor %= 4; escreva(valor); }",
            "3",
        ),
        ("funcao inicio() { escreva(1.5 + 2.25); }", "3.75"),
        (
            "funcao inicio() { se (\"Ferro\" == \"Ferro\" && \"x\" != \"y\") { escreva(\"strings\"); } senao { escreva(\"mismatch\"); } }",
            "strings",
        ),
        (
            "funcao inicio() { se (2 < 3 && 3 <= 3 && 4 > 3 && 4 >= 4 && 5 == 5 && 5 != 6) { escreva(\"comparisons\"); } senao { escreva(\"mismatch\"); } }",
            "comparisons",
        ),
        (
            "funcao inicio() { se (verdadeiro || 1 / 0 == 0) { escreva(\"or\"); } se (falso && 1 / 0 == 0) { escreva(\"mismatch\"); } se (!falso) { escreva(\"|and\"); } }",
            "or|and",
        ),
    ];

    for (source, expected) in cases {
        let generated = ferro_service::run_ferro_rs(source).expect("compilar Rust gerado");
        let ferro_service::FerroRustRunResult::Executed {
            stdout,
            exit_code: Some(0),
            ..
        } = generated
        else {
            panic!("Rust gerado não concluiu: {generated:?}");
        };
        let (vm_output, outcome) = run_vm_to_output(source);
        assert_eq!(outcome, RunOutcome::Finished);
        assert_eq!(stdout, expected);
        assert_eq!(vm_output, stdout);
    }
}

#[test]
fn ferro_vm_and_generated_rust_match_chained_senao_se_with_three_branches() {
    if !ferro_service::rust_toolchain_available() {
        eprintln!("rustc indisponível; teste diferencial ignorado neste ambiente");
        return;
    }
    let source = "funcao classificar(valor: inteiro) -> inteiro { se (valor < 0) { retorne 1; } senao se (valor == 0) { retorne 2; } senao { retorne 3; } } funcao inicio() { escreva(classificar(-1)); escreva(classificar(0)); escreva(classificar(1)); }";
    let generated = ferro_service::run_ferro_rs(source).expect("compilar Rust gerado");
    let ferro_service::FerroRustRunResult::Executed {
        stdout,
        exit_code: Some(0),
        ..
    } = generated
    else {
        panic!("Rust gerado não concluiu: {generated:?}");
    };
    let (vm_output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(stdout, "123");
    assert_eq!(vm_output, stdout);
}

#[test]
fn ferro_debugger_locates_invalid_characters_outside_the_supported_subset() {
    let source = "funcao inicio() { escreva(6 @ 3); }";
    let (tx, _rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let Err(diagnostics) = start_ferro_rs(source, RunOptions::default(), observer) else {
        panic!("caractere inválido não faz parte da gramática .fer")
    };
    let at_pos = source.find('@').unwrap() as u32;
    assert_eq!(diagnostics[0].code, "ferro.invalid-character");
    assert_eq!(diagnostics[0].start.offset, at_pos);
    assert_eq!(diagnostics[0].end.offset, at_pos + 1);
}

#[test]
fn ferro_vm_and_generated_rust_match_on_bitwise_shifts_and_choose_wildcard() {
    if !ferro_service::rust_toolchain_available() {
        eprintln!("rustc indisponível; teste diferencial ignorado neste ambiente");
        return;
    }
    let source = r#"
enum Modo { A, B, C }
funcao inicio() {
    seja mutavel v: inteiro = (6 & 3) | (1 << 3);
    v ^= 3;
    v &= 15;
    v |= 4;
    seja r: inteiro = (~0) + (v >> 1);
    seja m: Modo = Modo::C;
    escolha m {
        caso Modo::A => { escreva("A:", r); }
        caso _ => { escreva("OUTRO:", v, ":", r); }
    }
}
"#;
    let generated = ferro_service::run_ferro_rs(source).expect("compilar Rust gerado");
    let ferro_service::FerroRustRunResult::Executed {
        stdout,
        exit_code: Some(0),
        ..
    } = generated
    else {
        panic!("Rust gerado não concluiu: {generated:?}");
    };
    let (vm_output, outcome) = run_vm_to_output(source);
    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(stdout, "OUTRO:13:5");
    assert_eq!(vm_output, stdout);
}

#[test]
fn ferro_vm_and_generated_rust_agree_on_division_failure_source_line() {
    if !ferro_service::rust_toolchain_available() {
        eprintln!("rustc indisponível; teste diferencial ignorado neste ambiente");
        return;
    }
    let source = "funcao inicio() {\n seja mutavel zero: inteiro = 0;\n escreva(1 / zero);\n}";
    let generated = ferro_service::run_ferro_rs(source).expect("executar Rust gerado");
    assert!(matches!(
        generated,
        ferro_service::FerroRustRunResult::Executed { exit_code: Some(code), .. } if code != 0
    ));
    let (_, outcome) = run_vm_to_output(source);
    let RunOutcome::Error { start, .. } = outcome else {
        panic!("VM devia informar erro de execução: {outcome:?}");
    };
    assert_eq!(start.line, 3);
}

#[test]
fn ferro_debugger_stop_interrupts_a_waiting_read() {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        "funcao inicio() {\n seja mutavel valor: inteiro = 0;\n leia(valor);\n}",
        RunOptions::default(),
        observer,
    )
    .expect("iniciar debugger");
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5))
            .expect("pedido de entrada"),
        Event::Input("inteiro")
    );
    handle.stop();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5))
            .expect("resultado interrompido"),
        Event::Finished(RunOutcome::Stopped)
    );
    handle.join();
}

#[test]
fn ferro_debugger_returns_typed_output_string_and_active_time_limits() {
    let cases = [
        (
            "funcao inicio() { enquanto (verdadeiro) { escreva(\"x\"); } }",
            ferro_service::RunLimitReason::Output,
        ),
        (
            "funcao inicio() { seja mutavel texto: cadeia = \"\"; enquanto (verdadeiro) { texto += \"x\"; } }",
            ferro_service::RunLimitReason::StringMemory,
        ),
        (
            "funcao inicio() { enquanto (verdadeiro) { } }",
            ferro_service::RunLimitReason::Time,
        ),
    ];
    for (source, expected) in cases {
        let (tx, rx) = mpsc::channel();
        let observer = Arc::new(Recorder(Mutex::new(tx)));
        let handle = start_ferro_rs(source, RunOptions::default(), observer)
            .expect("iniciar programa Ferro");
        assert_eq!(
            run_outcome(&rx),
            RunOutcome::RuntimeLimit { reason: expected },
            "limite esperado: {expected:?}"
        );
        handle.join();
    }
}

#[test]
fn ferro_debugger_excludes_pause_and_input_wait_from_runtime_budget() {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        "funcao inicio() {\n escreva(42);\n}",
        RunOptions {
            breakpoints: vec![2],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("iniciar debugger");
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5)).expect("breakpoint"),
        Event::Paused(_)
    ));
    std::thread::sleep(Duration::from_millis(3_100));
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();

    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_ferro_rs(
        "funcao inicio() {\n seja mutavel valor: inteiro = 0;\n leia(valor);\n escreva(valor);\n}",
        RunOptions::default(),
        observer,
    )
    .expect("iniciar debugger");
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5))
            .expect("pedido de leia"),
        Event::Input("inteiro")
    );
    std::thread::sleep(Duration::from_millis(3_100));
    handle.send_input("42".into());
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}

#[test]
fn ferro_debugger_executes_in_vm_and_publishes_real_variables() {
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let source =
        "funcao inicio() {\n seja mutavel idade: inteiro = 16;\n idade += 1;\n escreva(idade);\n}";
    let handle = start_ferro_rs(
        source,
        RunOptions {
            breakpoints: vec![3],
            ..RunOptions::default()
        },
        observer,
    )
    .expect("compilar e iniciar depuração");

    let Event::Paused(info) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa inicial")
    else {
        panic!("esperava evento de pausa")
    };
    assert!(info.breakpoint_hit);
    assert_eq!(info.stack[0].function, "inicio");
    assert_eq!(
        info.variables
            .iter()
            .find(|v| v.name == "idade")
            .unwrap()
            .value,
        "16"
    );
    handle.step_over();
    let Event::Paused(after_step) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa após avanço")
    else {
        panic!("esperava uma pausa após step over")
    };
    assert!(!after_step.breakpoint_hit);
    assert_eq!(after_step.position.line, 4);
    assert_eq!(
        after_step
            .variables
            .iter()
            .find(|v| v.name == "idade")
            .unwrap()
            .value,
        "17"
    );
    handle.continue_run();

    let mut output = String::new();
    loop {
        match rx
            .recv_timeout(Duration::from_secs(5))
            .expect("evento final")
        {
            Event::Output(text) => output.push_str(&text),
            Event::Finished(RunOutcome::Finished) => break,
            Event::Finished(other) => panic!("resultado inesperado: {other:?}"),
            Event::Paused(_) => panic!("pausa inesperada"),
            Event::Input(_) => panic!("entrada inesperada"),
        }
    }
    assert_eq!(output, "17");
    handle.join();
}

#[test]
fn ferro_vm_run_confines_arquivos_to_the_program_folder() {
    let folder = std::env::temp_dir().join(format!("ferro-ferro-vm-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();

    let source = r#"
funcao gravar() -> Resultado<logico, cadeia> {
    seja _ok: logico = Arquivos.escrever_texto("saida.txt", "ola")?;
    retorne Resultado::Ok(verdadeiro);
}

funcao inicio() {
    escolha gravar() {
        caso Resultado::Ok(_v) => {
            escreva("gravado");
        }
        caso Resultado::Erro(e) => {
            escreva("erro=", e);
        }
    }
}
"#;
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let options = RunOptions {
        working_dir: Some(folder.clone()),
        ..RunOptions::default()
    };
    let _handle = start_ferro_rs(source, options, observer).expect("iniciar VM");
    let mut output = String::new();
    let outcome = loop {
        match rx
            .recv_timeout(Duration::from_secs(5))
            .expect("evento da VM")
        {
            Event::Output(text) => output.push_str(&text),
            Event::Finished(outcome) => break outcome,
            Event::Paused(_) => panic!("não havia ponto de parada"),
            Event::Input(_) => panic!("não havia leia"),
        }
    };

    assert_eq!(outcome, RunOutcome::Finished);
    assert_eq!(output, "gravado");
    assert_eq!(
        std::fs::read_to_string(folder.join("saida.txt")).unwrap(),
        "ola"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

struct EmptyHost;

impl Host for EmptyHost {}

#[test]
fn breakpoint_in_another_source_reports_its_file() {
    let sources = BTreeMap::from([
        (
            SourceId(0),
            (
                "App/app.fer".to_owned(),
                "funcao inicio() { escreva(0); }".to_owned(),
            ),
        ),
        (
            SourceId(3),
            (
                "Regras/regras.fer".to_owned(),
                "funcao calcular() -> inteiro { retorne 7; }\nfuncao inicio() { escreva(calcular()); }"
                    .to_owned(),
            ),
        ),
    ]);
    let options = LowerOptions {
        source_id: SourceId(3),
        ..LowerOptions::default()
    };
    let program = lower_with(&sources[&SourceId(3)].1, &options).expect("fonte válida");
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_programa_with_host(
        &sources,
        &program,
        &[(SourceId(3), 1)],
        RunOptions::default(),
        observer,
        |_| Box::new(EmptyHost),
    )
    .expect("programa com várias fontes deve depurar");

    let Event::Paused(paused) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa na função de Regras/regras.fer")
    else {
        panic!("esperava pausa")
    };
    assert_eq!(paused.file.as_deref(), Some("Regras/regras.fer"));
    assert!(
        paused
            .stack
            .iter()
            .any(|frame| frame.file.as_deref() == Some("Regras/regras.fer"))
    );
    assert_eq!(paused.position.line, 1);

    // Troca os pontos de parada em ambas as fontes; só a fonte 3 tem código.
    handle.set_breakpoints_in_sources(&[(SourceId(0), 1), (SourceId(3), 2)]);
    handle.continue_run();
    let Event::Paused(next) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("pausa na linha 2 de Regras/regras.fer")
    else {
        panic!("esperava nova pausa")
    };
    assert_eq!(next.file.as_deref(), Some("Regras/regras.fer"));
    assert_eq!(next.position.line, 2);
    handle.stop();
    handle.join();
}

#[test]
fn conditional_breakpoint_uses_source_id_when_files_have_identical_text() {
    let source = "funcao inicio() {\n seja valor = 1;\n escreva(valor);\n}";
    let sources = BTreeMap::from([
        (SourceId(0), ("A/app.fer".to_owned(), source.to_owned())),
        (SourceId(3), ("B/app.fer".to_owned(), source.to_owned())),
    ]);
    let program = lower_with(
        source,
        &LowerOptions {
            source_id: SourceId(3),
            ..LowerOptions::default()
        },
    )
    .expect("fonte válida");
    let (tx, rx) = mpsc::channel();
    let observer = Arc::new(Recorder(Mutex::new(tx)));
    let handle = start_programa_with_host(
        &sources,
        &program,
        &[],
        RunOptions {
            conditional_breakpoints: vec![ferro_service::ConditionalBreakpoint {
                line: 3,
                condition: "valor == 1".to_owned(),
            }],
            breakpoint_source: Some(source.to_owned()),
            breakpoint_source_revision: Some(ferro_service::source_revision_hash(source)),
            breakpoint_source_id: Some(SourceId(3)),
            ..RunOptions::default()
        },
        observer,
        |_| Box::new(EmptyHost),
    )
    .expect("programa com fontes iguais deve associar condição pela identidade");

    let Event::Paused(paused) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("condição deve pausar na fonte selecionada")
    else {
        panic!("esperava pausa")
    };
    assert_eq!(paused.file.as_deref(), Some("B/app.fer"));
    handle.continue_run();
    assert_eq!(run_outcome(&rx), RunOutcome::Finished);
    handle.join();
}
