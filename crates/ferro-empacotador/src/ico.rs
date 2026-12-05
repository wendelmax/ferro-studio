//! `.ico` com uma imagem PNG dentro (aceito desde o Windows Vista): o ícone
//! do app no instalador do Windows.

pub fn ico_from_png(png: &[u8]) -> Vec<u8> {
    // Largura e altura ficam no cabeçalho IHDR do PNG (bytes 16..24); 0 = 256.
    let dimension = |offset: usize| {
        png.get(offset..offset + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            .map_or(0, |value| if value >= 256 { 0 } else { value as u8 })
    };
    let mut ico = Vec::with_capacity(png.len() + 22);
    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    ico.push(dimension(16));
    ico.push(dimension(20));
    ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(png);
    ico
}

#[cfg(test)]
mod tests {
    #[test]
    fn cabecalho_ico_com_o_tamanho_do_png() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x80\0\0\x01\0".to_vec();
        let ico = super::ico_from_png(&png);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(
            (ico[6], ico[7]),
            (128, 0),
            "128 de largura; 256 de altura vira 0"
        );
        assert_eq!(&ico[22..], png.as_slice());
    }
}
