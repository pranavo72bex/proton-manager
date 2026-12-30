#!/bin/sh
# Prepares a GitHub runner with Ubuntu 22.04: Clang 19, the libraries of the window, wgpu and Blood.
# It changes the system with sudo, so do not run it on your own computer.
set -eu
cd "$(dirname "$0")/.."
# Blood is not stable yet: a newer version can refuse this code. Raise it together with the code.
blood=0.0.25
sudo wget -qO /etc/apt/trusted.gpg.d/apt.llvm.org.asc https://apt.llvm.org/llvm-snapshot.gpg.key
echo "deb https://apt.llvm.org/jammy/ llvm-toolchain-jammy-19 main" | sudo tee /etc/apt/sources.list.d/llvm.list > /dev/null
sudo apt-get update -q
sudo apt-get install -qy clang-19 lld-19 patchelf unzip libwayland-dev libxcb1-dev libxcb-randr0-dev \
    libxkbcommon-dev libfreetype-dev libharfbuzz-dev libfontconfig-dev
sudo packaging/wgpu.sh /usr/local
sudo ldconfig
./install.sh --version "$blood"
"$HOME/.blood/bin/blood" pkg fetch
echo /usr/lib/llvm-19/bin >> "$GITHUB_PATH"
echo "$HOME/.blood/bin" >> "$GITHUB_PATH"
