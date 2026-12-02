use ferro_tela::scene::{analyze_scene, format_scene_source};

const SCENE: &str = r#"<Cena Nome="Fase1" Largura="800" Altura="600" Formato="1">
    <Objeto Nome="jogador" Tipo="Imagem" Recurso="nave" X="320" Y="300" Largura="48" Altura="32">
        <Propriedade Nome="vida" Tipo="inteiro" Valor="3" />
    </Objeto>
</Cena>
"#;

#[test]
fn analisa_cena_e_expoe_propriedades_tipadas_sem_gerar_codigo_fer() {
    let analysis = analyze_scene(SCENE, Some(&["nave".into()]));
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let scene = analysis.scene.unwrap();
    assert_eq!(scene.name, "Fase1");
    assert_eq!((scene.width, scene.height), (800, 600));
    assert_eq!(scene.objects[0].name, "jogador");
    assert_eq!(scene.objects[0].image.as_deref(), Some("nave"));
    assert_eq!(scene.objects[0].properties[0].name, "vida");
    assert_eq!(scene.objects[0].properties[0].kind, "inteiro");
    assert_eq!(scene.objects[0].properties[0].value, "3");
}

#[test]
fn cena_formata_em_markup_canonico_e_preserva_atributos_de_jogo() {
    let formatted = format_scene_source(SCENE).unwrap();
    assert!(formatted.contains("<Propriedade Nome=\"vida\" Tipo=\"inteiro\" Valor=\"3\" />"));
    let again = format_scene_source(&formatted).unwrap();
    assert_eq!(formatted, again);
}

#[test]
fn texto_do_objeto_visual_e_aceito_pelo_formato() {
    let source = r#"<Cena Nome="Fase1" Largura="100" Altura="100">
    <Objeto Nome="titulo" Tipo="Texto" Texto="Olá, mundo" X="4" Y="8" Largura="80" Altura="20" />
</Cena>"#;
    let analysis = analyze_scene(source, None);

    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    assert_eq!(
        analysis.scene.unwrap().objects[0].text.as_deref(),
        Some("Olá, mundo")
    );
}

#[test]
fn cena_diagnostica_nome_duplicado_recurso_ausente_e_objeto_fora_do_palco() {
    let source = r#"<Cena Nome="Fase1" Largura="100" Altura="100" Formato="1">
    <Objeto Nome="nave" Tipo="Imagem" Recurso="desconhecido" X="95" Y="20" Largura="20" Altura="20" />
    <Objeto Nome="nave" Tipo="Retangulo" X="0" Y="0" Largura="10" Altura="10" />
</Cena>
"#;
    let analysis = analyze_scene(source, Some(&[]));
    let codes: Vec<&str> = analysis.diagnostics.iter().map(|d| d.code).collect();
    assert!(codes.contains(&"scene.duplicate-object"), "{codes:?}");
    assert!(codes.contains(&"scene.missing-resource"), "{codes:?}");
    assert!(codes.contains(&"scene.object-outside-stage"), "{codes:?}");
}

#[test]
fn grupos_de_lista_exigem_esquema_de_propriedades_identico() {
    let source = r#"<Cena Nome="Fase1" Largura="100" Altura="100" Formato="1">
    <Objeto Nome="moeda1" Tipo="Elipse" Lista="moedas" X="10" Y="10" Largura="8" Altura="8" />
    <Objeto Nome="moeda2" Tipo="Elipse" Lista="moedas" X="20" Y="10" Largura="8" Altura="8">
        <Propriedade Nome="valor" Tipo="inteiro" Valor="1" />
    </Objeto>
</Cena>
"#;
    let analysis = analyze_scene(source, Some(&[]));
    assert!(
        analysis
            .diagnostics
            .iter()
            .any(|d| d.code == "scene.inconsistent-list"),
        "{:?}",
        analysis.diagnostics
    );
}
