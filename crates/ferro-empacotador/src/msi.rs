//! Instalador do Windows no formato oficial, o Windows Installer (`.msi`),
//! gerado aqui em Rust puro (crates `msi` e `cab`), de qualquer sistema.
//!
//! - Instala por usuário, sem pedir administrador (`ALLUSERS=2` com
//!   `MSIINSTALLPERUSER=1`): o app vai para `%LOCALAPPDATA%\Programs`.
//! - Confere os requisitos antes de instalar: a versão do Windows
//!   (`LaunchCondition`), a arquitetura (o *template* do pacote) e o espaço em
//!   disco (o custo do próprio Windows Installer). O app não tem dependências
//!   extras: o runtime do C vai dentro dele.
//! - Cria o atalho no Menu Iniciar (e, se pedido, na área de trabalho),
//!   aparece em "Adicionar ou remover programas", desinstala e repara pelo
//!   Windows, e uma versão nova substitui a antiga (`Upgrade`).
//! - Dá para instalar em massa ou em silêncio: `msiexec /i app.msi /qn`.

use std::io::{Cursor, Write};

use msi::{Category, CodePage, Column, Insert, LanguageId, Package, PackageType, Value};

/// Erro ao empacotar um instalador `.msi`.
#[derive(Debug, thiserror::Error)]
pub enum MsiError {
    /// Falha de E/S ao montar o banco MSI ou o gabinete CAB.
    #[error("falha de E/S ao empacotar .msi: {0}")]
    Io(#[from] std::io::Error),
}

/// O que o instalador sabe do app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsiApp {
    /// Nome para mostrar (`Diário de Estudos`).
    pub title: String,
    /// Nome do executável, sem `.exe`.
    pub stem: String,
    /// Versão no formato do Windows Installer (`1.2.0`).
    pub version: String,
    /// `x64` ou `Arm64`.
    pub arch: MsiArch,
    /// Criar também o atalho na área de trabalho.
    pub desktop_shortcut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsiArch {
    X64,
    Arm64,
}

impl MsiArch {
    fn template(self) -> &'static str {
        match self {
            MsiArch::X64 => "x64",
            MsiArch::Arm64 => "Arm64",
        }
    }
}

/// Requisito de versão: o Windows Installer informa `VersionNT` 603 do
/// Windows 8.1 em diante (inclusive no 10 e no 11).
const LAUNCH_CONDITION: &str = "Installed OR VersionNT >= 603";

/// Um GUID estável derivado de um texto (o mesmo app gera sempre o mesmo
/// `UpgradeCode`; cada versão, o seu `ProductCode`).
fn guid_bytes(seed: &str) -> [u8; 16] {
    let mut out = [0u8; 16];
    for (half, salt) in [
        (0usize, 0xcbf2_9ce4_8422_2325u64),
        (8, 0x8422_2325_cbf2_9ce4),
    ] {
        let mut hash = salt;
        for byte in seed.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        out[half..half + 8].copy_from_slice(&hash.to_le_bytes());
    }
    out[6] = (out[6] & 0x0f) | 0x40;
    out[8] = (out[8] & 0x3f) | 0x80;
    out
}

pub fn guid(seed: &str) -> String {
    let uuid = uuid::Uuid::from_bytes(guid_bytes(seed));
    format!("{{{}}}", uuid.hyphenated()).to_uppercase()
}

