//! Criar instalador: a partir do app gerado (veja `executables`), um
//! instalador por sistema, montado aqui mesmo, sem ferramentas externas, de
//! qualquer sistema para qualquer sistema.
//!
//! - Linux: `.deb` (Ubuntu, Debian, Mint), com as dependências declaradas,
//!   que o apt instala sozinho; e `.tar.gz` com `instalar.sh`, que confere os
//!   requisitos, oferece instalar o que falta e põe o app no menu.
//! - macOS: o `.app` num `.zip`, para arrastar para Aplicativos, com a versão
//!   mínima do macOS no `Info.plist`.
//! - Windows: o `.msi` do Windows Installer (veja `ferro_empacotador::msi`), por
//!   usuário, sem administrador, com a versão do Windows conferida antes.
//!
//! Todo instalador confere os requisitos antes de instalar.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::executables::{
    AppSource, ProgramLocation, Target, app_source, find_executor, find_target, output_base,
    packaged, valid_version, write_zip,
};
use crate::workspace::WorkspaceSession;

/// Ícone padrão dos apps (o do Ferro), quando o `.projeto` não tem `Icone`.
const DEFAULT_ICON_PNG: &[u8] = include_bytes!("../icons/128x128.png");
const DEFAULT_ICON_ICNS: &[u8] = include_bytes!("../icons/icon.icns");
/// Versão mínima do macOS dos executores (a do Rust estável para arm64/x64).
const MACOS_MINIMUM: &str = "11.0";
/// glibc do Ubuntu 22.04, a base dos executores Linux.
const GLIBC_MINIMUM: &str = "2.35";

/// Nome de pacote Debian: minúsculas, dígitos, `+`, `-` e `.`.
pub(crate) fn package_name(stem: &str) -> String {
    let mut name: String = stem
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '+' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    while name.contains("--") {
        name = name.replace("--", "-");
    }
    let name = name.trim_matches(|c| c == '-' || c == '.').to_string();
    if name.len() < 2 {
        format!("app-{name}")
    } else {
        name
    }
}

fn deb_arch(target: &Target) -> &'static str {
    if target.arch == "aarch64" {
        "arm64"
    } else {
        "amd64"
    }
}

/// Dependências do app no Linux. Um programa de console só precisa da libc;
/// um app com janelas, das bibliotecas de fonte e de janela (Wayland ou X11),
/// que o executor carrega ao abrir a janela.
pub(crate) fn linux_dependencies(window: bool) -> (String, String) {
    // A ALSA vem com o som (Sons), que o executor tem em todo app.
    let base = format!("libc6 (>= {GLIBC_MINIMUM}), libasound2");
    if !window {
        return (base, String::new());
    }
    (
        // Numa sessão X11, o winit carrega a libxkbcommon-x11 e não abre a
        // janela sem ela.
        format!(
            "{base}, libfontconfig1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0 | libx11-6"
        ),
        "libwayland-cursor0, libx11-6, libxcursor1, libxrandr2, libxi6, libxcb1".into(),
    )
}

fn desktop_entry(app: &AppSource, package: &str, exec: &str, icon: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment=Feito com o Ferro Studio\nExec={exec}\nIcon={icon}\nTerminal={}\nCategories=Utility;\nStartupWMClass={package}\n",
        app.title,
        if app.window { "false" } else { "true" }
    )
}

fn ar_entry(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    let header = format!(
        "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
        0,
        0,
        0,
        "100644",
        data.len()
    );
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(b'\n');
    }
}

fn tar_gz(
    build: impl FnOnce(&mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>) -> std::io::Result<()>,
) -> Result<Vec<u8>, String> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    let mut builder = tar::Builder::new(encoder);
    builder.mode(tar::HeaderMode::Deterministic);
    let error = |error: std::io::Error| format!("Não foi possível montar o pacote: {error}");
    build(&mut builder).map_err(error)?;
    builder
        .into_inner()
        .and_then(|encoder| encoder.finish())
        .map_err(error)
}

fn tar_file(
    builder: &mut tar::Builder<impl Write>,
    path: &str,
    data: &[u8],
    mode: u32,
) -> std::io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_size(data.len() as u64);
    header.set_mode(mode);
    header.set_mtime(0);
    header.set_entry_type(tar::EntryType::Regular);
    builder.append_data(&mut header, path, data)
}

