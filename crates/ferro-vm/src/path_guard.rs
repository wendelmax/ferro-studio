use std::ffi::OsStr;
use std::path::{Component, Path};

/// `push` volta a interpretar cada componente como um caminho independente.
/// Por exemplo, `C:foto.png` pode ser `Normal` dentro de `pasta/C:foto.png`,
/// mas sozinho tem prefixo de unidade no Windows.
pub(crate) fn is_strict_component(name: &OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    // A mesma regra para unidades vale em hosts Unix, inclusive em testes.
    if matches!(bytes, [drive, b':', ..] if drive.is_ascii_alphabetic()) {
        return false;
    }
    let mut parts = Path::new(name).components();
    parts.next() == Some(Component::Normal(name)) && parts.next().is_none()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn strict_component_blocks_windows_prefix_reparse() {
        let part = Path::new(r"pasta\C:foto.png").components().nth(1).unwrap();
        assert!(matches!(part, Component::Normal(_)));
        assert!(matches!(
            Path::new(part.as_os_str()).components().next(),
            Some(Component::Prefix(_))
        ));
        assert!(!is_strict_component(part.as_os_str()));
        assert!(is_strict_component(OsStr::new("foto.png")));
    }
}
