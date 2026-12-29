#!/bin/sh
# Runs the Rust and the Blood command line on two equal pretend home folders and compares them.
# First build both: `cargo build --locked` and `blood build`. No internet and no real games are used.
main=$(cd "$(dirname "$0")/.." && pwd)
rust=$main/target/debug/proton-manager
blood=$main/proton-manager-blood/proton_manager
for app in "$rust" "$blood"; do
    [ -x "$app" ] || { echo "not built: $app"; exit 2; }
done
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT

# Both apps must see the same path, so each run gets a fresh copy at $work/home.
steam=$work/start/.local/share/Steam
mkdir -p "$steam/steamapps" "$steam/config"
touch "$steam/steam.sh"
for name in GE-Proton9-1 GE-Proton9-2; do
    tool=$steam/compatibilitytools.d/$name
    mkdir -p "$tool"
    touch "$tool/proton"
    printf '"compatibilitytools"\n{\n"compat_tools"\n{\n"%s"\n{\n"install_path" "."\n"display_name" "%s"\n"from_oslist" "windows"\n"to_oslist" "linux"\n}\n}\n}\n' "$name" "$name" > "$tool/compatibilitytool.vdf"
done
printf '"libraryfolders"\n{\n"0"\n{\n"path" "%s"\n"apps"\n{\n"620" "1"\n}\n}\n}\n' "$work/home/.local/share/Steam" > "$steam/steamapps/libraryfolders.vdf"
printf '"AppState"\n{\n"appid" "620"\n"name" "Portal 2"\n"StateFlags" "4"\n"installdir" "Portal 2"\n}\n' > "$steam/steamapps/appmanifest_620.acf"
printf '"InstallConfigStore"\n{\n"Software"\n{\n"Valve"\n{\n"Steam"\n{\n"CompatToolMapping"\n{\n"620"\n{\n"name" "GE-Proton9-1"\n"config" ""\n"priority" "250"\n}\n}\n}\n}\n}\n}\n' > "$steam/config/config.vdf"

# Two tools of Lutris with one name: the first is removed.
mkdir -p "$work/start/.local/share/lutris/runners/wine/same/bin" "$work/start/.local/share/lutris/runtime/dxvk/same/x64"
touch "$work/start/.local/share/lutris/runners/wine/same/bin/wine" "$work/start/.local/share/lutris/runtime/dxvk/same/x64/d3d11.dll"

# The Rust app shows Steam only when its program exists.
mkdir -p "$work/bin"
for name in steam lutris; do
    printf '#!/bin/sh\n' > "$work/bin/$name"
    chmod +x "$work/bin/$name"
done
programs=$work/bin:/usr/bin:/bin

# run APP NAME ARGS...: saves output, errors, exit code and the files left behind.
run() {
    app=$1 name=$2
    shift 2
    rm -rf "$work/home"
    cp -r "$work/start" "$work/home"
    /usr/bin/env -i HOME="$work/home" PATH="$programs" /usr/bin/timeout 20 "$app" "$@" > "$work/$name.out" 2> "$work/$name.err"
    echo "exit code $?" >> "$work/$name.out"
    # The order of the keys and the time of a change may differ in the history.
    history=$work/home/.config/proton-manager/history.json
    [ ! -f "$history" ] || python3 -I -c '
import json, sys
data = json.load(open(sys.argv[1]))
for game in data.values():
    for change in game:
        assert change["time"]
        change["time"] = "any"
json.dump(data, open(sys.argv[1], "w"), sort_keys=True)' "$history"
    (cd "$work/home" && find . -type f -exec sha256sum {} + | sort -k 2) > "$work/$name.files"
}

bad=0
same() {
    run "$rust" rust "$@"
    run "$blood" blood "$@"
    result=same
    for part in out err files; do
        diff -u "$work/rust.$part" "$work/blood.$part" > "$work/diff.$part" || result=DIFFERENT
    done
    echo "$result: $*"
    [ "$result" = same ] && return
    bad=$((bad + 1))
    cat "$work/diff.out" "$work/diff.err" "$work/diff.files"
}

same help
same --version
same launchers
same launchers --json
same list
same list --json
same --launcher nothing list
same --launcher
same tools
same tools --json
same search proton
same search proton --json
same search no-such-tool
same cache
same cache --json
same cache clear
same uninstall GE-Proton9-2
same uninstall GE-Proton9-1
same uninstall ../config
same uninstall no-such-folder
same --launcher lutris list --json
same --launcher lutris uninstall same
same no-such-command
same --json help
programs=$work/empty
echo "Next: Steam's folder is there, but its program is not"
same launchers
echo "different=$bad"
[ "$bad" = 0 ]
