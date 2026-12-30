#!/bin/sh
# Gets the wgpu library that draws the window, checks it and puts it into a folder.
# Usage: packaging/wgpu.sh FOLDER [x86_64|aarch64]. Makes FOLDER/lib and FOLDER/include/webgpu.
set -eu
version=v29.0.1.1
to=${1:?usage: wgpu.sh FOLDER [x86_64|aarch64]}
arch=${2:-$(uname -m)}
case $arch in
    x86_64) sum=95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a ;;
    aarch64) sum=015fcdf1dbae82e614a783cc38017e5399ae0927a889fe9b69c9b664bc61b47a ;;
    *) echo "no wgpu library for $arch" >&2; exit 2 ;;
esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 3 -o "$work/wgpu.zip" "https://github.com/gfx-rs/wgpu-native/releases/download/$version/wgpu-linux-$arch-release.zip"
echo "$sum  $work/wgpu.zip" | sha256sum -c --quiet
unzip -q "$work/wgpu.zip" -d "$work/out"
# Debug names are a fifth of the file. The strip of this computer cannot read other processors.
[ "$arch" != "$(uname -m)" ] || strip --strip-unneeded "$work/out/lib/libwgpu_native.so"
install -Dm755 -t "$to/lib" "$work/out/lib/libwgpu_native.so"
install -Dm644 -t "$to/include/webgpu" "$work/out/include/webgpu/webgpu.h" "$work/out/include/webgpu/wgpu.h"
