#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo_root"

raw_version="${1:-}"
if [[ -z "$raw_version" ]]; then
  raw_version="$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml)"
fi

pkgver="${raw_version#v}"
pkgver="${pkgver//-/.}"
if [[ ! "$pkgver" =~ ^[0-9A-Za-z._]+$ ]]; then
  echo "Versão inválida para pkgver do Arch Linux: '$raw_version' -> '$pkgver'" >&2
  exit 1
fi

output_dir="${2:-$repo_root/target/arch}"
mkdir -p "$output_dir"
output_dir="$(cd "$output_dir" && pwd)"

build_dir="$(mktemp -d "/tmp/ferro-arch-build-$$.XXXXXX")"
cleanup() {
  rm -rf "$build_dir"
}
trap cleanup EXIT

tar \
  --exclude="./.git" \
  --exclude="./target" \
  --exclude="./apps/desktop/node_modules" \
  --exclude="./apps/desktop/dist" \
  --exclude="./packaging/arch/*.tar.gz" \
  --exclude="./packaging/arch/*.pkg.tar.*" \
  --transform="s,^\.,ferro-studio-${pkgver}," \
  -czf "${build_dir}/ferro-studio-${pkgver}.tar.gz" \
  .

cp packaging/arch/PKGBUILD "${build_dir}/PKGBUILD"
sed -i "s/^pkgver=.*/pkgver=${pkgver}/" "${build_dir}/PKGBUILD"

if [[ "$(id -u)" -eq 0 ]]; then
  if ! id -u builder >/dev/null 2>&1; then
    useradd -m builder
  fi
  chown -R builder:builder "$build_dir"
  su - builder -c "cd '$build_dir' && PKGEXT='.pkg.tar.zst' makepkg --noconfirm"
else
  (cd "$build_dir" && PKGEXT='.pkg.tar.zst' makepkg --noconfirm)
fi

shopt -s nullglob
packages=("${build_dir}"/ferro-studio-*.pkg.tar.zst)
shopt -u nullglob

if [[ ${#packages[@]} -ne 1 ]]; then
  echo "Esperado exatamente 1 pacote .pkg.tar.zst, encontrados: ${#packages[@]}" >&2
  exit 1
fi

pkg_path="${packages[0]}"
pkg_list="$(tar --zstd -tf "$pkg_path")"
for required in \
  "usr/bin/ferro-desktop" \
  "usr/bin/ferro" \
  "usr/bin/ferro-studio" \
  "usr/share/applications/ferro-studio.desktop" \
  "usr/share/mime/packages/ferro-studio.xml" \
  "usr/share/icons/hicolor/scalable/apps/ferro-studio.svg" \
  "usr/share/licenses/ferro-studio/LICENSE" \
  "usr/lib/Ferro Studio/binaries/ferro" \
  "usr/lib/Ferro Studio/executores/ferro-executor-$(case "$(uname -m)" in aarch64) echo linux-arm64 ;; *) echo linux-x64 ;; esac)"; do
  if ! grep -Fxq "$required" <<<"$pkg_list"; then
    echo "Arquivo obrigatório ausente no pacote Arch: $required" >&2
    exit 1
  fi
done

pkg_name="$(basename "$pkg_path")"
cp "$pkg_path" "${output_dir}/${pkg_name}"
echo "Pacote Arch Linux gerado em: ${output_dir}/${pkg_name}"