fn tar_dir(builder: &mut tar::Builder<impl Write>, path: &str) -> std::io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o755);
    header.set_mtime(0);
    header.set_entry_type(tar::EntryType::Directory);
    builder.append_data(&mut header, path, std::io::empty())
}

fn tar_symlink(
    builder: &mut tar::Builder<impl Write>,
    path: &str,
    target: &str,
) -> std::io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o777);
    header.set_mtime(0);
    header.set_entry_type(tar::EntryType::Symlink);
    builder.append_link(&mut header, path, target)
}

/// O `.deb`: o app em `/opt/<pacote>/`, o comando em `/usr/bin/` e, com
/// janelas, a entrada no menu e o ícone.
pub(crate) fn build_deb(
    app: &AppSource,
    version: &str,
    target: &Target,
    executable: &[u8],
    icon: &[u8],
) -> Result<Vec<u8>, String> {
    let package = package_name(&app.stem);
    let (depends, recommends) = linux_dependencies(app.window);
    let installed_kb = (executable.len() + icon.len()) / 1024 + 1;
    let mut control = format!(
        "Package: {package}\nVersion: {version}\nArchitecture: {}\nMaintainer: {} <app@exemplo.invalid>\nInstalled-Size: {installed_kb}\nDepends: {depends}\n",
        deb_arch(target),
        app.title
    );
    if !recommends.is_empty() {
        control.push_str(&format!("Recommends: {recommends}\n"));
    }
    control.push_str(&format!(
        "Section: misc\nPriority: optional\nDescription: {}\n Aplicativo feito com o Ferro Studio. Interface feita com Slint (https://slint.dev).\n",
        app.title
    ));
    let control_tar = tar_gz(|builder| tar_file(builder, "./control", control.as_bytes(), 0o644))?;
    let desktop = desktop_entry(
        app,
        &package,
        &format!("/opt/{package}/{package}"),
        &package,
    );
    let data_tar = tar_gz(|builder| {
        for dir in [
            "./opt/",
            &format!("./opt/{package}/"),
            "./usr/",
            "./usr/bin/",
            "./usr/share/",
            "./usr/share/applications/",
            "./usr/share/icons/",
            "./usr/share/icons/hicolor/",
            "./usr/share/icons/hicolor/128x128/",
            "./usr/share/icons/hicolor/128x128/apps/",
        ] {
            tar_dir(builder, dir)?;
        }
        tar_file(
            builder,
            &format!("./opt/{package}/{package}"),
            executable,
            0o755,
        )?;
        tar_symlink(
            builder,
            &format!("./usr/bin/{package}"),
            &format!("/opt/{package}/{package}"),
        )?;
        tar_file(
            builder,
            &format!("./usr/share/applications/{package}.desktop"),
            desktop.as_bytes(),
            0o644,
        )?;
        tar_file(
            builder,
            &format!("./usr/share/icons/hicolor/128x128/apps/{package}.png"),
            icon,
            0o644,
        )
    })?;
    let mut deb = b"!<arch>\n".to_vec();
    ar_entry(&mut deb, "debian-binary", b"2.0\n");
    ar_entry(&mut deb, "control.tar.gz", &control_tar);
    ar_entry(&mut deb, "data.tar.gz", &data_tar);
    Ok(deb)
}

