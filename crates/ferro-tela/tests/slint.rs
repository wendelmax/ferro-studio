use ferro_tela::codebehind::screen_type;
use ferro_tela::parse;
use ferro_tela::slint::{DataField, DataRecord, DataType, export};

fn slint(design: &str, data: Option<&DataRecord>) -> String {
    let document = parse(design).unwrap();
    let (screen, _) = screen_type(&document);
    export(&document, &screen, data)
}

#[test]
fn contador_vira_componente_com_dados_e_callback() {
    let design = r#"<!-- Contador: um botão soma 1 e o rótulo mostra a contagem com {dados.contagem}. -->
<Janela
    Nome="JanelaPrincipal"
    Titulo="Contador"
    Largura="260"
    Altura="140"
    Dados="Estado"
    Formato="1">
    <Pilha Margem="16" Espaco="12">
        <Rotulo Nome="lblContagem" Texto="Contagem: {dados.contagem}" />
        <Botao Nome="btnInc" Texto="+1" AoClicar="btnInc_clicar" />
    </Pilha>
    <DadosExemplo contagem="3" />
</Janela>"#;
    let data = DataRecord {
        name: "Estado".into(),
        fields: vec![DataField {
            name: "contagem".into(),
            ty: DataType::Int,
        }],
    };
    let out = slint(design, Some(&data));
    println!("{out}");
    assert!(
        out.contains("export struct Estado {\n    contagem: int,\n}"),
        "{out}"
    );
    assert!(
        out.contains("export component JanelaPrincipal inherits Window {"),
        "{out}"
    );
    assert!(
        out.contains("    title: root.JanelaPrincipal-titulo;"),
        "{out}"
    );
    assert!(
        out.contains("    in-out property <string> JanelaPrincipal-titulo: \"Contador\";"),
        "{out}"
    );
    assert!(
        out.contains("    width: root.JanelaPrincipal-largura * 1px;"),
        "{out}"
    );
    assert!(
        out.contains("    in-out property <int> JanelaPrincipal-largura: 260;"),
        "{out}"
    );
    assert!(out.contains("    in-out property <Estado> dados;"), "{out}");
    assert!(out.contains("    callback btnInc_clicar();"), "{out}");
    assert!(out.contains("VerticalLayout {"), "{out}");
    assert!(out.contains("lblContagem := Text {"), "{out}");
    assert!(
        out.contains("text: \"Contagem: \\{root.dados.contagem}\";"),
        "{out}"
    );
    assert!(out.contains("btnInc := Button {"), "{out}");
    assert!(
        out.contains("clicked => { root.btnInc_clicar(); }"),
        "{out}"
    );
    assert!(
        !out.contains("DadosExemplo") && !out.contains("contagem: 3"),
        "exemplos do designer não são exportados"
    );
    // O texto vinculado do rótulo é só lido pelo adaptador.
    assert!(
        out.contains(
            "out property <string> lblContagem-texto: \"Contagem: \\{root.dados.contagem}\";"
        ),
        "{out}"
    );
    assert!(
        out.contains("in-out property <bool> btnInc-habilitado: true;"),
        "{out}"
    );
}

#[test]
fn posicao_livre_controles_de_entrada_e_mao_dupla() {
    let design = r#"<Janela Nome="J" Titulo="Cadastro" Largura="300" Altura="200" Dados="Pessoa">
    <CaixaTexto Nome="txtNome" X="8" Y="8" Texto="{dados.nome}" TextoVazio="Seu nome" AoAlterar="txtNome_alterar" />
    <CaixaTexto Nome="txtSenha" X="8" Y="44" Senha="verdadeiro" />
    <Combo Nome="cmb" X="8" Y="80" Selecionado="{dados.opcao}"><Item>A "x"</Item><Item>B</Item></Combo>
    <Lista Nome="lst" X="160" Y="8" />
    <Temporizador Nome="relogio" Intervalo="500" Ativo="verdadeiro" AoDisparar="relogio_disparar" />
</Janela>
"#;
    let data = DataRecord {
        name: "Pessoa".into(),
        fields: vec![
            DataField {
                name: "nome".into(),
                ty: DataType::String,
            },
            DataField {
                name: "opcao".into(),
                ty: DataType::Int,
            },
        ],
    };
    let out = slint(design, Some(&data));
    assert!(out.contains("txtNome := LineEdit {"), "{out}");
    assert!(out.contains("x: root.txtNome-x * 1px;"), "{out}");
    assert!(out.contains("text <=> root.dados.nome;"), "{out}");
    assert!(
        out.contains("placeholder-text: root.txtNome-texto-vazio;"),
        "{out}"
    );
    assert!(
        out.contains("in-out property <string> txtNome-texto-vazio: \"Seu nome\";"),
        "{out}"
    );
    assert!(
        out.contains("edited(text) => { root.txtNome_alterar(); }"),
        "{out}"
    );
    assert!(out.contains("text <=> root.txtSenha-texto;"), "{out}");
    assert!(out.contains("input-type: password;"), "{out}");
    assert!(out.contains("current-index <=> root.dados.opcao;"), "{out}");
    assert!(
        out.contains("in-out property <[string]> cmb-itens: [\"A \\\"x\\\"\", \"B\"];"),
        "{out}"
    );
    assert!(out.contains("model: root.lst-itens-lista;"), "{out}");
    assert!(out.contains("relogio := Timer {"), "{out}");
    assert!(
        out.contains("interval: root.relogio-intervalo * 1ms;"),
        "{out}"
    );
    assert!(
        out.contains("in-out property <bool> relogio-ativo: true;"),
        "{out}"
    );
    assert!(
        out.contains("triggered => { root.relogio_disparar(); }"),
        "{out}"
    );
}

