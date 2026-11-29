//! Gera um app como o Compilar da IDE: `empacotar <executor> <projeto ou .fer> <saída>`.

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [executor, input, output] = args.as_slice() else {
        return Err("uso: empacotar <executor> <pasta do projeto ou programa.fer> <saída>".into());
    };
    let input = std::path::Path::new(input);
    let package = if input.is_dir() {
        ferro_executor::janela::check_project(input)?;
        ferro_executor::janela::project_package(input)?
    } else {
        let source = std::fs::read_to_string(input).map_err(|e| e.to_string())?;
        let name = input.file_name().unwrap().to_string_lossy().into_owned();
        ferro_executor::check_packageable(&name, &source)?;
        ferro_executor::Package::program(&ferro_executor::EmbeddedProgram { name, source })
    };
    let executor = std::fs::read(executor).map_err(|e| e.to_string())?;
    std::fs::write(output, ferro_executor::embed_package(&executor, &package))
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(output, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    println!("{output}: {} arquivo(s)", package.files.len());
    Ok(())
}
