#!/usr/bin/env bash
# Tira o libxkbcommon de dentro do AppImage e o reempacota no lugar.
#
# O linuxdeploy copia o libxkbcommon do Ubuntu 22.04 (onde o AppImage é
# gerado) para dentro do pacote. Em sistemas mais novos, o arquivo Compose do
# sistema usa teclas que essa versão antiga não conhece, e cada tela imprime
# avisos como `xkbcommon: ERROR: ... unrecognized keysym "dead_hamza"`. O
# libxkbcommon é dependência do GTK 3 e do WebKitGTK, então todo sistema que
# roda a IDE já o tem; usar o do sistema mantém a biblioteca e o Compose na
# mesma versão.
#
# Uso: scripts/appimage-sem-xkbcommon.sh Ferro.Studio_X_amd64.AppImage
# Requer: squashfs-tools (unsquashfs e mksquashfs).
set -euo pipefail

if [[ $# -ne 1 || ! -f $1 ]]; then
  echo "uso: $0 <arquivo.AppImage>" >&2
  exit 2
fi

appimage=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

chmod +x "$appimage"
# O AppImage é o runtime (ELF) seguido do squashfs; o próprio runtime diz onde
# o squashfs começa. Não precisa de FUSE.
offset=$("$appimage" --appimage-offset)
head -c "$offset" "$appimage" >"$work/runtime"

info=$(unsquashfs -s -o "$offset" "$appimage")
compression=$(sed -n 's/^Compression \([a-z0-9]*\).*/\1/p' <<<"$info")
block_size=$(sed -n 's/^Block size \([0-9]*\).*/\1/p' <<<"$info")
if [[ -z $compression || -z $block_size ]]; then
  echo "não foi possível ler o squashfs do AppImage:" >&2
  echo "$info" >&2
  exit 1
fi

unsquashfs -q -n -no-xattrs -d "$work/root" -o "$offset" "$appimage"

removed=$(find "$work/root" -name 'libxkbcommon.so*' -print -delete)
if [[ -z $removed ]]; then
  echo "o AppImage não tem libxkbcommon; nada a fazer."
  exit 0
fi
echo "removido de dentro do AppImage:"
echo "  ${removed//$work\/root\//}"

# Mesmo compressor e tamanho de bloco do original: o runtime só lê o que já lia.
mksquashfs "$work/root" "$work/squashfs" -comp "$compression" -b "$block_size" \
  -root-owned -noappend -no-xattrs -no-progress -quiet
cat "$work/runtime" "$work/squashfs" >"$work/novo.AppImage"
chmod 755 "$work/novo.AppImage"
mv "$work/novo.AppImage" "$appimage"
echo "reempacotado: $appimage"
