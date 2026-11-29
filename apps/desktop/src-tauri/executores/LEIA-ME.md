# Executores dos programas .fer

O workflow de release grava aqui o `ferro-executor` de cada sistema, com o
nome `ferro-executor-<sistema>` (`.exe` no Windows): `windows-x64`,
`windows-arm64`, `linux-x64`, `linux-arm64`, `macos-arm64` e `macos-x64`.
A IDE os leva nos recursos do instalador para gerar executáveis e releases
de programas `.fer` para qualquer sistema, sem Rust instalado.

Em desenvolvimento, basta o executor do sistema atual:

```sh
cargo build --profile executor -p ferro-executor
```

A IDE o encontra no mesmo `target/` em que foi compilada.
