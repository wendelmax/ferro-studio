//! `Vm::with_game_window`: o modo gráfico de um projeto de jogo abre com o
//! título e o tamanho do `<Janela>` do manifesto.
#![cfg(feature = "stdlib")]

use std::cell::RefCell;
use std::rc::Rc;

use ferro_vm::graphics::WindowCommand;
use ferro_vm::{BufferIo, Host, Vm};

#[derive(Default)]
struct Registro {
    aberturas: Vec<(i32, i32)>,
    comandos: Vec<WindowCommand>,
}

struct Anotador(Rc<RefCell<Registro>>);

impl Host for Anotador {
    fn graphics_open(&mut self, width: i32, height: i32) -> Result<(), String> {
        self.0.borrow_mut().aberturas.push((width, height));
        Ok(())
    }
    fn graphics_window(&mut self, command: WindowCommand) -> Result<(), String> {
        self.0.borrow_mut().comandos.push(command);
        Ok(())
    }
}

fn rodar(source: &str, janela: Option<(&str, i32, i32)>) -> Registro {
    let program = ferro_frontend::lower(source).expect("compila");
    let module = ferro_bytecode::compile_ferro(&program).expect("bytecode");
    let registro = Rc::new(RefCell::new(Registro::default()));
    let mut io = BufferIo::new("");
    let mut vm = Vm::new(&module, &mut io).with_host(Box::new(Anotador(Rc::clone(&registro))));
    if let Some((titulo, largura, altura)) = janela {
        vm = vm.with_game_window(titulo, largura, altura);
    }
    vm.run().expect("roda");
    drop(vm);
    Rc::try_unwrap(registro).ok().unwrap().into_inner()
}

const ABRIR: &str = "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n}\n";

#[test]
fn janela_do_jogo_define_titulo_e_tamanho() {
    let registro = rodar(ABRIR, Some(("Aventura", 1024, 768)));
    assert_eq!(registro.aberturas, [(1024, 768)]);
    assert_eq!(registro.comandos, [WindowCommand::Title("Aventura".into())]);
}

#[test]
fn sem_projeto_de_jogo_a_janela_e_a_padrao() {
    let registro = rodar(ABRIR, None);
    assert_eq!(registro.aberturas, [(640, 480)]);
    assert!(registro.comandos.is_empty());
}

#[test]
fn o_programa_ainda_pode_mudar_a_janela() {
    let source = "funcao inicio() {\n    Graficos.iniciar_modo_grafico(verdadeiro);\n    Graficos.definir_dimensoes_janela(320, 200);\n}\n";
    let registro = rodar(source, Some(("Aventura", 1024, 768)));
    assert_eq!(registro.aberturas, [(1024, 768)]);
    assert!(registro.comandos.contains(&WindowCommand::Resize {
        width: 320,
        height: 200
    }));
}
