//! Biblioteca de recursos: sprites e sons feitos para o Ferro Studio
//! (`scripts/gerar_biblioteca.py`), que o aluno copia para `recursos/` do
//! projeto. Os exemplos de jogo que usam sprites e sons levam os arquivos
//! daqui. O índice com nome e descrição de cada item está em
//! `assets/biblioteca/biblioteca.json`.

/// Arquivo da biblioteca: caminho (`sprites/nave_azul.png`) e conteúdo.
pub const FILES: &[(&str, &[u8])] = &[
    (
        "sprites/nave_azul.png",
        include_bytes!("../assets/biblioteca/sprites/nave_azul.png"),
    ),
    (
        "sprites/nave_vermelha.png",
        include_bytes!("../assets/biblioteca/sprites/nave_vermelha.png"),
    ),
    (
        "sprites/asteroide_grande.png",
        include_bytes!("../assets/biblioteca/sprites/asteroide_grande.png"),
    ),
    (
        "sprites/asteroide_pequeno.png",
        include_bytes!("../assets/biblioteca/sprites/asteroide_pequeno.png"),
    ),
    (
        "sprites/estrela.png",
        include_bytes!("../assets/biblioteca/sprites/estrela.png"),
    ),
    (
        "sprites/moeda.png",
        include_bytes!("../assets/biblioteca/sprites/moeda.png"),
    ),
    (
        "sprites/coracao.png",
        include_bytes!("../assets/biblioteca/sprites/coracao.png"),
    ),
    (
        "sprites/alien.png",
        include_bytes!("../assets/biblioteca/sprites/alien.png"),
    ),
    (
        "sprites/bola.png",
        include_bytes!("../assets/biblioteca/sprites/bola.png"),
    ),
    (
        "sprites/raquete.png",
        include_bytes!("../assets/biblioteca/sprites/raquete.png"),
    ),
    (
        "sprites/tijolo.png",
        include_bytes!("../assets/biblioteca/sprites/tijolo.png"),
    ),
    (
        "sprites/personagem.png",
        include_bytes!("../assets/biblioteca/sprites/personagem.png"),
    ),
    (
        "sprites/arvore.png",
        include_bytes!("../assets/biblioteca/sprites/arvore.png"),
    ),
    (
        "sprites/nuvem.png",
        include_bytes!("../assets/biblioteca/sprites/nuvem.png"),
    ),
    (
        "sprites/chao.png",
        include_bytes!("../assets/biblioteca/sprites/chao.png"),
    ),
    (
        "sprites/chave.png",
        include_bytes!("../assets/biblioteca/sprites/chave.png"),
    ),
    (
        "sprites/bau.png",
        include_bytes!("../assets/biblioteca/sprites/bau.png"),
    ),
    (
        "sprites/bandeira.png",
        include_bytes!("../assets/biblioteca/sprites/bandeira.png"),
    ),
    (
        "sprites/quadro_01.png",
        include_bytes!("../assets/biblioteca/sprites/quadro_01.png"),
    ),
    (
        "sprites/quadro_02.png",
        include_bytes!("../assets/biblioteca/sprites/quadro_02.png"),
    ),
    (
        "sprites/quadro_03.png",
        include_bytes!("../assets/biblioteca/sprites/quadro_03.png"),
    ),
    (
        "sprites/quadro_04.png",
        include_bytes!("../assets/biblioteca/sprites/quadro_04.png"),
    ),
    (
        "sons/moeda.wav",
        include_bytes!("../assets/biblioteca/sons/moeda.wav"),
    ),
    (
        "sons/pulo.wav",
        include_bytes!("../assets/biblioteca/sons/pulo.wav"),
    ),
    (
        "sons/laser.wav",
        include_bytes!("../assets/biblioteca/sons/laser.wav"),
    ),
    (
        "sons/explosao.wav",
        include_bytes!("../assets/biblioteca/sons/explosao.wav"),
    ),
    (
        "sons/dano.wav",
        include_bytes!("../assets/biblioteca/sons/dano.wav"),
    ),
    (
        "sons/power_up.wav",
        include_bytes!("../assets/biblioteca/sons/power_up.wav"),
    ),
    (
        "sons/fim_de_jogo.wav",
        include_bytes!("../assets/biblioteca/sons/fim_de_jogo.wav"),
    ),
    (
        "sons/vitoria.wav",
        include_bytes!("../assets/biblioteca/sons/vitoria.wav"),
    ),
    (
        "sons/clique.wav",
        include_bytes!("../assets/biblioteca/sons/clique.wav"),
    ),
    (
        "sons/passo.wav",
        include_bytes!("../assets/biblioteca/sons/passo.wav"),
    ),
    (
        "sons/bipe.wav",
        include_bytes!("../assets/biblioteca/sons/bipe.wav"),
    ),
    (
        "sons/motor.wav",
        include_bytes!("../assets/biblioteca/sons/motor.wav"),
    ),
];

/// Índice da biblioteca (JSON): `sprites` e `sons`, cada item com `arquivo`,
/// `nome` e `descricao`.
pub const INDEX: &str = include_str!("../assets/biblioteca/biblioteca.json");

/// O conteúdo do arquivo `path` (`sprites/bola.png`), se a biblioteca o tem.
pub fn file(path: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(p, _)| *p == path).map(|(_, b)| *b)
}
