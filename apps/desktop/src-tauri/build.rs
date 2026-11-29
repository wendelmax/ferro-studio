fn main() {
    // O sistema para o qual a IDE foi compilada: escolhe o executor nativo
    // ao gerar executáveis de programas .fer.
    println!(
        "cargo:rustc-env=FERRO_TARGET={}",
        std::env::var("TARGET").unwrap_or_default()
    );
    tauri_build::build()
}