/// `instalar.sh` do `.tar.gz`: confere os requisitos, oferece instalar o que
/// falta pelo gerenciador de pacotes da distribuição e põe o app no menu do
/// usuário (`~/.local`), sem precisar de administrador.
pub(crate) fn install_script(app: &AppSource, package: &str, arm: bool) -> String {
    // O executor usa a ALSA (Sons) em todo app; as bibliotecas de janela, só
    // nos apps com janela.
    let (window_checks, apt, dnf, pacman, zypper) = if app.window {
        (
            r#"tem libfontconfig.so.1 || faltando="$faltando fontconfig"
tem libxkbcommon.so.0 || faltando="$faltando xkbcommon"
if ! tem libwayland-client.so.0 && ! tem libX11.so.6; then faltando="$faltando janela(wayland/x11)"; fi
tem libxkbcommon-x11.so.0 || faltando="$faltando xkbcommon-x11"
"#,
            "libasound2 libfontconfig1 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6 libxcursor1 libxrandr2 libxi6",
            "alsa-lib fontconfig libxkbcommon libxkbcommon-x11 libwayland-client libX11 libXcursor libXrandr libXi",
            "alsa-lib fontconfig libxkbcommon libxkbcommon-x11 wayland libx11 libxcursor libxrandr libxi",
            "libasound2 fontconfig libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libX11-6 libXcursor1 libXrandr2 libXi6",
        )
    } else {
        ("", "libasound2", "alsa-lib", "alsa-lib", "libasound2")
    };
    let checks = format!(
        r#"faltando=""
tem() {{ ldconfig -p 2>/dev/null | grep -q "$1" || ls /usr/lib*/"$1"* /usr/lib/*/"$1"* >/dev/null 2>&1; }}
tem libasound.so.2 || faltando="$faltando som(alsa)"
{window_checks}if [ -n "$faltando" ]; then
  echo "Faltam bibliotecas:$faltando"
  if command -v apt-get >/dev/null; then cmd="sudo apt-get install -y {apt}"
  elif command -v dnf >/dev/null; then cmd="sudo dnf install -y {dnf}"
  elif command -v pacman >/dev/null; then cmd="sudo pacman -S --needed {pacman}"
  elif command -v zypper >/dev/null; then cmd="sudo zypper install -y {zypper}"
  else cmd=""; fi
  if [ -n "$cmd" ]; then
    printf "Instalar agora com:\n  %s\n[s/N] " "$cmd"
    read -r resposta
    case "$resposta" in s|S|sim|SIM) sh -c "$cmd" || {{ echo "A instalação das dependências falhou."; exit 1; }} ;; *) echo "Instale as bibliotecas e rode este script de novo."; exit 1 ;; esac
  else
    echo "Instale as bibliotecas pelo gerenciador de pacotes da sua distribuição e rode este script de novo."
    exit 1
  fi
fi
"#
    );
    format!(
        r#"#!/bin/sh
# Instala {title} no menu do usuário (~/.local), sem administrador.
# Feito com o Ferro Studio. Interface feita com Slint (https://slint.dev).
set -e
cd "$(dirname "$0")"
echo "Conferindo os requisitos de {title}..."
arquitetura="$(uname -m)"
case "$arquitetura" in
  {arch_pattern}) ;;
  *) echo "Este pacote é para {arch_label}, mas este computador é $arquitetura."; exit 1 ;;
esac
glibc="$(ldd --version 2>/dev/null | head -n1 | grep -o '[0-9]\+\.[0-9]\+$' || echo 0)"
if [ "$(printf '%s\n{glibc}\n' "$glibc" | sort -V | head -n1)" != "{glibc}" ]; then
  echo "É preciso glibc {glibc} ou mais nova (encontrada: $glibc). Atualize a distribuição (Ubuntu 22.04 ou mais novo)."
  exit 1
fi
{checks}
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/128x128/apps"
install -m 755 "{package}" "$HOME/.local/bin/{package}"
install -m 644 "{package}.png" "$HOME/.local/share/icons/hicolor/128x128/apps/{package}.png"
sed "s|@EXEC@|$HOME/.local/bin/{package}|" "{package}.desktop" > "$HOME/.local/share/applications/{package}.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
echo "{title} instalado. Abra pelo menu de aplicativos ou rode: {package}"
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "(Para rodar pelo terminal, acrescente ~/.local/bin ao PATH.)" ;; esac
"#,
        title = app.title,
        arch_pattern = if arm { "aarch64|arm64" } else { "x86_64|amd64" },
        arch_label = if arm { "ARM64" } else { "x64" },
        glibc = GLIBC_MINIMUM,
    )
}

fn uninstall_script(app: &AppSource, package: &str) -> String {
    format!(
        "#!/bin/sh\n# Remove {title} do menu do usuário.\nrm -f \"$HOME/.local/bin/{package}\" \"$HOME/.local/share/applications/{package}.desktop\" \"$HOME/.local/share/icons/hicolor/128x128/apps/{package}.png\"\necho \"{title} removido.\"\n",
        title = app.title
    )
}

/// O `.tar.gz` portátil: o app, o ícone, a entrada do menu e os scripts.
pub(crate) fn build_tar_gz(
    app: &AppSource,
    version: &str,
    target: &Target,
    executable: &[u8],
    icon: &[u8],
) -> Result<Vec<u8>, String> {
    let package = package_name(&app.stem);
    let folder = format!("{package}-{version}");
    let desktop = desktop_entry(app, &package, "@EXEC@", &package);
    let readme = format!(
        "{} {version}\n\nPara instalar no menu de aplicativos:\n    ./instalar.sh\n\nO instalador confere os requisitos (arquitetura, glibc {GLIBC_MINIMUM}, a ALSA do som e as bibliotecas de janela) e oferece instalar o que faltar.\nPara rodar sem instalar: ./{package}\nPara remover: ./desinstalar.sh\n\nFeito com o Ferro Studio. Interface feita com Slint (https://slint.dev).\n",
        app.title
    );
    tar_gz(|builder| {
        tar_dir(builder, &format!("{folder}/"))?;
        tar_file(builder, &format!("{folder}/{package}"), executable, 0o755)?;
        tar_file(builder, &format!("{folder}/{package}.png"), icon, 0o644)?;
        tar_file(
            builder,
            &format!("{folder}/{package}.desktop"),
            desktop.as_bytes(),
            0o644,
        )?;
        tar_file(
            builder,
            &format!("{folder}/instalar.sh"),
            install_script(app, &package, target.arch == "aarch64").as_bytes(),
            0o755,
        )?;
        tar_file(
            builder,
            &format!("{folder}/desinstalar.sh"),
            uninstall_script(app, &package).as_bytes(),
            0o755,
        )?;
        tar_file(
            builder,
            &format!("{folder}/LEIA-ME.txt"),
            readme.as_bytes(),
            0o644,
        )
    })
}

/// `Info.plist` do `.app`, com a versão mínima do macOS.
pub(crate) fn info_plist(app: &AppSource, version: &str, executable: &str) -> String {
    let identifier = format!("studio.ferro.app.{}", package_name(&app.stem));
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>{name}</string>
    <key>CFBundleDisplayName</key><string>{name}</string>
    <key>CFBundleIdentifier</key><string>{identifier}</string>
    <key>CFBundleVersion</key><string>{version}</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>CFBundleExecutable</key><string>{executable}</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>LSMinimumSystemVersion</key><string>{MACOS_MINIMUM}</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
"#,
        name = escape(&app.title),
    )
}

fn icns_from_png(png: &[u8]) -> Option<Vec<u8>> {
    let image = icns::Image::read_png(std::io::Cursor::new(png)).ok()?;
    let mut family = icns::IconFamily::new();
    family.add_icon(&image).ok()?;
    let mut out = Vec::new();
    family.write(&mut out).ok()?;
    Some(out)
}

/// O `.app` num `.zip`: `Nome.app/Contents/{Info.plist, MacOS/, Resources/}`.
/// Um programa de console abre no Terminal por um script.
pub(crate) fn build_macos_app(
    app: &AppSource,
    version: &str,
    executable: &[u8],
    icon_png: Option<&[u8]>,
    path: &Path,
) -> Result<(), String> {
    let bundle = format!("{}.app", app.title);
    let icns = icon_png
        .and_then(icns_from_png)
        .unwrap_or_else(|| DEFAULT_ICON_ICNS.to_vec());
    let (main, mut files) = if app.window {
        (
            app.stem.clone(),
            vec![(
                format!("Contents/MacOS/{}", app.stem),
                executable.to_vec(),
                true,
            )],
        )
    } else {
        // Um app de console abre o Terminal com o programa.
        let launcher = format!(
            "#!/bin/sh\nexec open -a Terminal \"$(dirname \"$0\")/{}-console\"\n",
            app.stem
        );
        (
            format!("{}-abrir", app.stem),
            vec![
                (
                    format!("Contents/MacOS/{}-abrir", app.stem),
                    launcher.into_bytes(),
                    true,
                ),
                (
                    format!("Contents/MacOS/{}-console", app.stem),
                    executable.to_vec(),
                    true,
                ),
            ],
        )
    };
    files.push((
        "Contents/Info.plist".into(),
        info_plist(app, version, &main).into_bytes(),
        false,
    ));
    files.push(("Contents/Resources/AppIcon.icns".into(), icns, false));
    files.push((
        "../LEIA-ME.txt".into(),
        format!(
            "{} {version}\n\nArraste {bundle} para a pasta Aplicativos.\nRequer macOS {MACOS_MINIMUM} ou mais novo.\n\nNa primeira vez, se o macOS bloquear o app (ele não é assinado), clique nele com o botão direito e escolha Abrir.\n\nFeito com o Ferro Studio. Interface feita com Slint (https://slint.dev).\n",
            app.title
        )
        .into_bytes(),
        false,
    ));
    write_zip(path, &bundle, &files)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallersResult {
    folder: String,
    files: Vec<String>,
    /// Sistemas sem instalador.
    skipped: Vec<String>,
}

/// Gera os instaladores do app em `dist/<nome>-<versão>/instaladores/`.
#[tauri::command]
pub async fn create_installers(
    app: AppHandle,
    session: State<'_, WorkspaceSession>,
    source: String,
    name: String,
    version: String,
    targets: Vec<String>,
    location: Option<ProgramLocation>,
) -> Result<Option<InstallersResult>, String> {
    let session = session.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let version = valid_version(&version)?.to_string();
        if targets.is_empty() {
            return Err("Escolha ao menos um sistema.".into());
        }
        let location = location.unwrap_or_default();
        let source = app_source(&session, &location, &name, &source)?;
        let mut chosen = Vec::new();
        for id in &targets {
            let target = find_target(id)?;
            let executor = find_executor(&app, target).ok_or_else(|| {
                format!(
                    "Esta instalação da IDE não tem o executor para {}.",
                    target.label
                )
            })?;
            chosen.push((target, executor));
        }
        let Some(base) = output_base(&app, &session, &location)? else {
            return Ok(None);
        };
        let folder = base
            .join(format!("{}-{version}", source.stem))
            .join("instaladores");
        fs::create_dir_all(&folder).map_err(|error| {
            format!(
                "Não foi possível criar a pasta {}: {error}",
                folder.display()
            )
        })?;
        let icon = source.icon.clone();
        let icon_png = icon.as_deref().unwrap_or(DEFAULT_ICON_PNG);
        let package = package_name(&source.stem);
        let mut files: Vec<PathBuf> = Vec::new();
        let mut skipped = Vec::new();
        for (target, executor) in chosen {
            let bytes = packaged(&executor, &source)?;
            match target.os {
                "linux" => {
                    let deb = folder.join(format!("{package}_{version}_{}.deb", deb_arch(target)));
                    fs::write(
                        &deb,
                        build_deb(&source, &version, target, &bytes, icon_png)?,
                    )
                    .map_err(|error| {
                        format!("Não foi possível gravar {}: {error}", deb.display())
                    })?;
                    files.push(deb);
                    let tarball = folder.join(format!("{package}-{version}-{}.tar.gz", target.id));
                    fs::write(
                        &tarball,
                        build_tar_gz(&source, &version, target, &bytes, icon_png)?,
                    )
                    .map_err(|error| {
                        format!("Não foi possível gravar {}: {error}", tarball.display())
                    })?;
                    files.push(tarball);
                }
                "apple" => {
                    let zip =
                        folder.join(format!("{}-{version}-{}.app.zip", source.stem, target.id));
                    build_macos_app(&source, &version, &bytes, icon.as_deref(), &zip)?;
                    files.push(zip);
                }
                "windows" => {
                    let msi_app = ferro_empacotador::msi::MsiApp {
                        title: source.title.clone(),
                        stem: source.stem.clone(),
                        version: version.clone(),
                        arch: if target.arch == "aarch64" {
                            ferro_empacotador::msi::MsiArch::Arm64
                        } else {
                            ferro_empacotador::msi::MsiArch::X64
                        },
                        desktop_shortcut: true,
                    };
                    let msi = folder.join(format!("{}-{version}-{}.msi", source.stem, target.id));
                    let icon_ico = ferro_empacotador::ico::ico_from_png(icon_png);
                    let bytes = ferro_empacotador::msi::build_msi(&msi_app, &bytes, &icon_ico)
                        .map_err(|error| format!("Não foi possível montar o .msi: {error}"))?;
                    fs::write(&msi, bytes).map_err(|error| {
                        format!("Não foi possível gravar {}: {error}", msi.display())
                    })?;
                    files.push(msi);
                }
                _ => skipped.push(target.label.to_string()),
            }
        }
        Ok(Some(InstallersResult {
            folder: folder.to_string_lossy().into_owned(),
            files: files
                .iter()
                .map(|file| file.to_string_lossy().into_owned())
                .collect(),
            skipped,
        }))
    })
    .await
    .map_err(|error| format!("Não foi possível criar os instaladores: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console_app() -> AppSource {
        AppSource {
            package: ferro_executor::Package::default(),
            stem: "Minha-Calculadora".into(),
            window: false,
            title: "Minha Calculadora".into(),
            icon: None,
        }
    }

    #[test]
    fn nome_do_pacote_debian() {
        assert_eq!(package_name("Minha-Calculadora"), "minha-calculadora");
        assert_eq!(package_name("Diário_de_Estudos"), "diario-de-estudos");
        assert_eq!(package_name("x"), "app-x");
    }

    #[test]
    fn dependencias_seguem_o_tipo_de_app() {
        assert_eq!(linux_dependencies(false).0, "libc6 (>= 2.35), libasound2");
        let (depends, recommends) = linux_dependencies(true);
        assert!(
            depends.contains("libfontconfig1") && depends.contains("libwayland-client0 | libx11-6")
        );
        assert!(depends.contains("libxkbcommon-x11-0"));
        assert!(recommends.contains("libxcursor1"));
    }

    #[test]
    fn deb_tem_o_formato_ar_com_control_e_data() {
        let target = find_target("linux-x64").unwrap();
        let deb = build_deb(
            &console_app(),
            "1.2.0",
            target,
            b"binario",
            DEFAULT_ICON_PNG,
        )
        .unwrap();
        assert!(deb.starts_with(b"!<arch>\ndebian-binary   "));
        let text = String::from_utf8_lossy(&deb);
        assert!(text.contains("control.tar.gz") && text.contains("data.tar.gz"));
        // O control dentro do tar.gz.
        let start = deb
            .windows(14)
            .position(|w| w == b"control.tar.gz")
            .unwrap()
            + 60;
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(&deb[start..]));
        let mut control = String::new();
        use std::io::Read as _;
        archive
            .entries()
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .read_to_string(&mut control)
            .unwrap();
        assert!(
            control.contains("Package: minha-calculadora\nVersion: 1.2.0\nArchitecture: amd64")
        );
        assert!(control.contains("Depends: libc6 (>= 2.35), libasound2"));
    }

    #[test]
    fn tar_gz_traz_o_instalador_que_confere_requisitos() {
        let target = find_target("linux-arm64").unwrap();
        let mut app = console_app();
        app.window = true;
        let bytes = build_tar_gz(&app, "1.0.0", target, b"binario", DEFAULT_ICON_PNG).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
        let mut names = Vec::new();
        let mut script = String::new();
        for entry in archive.entries().unwrap() {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().to_string_lossy().into_owned();
            if path.ends_with("instalar.sh") {
                use std::io::Read as _;
                entry.read_to_string(&mut script).unwrap();
                assert_eq!(entry.header().mode().unwrap() & 0o777, 0o755);
            }
            names.push(path);
        }
        assert!(names.iter().any(|n| n.ends_with("/minha-calculadora")));
        assert!(
            script.contains("aarch64|arm64")
                && script.contains("glibc")
                && script.contains("apt-get install -y libasound2")
                && script.contains("libasound.so.2")
        );
    }

    /// Com `FERRO_DEB_OUT=<arquivo>`, grava o `.deb` para conferir com `ar`/`dpkg-deb`.
    #[test]
    fn grava_deb_para_conferir_fora() {
        let Some(out) = std::env::var_os("FERRO_DEB_OUT") else {
            return;
        };
        let mut app = console_app();
        app.window = true;
        let deb = build_deb(
            &app,
            "1.0.0",
            find_target("linux-x64").unwrap(),
            b"#!/bin/sh\necho oi\n",
            DEFAULT_ICON_PNG,
        )
        .unwrap();
        fs::write(out, deb).unwrap();
    }

    #[test]
    fn info_plist_pede_o_macos_minimo() {
        let plist = info_plist(&console_app(), "2.0.0", "Minha-Calculadora");
        assert!(plist.contains("<key>LSMinimumSystemVersion</key><string>11.0</string>"));
        assert!(plist.contains("<string>Minha Calculadora</string>"));
    }
}
