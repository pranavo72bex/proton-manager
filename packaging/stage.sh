#!/bin/sh
# Puts the built program and its wgpu library into a folder, as the packages hold them.
# Usage: packaging/stage.sh FOLDER, after `blood build`. Needs patchelf.
set -eu
to=${1:?usage: stage.sh FOLDER}
here=$(dirname "$0")
install -Dm755 "$here/../proton-manager-blood/proton_manager" "$to/bin/proton-manager"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
"$here/wgpu.sh" "$work"
install -Dm755 -t "$to/lib/proton-manager" "$work/lib/libwgpu_native.so"
# The program must use its own copy: other versions of the library do not fit.
patchelf --set-rpath '$ORIGIN/../lib/proton-manager' "$to/bin/proton-manager"