#[test]
fn rotulo_associado_define_nome_acessivel_do_controle() {
    let out = slint(
        r#"<Janela Nome="J" Titulo="T" Largura="200" Altura="100">
    <Rotulo Texto="Nome completo" Para="txtNome" />
    <CaixaTexto Nome="txtNome" TextoVazio="Digite seu nome" />
</Janela>"#,
        None,
    );

    assert!(
        out.contains("accessible-label: \"Nome completo\";"),
        "{out}"
    );
}

#[test]
fn descricao_explicita_tem_precedencia_sobre_rotulo_associado() {
    let out = slint(
        r#"<Janela Nome="J" Titulo="T" Largura="200" Altura="100">
    <Rotulo Texto="Nome" Para="txtNome" />
    <CaixaTexto Nome="txtNome" Descricao="Seu nome completo" />
</Janela>"#,
        None,
    );

    assert!(
        out.contains("accessible-label: root.txtNome-descricao;"),
        "{out}"
    );
    assert!(!out.contains("accessible-label: \"Nome\";"), "{out}");
}

#[test]
fn grade_e_encaixe_viram_layouts() {
    let design = r#"<Janela Nome="J" Titulo="T" Largura="300" Altura="200">
    <Encaixe>
        <Rotulo Texto="Topo" Encaixar="Cima" />
        <Grade Linhas="Auto,*" Colunas="100,*" Espaco="4">
            <Rotulo Texto="Nome" Linha="0" Coluna="0" />
            <Rotulo Texto="Valor \{literal\}" Linha="1" Coluna="1" />
        </Grade>
    </Encaixe>
</Janela>
"#;
    let out = slint(design, None);
    assert!(
        !out.contains("property <") || !out.contains("dados"),
        "sem Dados não há propriedade dados"
    );
    let topo = out.find("text: \"Topo\";").unwrap();
    let grade = out.find("GridLayout {").unwrap();
    assert!(topo < grade, "o filho de cima vem antes do resto: {out}");
    assert!(out.contains("spacing: 4px;"), "{out}");
    assert!(
        out.contains("row: 1;\n") && out.contains("col: 1;\n"),
        "{out}"
    );
    assert!(
        out.contains("text: \"Valor {literal}\";"),
        "chave literal vira chave comum no Slint: {out}"
    );
}

#[test]
fn botoes_de_opcao_do_mesmo_grupo_se_desmarcam() {
    let design = r#"<Janela Nome="J" Titulo="T" Largura="300" Altura="200">
    <BotaoOpcao Nome="opA" X="8" Y="8" Texto="A" Grupo="g" Marcado="verdadeiro" AoAlterar="opA_alterar" />
    <BotaoOpcao X="8" Y="40" Texto="B" Grupo="g" />
    <BotaoOpcao Nome="opC" X="8" Y="72" Texto="C" Grupo="outro" />
</Janela>
"#;
    let out = slint(design, None);
    assert!(out.contains("opA := CheckBox {"), "{out}");
    assert!(
        out.contains("opcao-1 := CheckBox {"),
        "botão sem nome ganha id: {out}"
    );
    assert!(
        out.contains(
            "if self.checked { opcao-1.checked = false; }\n            root.opA_alterar();"
        ),
        "{out}"
    );
    assert!(
        out.contains("if self.checked { opA.checked = false; }"),
        "{out}"
    );
    assert!(
        !out.contains("opC.checked = false"),
        "outro grupo não muda: {out}"
    );
    assert!(out.contains("callback opA_alterar();"), "{out}");
}

#[test]
fn controles_da_fase_1_viram_widgets_do_slint() {
    let design = r#"<Janela Nome="J" Titulo="T" Largura="300" Altura="200">
    <Deslizante Nome="sld" X="0" Y="0" Valor="{dados.volume}" AoAlterar="mudou" />
    <CaixaNumero Nome="num" X="0" Y="30" Minimo="1" Maximo="9" />
    <BarraProgresso X="0" Y="60" Valor="{dados.volume}" />
    <Grupo Titulo="Notas" X="0" Y="90" Largura="200" Altura="100">
        <CaixaTexto Nome="txt" Multilinha="verdadeiro" X="4" Y="4" />
    </Grupo>
</Janela>"#;
    let data = DataRecord {
        name: "Estado".into(),
        fields: vec![DataField {
            name: "volume".into(),
            ty: DataType::Int,
        }],
    };
    let out = slint(design, Some(&data));
    // O Slider guarda float: a propriedade do controle é float, e o vínculo
    // com um campo inteiro vai e volta pelo evento.
    assert!(
        out.contains("out property <float> sld-valor: root.dados.volume;"),
        "{out}"
    );
    assert!(
        out.contains("changed(value) => { root.dados.volume = value.round(); root.mudou(); }"),
        "{out}"
    );
    assert!(out.contains("num := SpinBox {"), "{out}");
    assert!(out.contains("minimum: root.num-minimo;"), "{out}");
    assert!(
        out.contains("progress: (root.dados.volume) / 100;"),
        "{out}"
    );
    assert!(out.contains("GroupBox {\n        x: 0px;"), "{out}");
    assert!(out.contains("txt := TextEdit {"), "{out}");
}