/// Versão aceita pelo Windows Installer: até três números (`1.2.0`).
pub fn msi_version(version: &str) -> String {
    let numbers: Vec<u32> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|part| {
            part.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect();
    let get = |index: usize| numbers.get(index).copied().unwrap_or(0).min(65535);
    format!("{}.{}.{}", get(0).min(255), get(1).min(255), get(2))
}

fn s(text: impl Into<String>) -> Value {
    Value::Str(text.into())
}

fn n(number: i32) -> Value {
    Value::Int(number)
}

/// Nome curto 8.3 que o Windows Installer exige ao lado do nome longo.
fn short_and_long(short: &str, long: &str) -> String {
    format!("{short}|{long}")
}

fn tables() -> Vec<(&'static str, Vec<Column>)> {
    vec![
        (
            "Property",
            vec![
                Column::build("Property").primary_key().id_string(72),
                Column::build("Value").localizable().text_string(0),
            ],
        ),
        (
            "Directory",
            vec![
                Column::build("Directory").primary_key().id_string(72),
                Column::build("Directory_Parent").nullable().id_string(72),
                Column::build("DefaultDir")
                    .localizable()
                    .category(Category::DefaultDir)
                    .string(255),
            ],
        ),
        (
            "Component",
            vec![
                Column::build("Component").primary_key().id_string(72),
                Column::build("ComponentId")
                    .nullable()
                    .category(Category::Guid)
                    .string(38),
                Column::build("Directory_").id_string(72),
                Column::build("Attributes").int16(),
                Column::build("Condition")
                    .nullable()
                    .category(Category::Condition)
                    .string(255),
                Column::build("KeyPath").nullable().id_string(72),
            ],
        ),
        (
            "Feature",
            vec![
                Column::build("Feature").primary_key().id_string(38),
                Column::build("Feature_Parent").nullable().id_string(38),
                Column::build("Title")
                    .nullable()
                    .localizable()
                    .text_string(64),
                Column::build("Description")
                    .nullable()
                    .localizable()
                    .text_string(255),
                Column::build("Display").nullable().int16(),
                Column::build("Level").int16(),
                Column::build("Directory_").nullable().id_string(72),
                Column::build("Attributes").int16(),
            ],
        ),
        (
            "FeatureComponents",
            vec![
                Column::build("Feature_").primary_key().id_string(38),
                Column::build("Component_").primary_key().id_string(72),
            ],
        ),
        (
            "File",
            vec![
                Column::build("File").primary_key().id_string(72),
                Column::build("Component_").id_string(72),
                Column::build("FileName")
                    .localizable()
                    .category(Category::Filename)
                    .string(255),
                Column::build("FileSize").int32(),
                Column::build("Version")
                    .nullable()
                    .category(Category::Version)
                    .string(72),
                Column::build("Language")
                    .nullable()
                    .category(Category::Language)
                    .string(20),
                Column::build("Attributes").nullable().int16(),
                Column::build("Sequence").int32(),
            ],
        ),
        (
            "Media",
            vec![
                Column::build("DiskId").primary_key().int16(),
                Column::build("LastSequence").int32(),
                Column::build("DiskPrompt")
                    .nullable()
                    .localizable()
                    .text_string(64),
                Column::build("Cabinet")
                    .nullable()
                    .category(Category::Cabinet)
                    .string(255),
                Column::build("VolumeLabel").nullable().text_string(32),
                Column::build("Source")
                    .nullable()
                    .category(Category::Property)
                    .string(72),
            ],
        ),
        (
            "Shortcut",
            vec![
                Column::build("Shortcut").primary_key().id_string(72),
                Column::build("Directory_").id_string(72),
                Column::build("Name")
                    .localizable()
                    .category(Category::Filename)
                    .string(128),
                Column::build("Component_").id_string(72),
                Column::build("Target")
                    .category(Category::Shortcut)
                    .string(72),
                Column::build("Arguments").nullable().formatted_string(255),
                Column::build("Description")
                    .nullable()
                    .localizable()
                    .text_string(255),
                Column::build("Hotkey").nullable().int16(),
                Column::build("Icon_").nullable().id_string(72),
                Column::build("IconIndex").nullable().int16(),
                Column::build("ShowCmd").nullable().int16(),
                Column::build("WkDir").nullable().id_string(72),
            ],
        ),
        (
            "Icon",
            vec![
                Column::build("Name").primary_key().id_string(72),
                Column::build("Data").binary(),
            ],
        ),
        (
            "Registry",
            vec![
                Column::build("Registry").primary_key().id_string(72),
                Column::build("Root").int16(),
                Column::build("Key")
                    .localizable()
                    .category(Category::RegPath)
                    .string(255),
                Column::build("Name")
                    .nullable()
                    .localizable()
                    .formatted_string(255),
                Column::build("Value")
                    .nullable()
                    .localizable()
                    .formatted_string(0),
                Column::build("Component_").id_string(72),
            ],
        ),
        (
            "RemoveFile",
            vec![
                Column::build("FileKey").primary_key().id_string(72),
                Column::build("Component_").id_string(72),
                Column::build("FileName")
                    .nullable()
                    .localizable()
                    .category(Category::WildCardFilename)
                    .string(255),
                Column::build("DirProperty").id_string(72),
                Column::build("InstallMode").int16(),
            ],
        ),
        (
            "LaunchCondition",
            vec![
                Column::build("Condition")
                    .primary_key()
                    .category(Category::Condition)
                    .string(255),
                Column::build("Description")
                    .localizable()
                    .formatted_string(255),
            ],
        ),
        (
            "Upgrade",
            vec![
                Column::build("UpgradeCode")
                    .primary_key()
                    .category(Category::Guid)
                    .string(38),
                Column::build("VersionMin")
                    .primary_key()
                    .nullable()
                    .category(Category::Text)
                    .string(20),
                Column::build("VersionMax")
                    .primary_key()
                    .nullable()
                    .category(Category::Text)
                    .string(20),
                Column::build("Language")
                    .primary_key()
                    .nullable()
                    .category(Category::Language)
                    .string(255),
                Column::build("Attributes").primary_key().int32(),
                Column::build("Remove").nullable().formatted_string(255),
                Column::build("ActionProperty")
                    .category(Category::UpperCase)
                    .string(72),
            ],
        ),
        (
            "InstallExecuteSequence",
            vec![
                Column::build("Action").primary_key().id_string(72),
                Column::build("Condition")
                    .nullable()
                    .category(Category::Condition)
                    .string(255),
                Column::build("Sequence").nullable().int16(),
            ],
        ),
        (
            "InstallUISequence",
            vec![
                Column::build("Action").primary_key().id_string(72),
                Column::build("Condition")
                    .nullable()
                    .category(Category::Condition)
                    .string(255),
                Column::build("Sequence").nullable().int16(),
            ],
        ),
    ]
}

fn cabinet(exe: &[u8], icon: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut builder = cab::CabinetBuilder::new();
    {
        let folder = builder.add_folder(cab::CompressionType::MsZip);
        folder.add_file("AppExe");
        folder.add_file("AppIco");
    }
    let mut writer = builder.build(Cursor::new(Vec::new()))?;
    let mut files = [exe, icon].into_iter();
    while let Some(mut file) = writer.next_file()? {
        file.write_all(files.next().unwrap_or_default())?;
    }
    Ok(writer.finish()?.into_inner())
}

/// O `.msi` do app: `exe` é o app gerado (executor com o app dentro) e
/// `icon_ico`, o ícone em `.ico`.
pub fn build_msi(app: &MsiApp, exe: &[u8], icon_ico: &[u8]) -> Result<Vec<u8>, MsiError> {
    let version = msi_version(&app.version);
    let upgrade_code = guid(&format!("ferro-upgrade:{}", app.stem));
    let product_code = guid(&format!(
        "ferro-product:{}:{version}:{:?}",
        app.stem, app.arch
    ));
    let exe_name = format!("{}.exe", app.stem);
    let ico_name = format!("{}.ico", app.stem);
    let registry_key = format!("Software\\Ferro Studio\\Apps\\{}", app.stem);

    let mut package = Package::create(PackageType::Installer, Cursor::new(Vec::new()))?;
    package.set_database_codepage(CodePage::Windows1252);
    {
        let summary = package.summary_info_mut();
        summary.set_title("Instalação");
        summary.set_subject(app.title.clone());
        summary.set_author("Feito com o Ferro Studio");
        summary.set_comments(format!("Instala {} {version}.", app.title));
        summary.set_creating_application("Ferro Studio");
        summary.set_arch(app.arch.template());
        summary.set_languages(&[LanguageId::from_tag("pt-BR")]);
        summary.set_uuid(uuid::Uuid::from_bytes(guid_bytes(&format!(
            "ferro-package:{product_code}"
        ))));
        // 500 = Windows Installer 5.0 (Windows 7 em diante; necessário para ARM64).
        summary.set_page_count(500);
        // 2 = arquivos comprimidos; 8 = não pede elevação (instalação por usuário).
        summary.set_word_count(2 | 8);
        summary.set_creation_time_to_now();
    }
    for (name, columns) in tables() {
        package.create_table(name, columns)?;
    }

    let property = |key: &str, value: String| vec![s(key), s(value)];
    package.insert_rows(Insert::into("Property").rows(vec![
        property("ProductCode", product_code.clone()),
        property("UpgradeCode", upgrade_code.clone()),
        property("ProductName", app.title.clone()),
        property("ProductVersion", version.clone()),
        property("Manufacturer", "Feito com o Ferro Studio".into()),
        property("ProductLanguage", "1046".into()),
        property("ALLUSERS", "2".into()),
        property("MSIINSTALLPERUSER", "1".into()),
        property("ARPPRODUCTICON", "AppIcon.ico".into()),
        property("ARPNOMODIFY", "1".into()),
        property("SecureCustomProperties", "OLDERVERSIONFOUND".into()),
    ]))?;

    package.insert_rows(Insert::into("Directory").rows(vec![
        vec![s("TARGETDIR"), Value::Null, s("SourceDir")],
        vec![s("ProgramFiles64Folder"), s("TARGETDIR"), s(".")],
        vec![
            s("INSTALLDIR"),
            s("ProgramFiles64Folder"),
            s(short_and_long("FERROAPP", &app.title)),
        ],
        vec![s("ProgramMenuFolder"), s("TARGETDIR"), s(".")],
        vec![s("DesktopFolder"), s("TARGETDIR"), s(".")],
    ]))?;

    // O app e o ícone; os atalhos com uma chave em HKCU como KeyPath, como o
    // Windows Installer pede para componentes por usuário.
    let mut components = vec![
        vec![
            s("App"),
            s(guid(&format!("ferro-component-app:{}", app.stem))),
            s("INSTALLDIR"),
            n(0),
            Value::Null,
            s("AppExe"),
        ],
        vec![
            s("MenuShortcut"),
            s(guid(&format!("ferro-component-menu:{}", app.stem))),
            s("ProgramMenuFolder"),
            n(4),
            Value::Null,
            s("RegMenu"),
        ],
    ];
    if app.desktop_shortcut {
        components.push(vec![
            s("DesktopShortcut"),
            s(guid(&format!("ferro-component-desktop:{}", app.stem))),
            s("DesktopFolder"),
            n(4),
            Value::Null,
            s("RegDesktop"),
        ]);
    }
    package.insert_rows(Insert::into("Component").rows(components.clone()))?;
    package.insert_rows(Insert::into("Feature").row(vec![
        s("Principal"),
        Value::Null,
        s(app.title.clone()),
        s("O aplicativo."),
        n(1),
        n(1),
        s("INSTALLDIR"),
        n(0),
    ]))?;
    package.insert_rows(
        Insert::into("FeatureComponents").rows(
            components
                .iter()
                .map(|row| vec![s("Principal"), row[0].clone()])
                .collect(),
        ),
    )?;
    package.insert_rows(Insert::into("File").rows(vec![
        vec![
            s("AppExe"),
            s("App"),
            s(short_and_long("APP.EXE", &exe_name)),
            n(exe.len() as i32),
            Value::Null,
            Value::Null,
            n(0),
            n(1),
        ],
        vec![
            s("AppIco"),
            s("App"),
            s(short_and_long("APP.ICO", &ico_name)),
            n(icon_ico.len() as i32),
            Value::Null,
            Value::Null,
            n(0),
            n(2),
        ],
    ]))?;
    package.insert_rows(Insert::into("Media").row(vec![
        n(1),
        n(2),
        Value::Null,
        s("#app.cab"),
        Value::Null,
        Value::Null,
    ]))?;
    let shortcut = |id: &str, dir: &str, component: &str| {
        vec![
            s(id),
            s(dir),
            s(short_and_long("APP", &app.title)),
            s(component),
            s("[#AppExe]"),
            Value::Null,
            s(format!("Abre {}", app.title)),
            Value::Null,
            s("AppIcon.ico"),
            n(0),
            Value::Null,
            s("INSTALLDIR"),
        ]
    };
    let mut shortcuts = vec![shortcut("MenuLink", "ProgramMenuFolder", "MenuShortcut")];
    let mut registry = vec![vec![
        s("RegMenu"),
        n(1),
        s(registry_key.clone()),
        s("AtalhoMenu"),
        s("1"),
        s("MenuShortcut"),
    ]];
    if app.desktop_shortcut {
        shortcuts.push(shortcut("DesktopLink", "DesktopFolder", "DesktopShortcut"));
        registry.push(vec![
            s("RegDesktop"),
            n(1),
            s(registry_key.clone()),
            s("AtalhoAreaDeTrabalho"),
            s("1"),
            s("DesktopShortcut"),
        ]);
    }
    package.insert_rows(Insert::into("Shortcut").rows(shortcuts))?;
    package.insert_rows(Insert::into("Registry").rows(registry))?;
    // Ao desinstalar, a pasta do app sai junto (InstallMode 2 = ao remover).
    package.insert_rows(Insert::into("RemoveFile").row(vec![
        s("RemoveAppDir"),
        s("App"),
        Value::Null,
        s("INSTALLDIR"),
        n(2),
    ]))?;
    package.insert_rows(Insert::into("Icon").row(vec![s("AppIcon.ico"), Value::Binary]))?;
    package.insert_rows(Insert::into("LaunchCondition").row(vec![
        s(LAUNCH_CONDITION),
        s(format!("{} requer o Windows 10 ou mais novo.", app.title)),
    ]))?;
    // Versões anteriores do mesmo app são removidas ao instalar esta
    // (256 = versão mínima inclusiva).
    package.insert_rows(Insert::into("Upgrade").row(vec![
        s(upgrade_code),
        s("0.0.0"),
        s(version.clone()),
        Value::Null,
        n(256),
        Value::Null,
        s("OLDERVERSIONFOUND"),
    ]))?;

    let execute: &[(&str, Option<&str>, i32)] = &[
        ("LaunchConditions", None, 100),
        ("FindRelatedProducts", None, 200),
        ("ValidateProductID", None, 700),
        ("CostInitialize", None, 800),
        ("FileCost", None, 900),
        ("CostFinalize", None, 1000),
        ("InstallValidate", None, 1400),
        ("RemoveExistingProducts", None, 1401),
        ("InstallInitialize", None, 1500),
        ("ProcessComponents", None, 1600),
        ("UnpublishFeatures", None, 1800),
        ("RemoveRegistryValues", None, 2600),
        ("RemoveShortcuts", None, 3200),
        ("RemoveFiles", None, 3500),
        ("InstallFiles", None, 4000),
        ("CreateShortcuts", None, 4500),
        ("WriteRegistryValues", None, 5000),
        ("RegisterUser", None, 6000),
        ("RegisterProduct", None, 6100),
        ("PublishFeatures", None, 6300),
        ("PublishProduct", None, 6400),
        ("InstallFinalize", None, 6600),
    ];
    let ui: &[(&str, Option<&str>, i32)] = &[
        ("LaunchConditions", None, 100),
        ("FindRelatedProducts", None, 200),
        ("ValidateProductID", None, 700),
        ("CostInitialize", None, 800),
        ("FileCost", None, 900),
        ("CostFinalize", None, 1000),
        ("ExecuteAction", None, 1300),
    ];
    let rows = |actions: &[(&str, Option<&str>, i32)]| {
        actions
            .iter()
            .map(|(action, condition, sequence)| {
                vec![s(*action), condition.map_or(Value::Null, s), n(*sequence)]
            })
            .collect::<Vec<_>>()
    };
    package.insert_rows(Insert::into("InstallExecuteSequence").rows(rows(execute)))?;
    package.insert_rows(Insert::into("InstallUISequence").rows(rows(ui)))?;

    package
        .write_stream("Icon.AppIcon.ico")?
        .write_all(icon_ico)?;
    package
        .write_stream("app.cab")?
        .write_all(&cabinet(exe, icon_ico)?)?;
    package.flush()?;
    Ok(package.into_inner()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> MsiApp {
        MsiApp {
            title: "Diário de Estudos".into(),
            stem: "Diario-de-Estudos".into(),
            version: "1.2.0".into(),
            arch: MsiArch::X64,
            desktop_shortcut: true,
        }
    }

    #[test]
    fn versao_e_guids() {
        assert_eq!(msi_version("1.2.3"), "1.2.3");
        assert_eq!(msi_version("2.0.0-beta"), "2.0.0");
        assert_eq!(msi_version("3"), "3.0.0");
        let a = guid("ferro-upgrade:App");
        assert_eq!(
            a,
            guid("ferro-upgrade:App"),
            "o mesmo app, o mesmo UpgradeCode"
        );
        assert_ne!(a, guid("ferro-upgrade:Outro"));
        assert_eq!(a.len(), 38);
        assert!(a.starts_with('{') && a.ends_with('}'));
    }

    #[test]
    fn o_msi_tem_as_tabelas_do_windows_installer() {
        let bytes = build_msi(&app(), b"MZ app de teste", b"\0\0\x01\0icone").unwrap();
        let mut package = Package::open(Cursor::new(bytes)).unwrap();
        assert_eq!(package.package_type(), PackageType::Installer);
        assert_eq!(package.summary_info().arch(), Some("x64"));
        for table in [
            "Property",
            "File",
            "Component",
            "Shortcut",
            "LaunchCondition",
            "Upgrade",
            "InstallExecuteSequence",
        ] {
            assert!(package.has_table(table), "{table}");
        }
        assert!(package.has_stream("app.cab"));
        let rows: Vec<(String, String)> = package
            .select_rows(msi::Select::table("Property"))
            .unwrap()
            .map(|row| {
                (
                    row[0].as_str().unwrap().to_owned(),
                    row[1].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        let get = |key: &str| rows.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        assert_eq!(get("ProductName").as_deref(), Some("Diário de Estudos"));
        assert_eq!(get("MSIINSTALLPERUSER").as_deref(), Some("1"));
        assert_eq!(get("ProductVersion").as_deref(), Some("1.2.0"));
    }

    /// No Windows (CI), instala e desinstala de verdade, em silêncio.
    #[cfg(windows)]
    #[test]
    fn instala_e_desinstala_com_msiexec() {
        let dir = std::env::temp_dir().join(format!("ferro-msi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut test_app = app();
        test_app.stem = format!("FerroTesteMsi{}", std::process::id());
        test_app.title = format!("Ferro Teste MSI {}", std::process::id());
        let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let path = dir.join("teste.msi");
        std::fs::write(
            &path,
            build_msi(&test_app, &exe, &crate::ico::ico_from_png(&[])).unwrap(),
        )
        .unwrap();
        let log = dir.join("instalar.log");
        let status = std::process::Command::new("msiexec")
            .args([
                "/i",
                &path.to_string_lossy(),
                "/qn",
                "/l*v",
                &log.to_string_lossy(),
            ])
            .status()
            .unwrap();
        let installed = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap())
            .join("Programs")
            .join(&test_app.title)
            .join(format!("{}.exe", test_app.stem));
        let log_text = std::fs::read(&log)
            .map(|bytes| {
                String::from_utf16_lossy(
                    &bytes
                        .chunks(2)
                        .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
        assert!(
            status.success(),
            "msiexec /i falhou: {status:?}\n{}",
            log_text
                .lines()
                .rev()
                .take(40)
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert!(
            installed.is_file(),
            "o app não foi instalado em {}",
            installed.display()
        );
        let status = std::process::Command::new("msiexec")
            .args(["/x", &path.to_string_lossy(), "/qn"])
            .status()
            .unwrap();
        assert!(status.success(), "msiexec /x falhou: {status:?}");
        assert!(
            !installed.exists(),
            "a desinstalação deixou o app para trás"
        );
    }
}
