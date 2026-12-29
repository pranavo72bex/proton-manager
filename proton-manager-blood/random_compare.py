#!/usr/bin/env python3
"""Compares the Rust and the Blood command line on random pretend home folders.

./random_compare.py [FIRST] [COUNT]: the same number always gives the same folder.
Build both first: `cargo build --locked` and `blood build`. No internet or real game is used.
"""

import difflib
import json
import os
import random
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
APPS = [HERE.parent / "target/debug/proton-manager", HERE / "proton_manager"]
VERSIONS = [
    "GE-Proton9-1", "GE-Proton9-27", "GE-Proton10-3", "GE-Proton10-20", "proton-cachyos-10.0-20260101-slr-x86_64",
    "Proton-Tkg-1", "wine-11.23-amd64", "wine-ge-8-26-x86_64", "dxvk-2.7", "dxvk-3.2", "vkd3d-proton-2.14",
    "Luxtorpeda", "My own tool", "ünï", "a'b", "-x", "GE-Proton10-3.old",
]
NAMES = [
    "Portal 2", 'The "Best" Game', "Back\\slash", "Ünï çödé 日本", "", "  spaces  ", "a/b", "tab\there", "{brace}",
    "colon: value", "# not a comment", "100% $HOME", "'single'", "x" * 300,
]
OPTIONS = [
    "", "%command%", 'PROTON_LOG=1 WINE="a b" %command%', "gamemoderun mangohud %command% -novid", 'X="un\\"even %command%',
    "a\\\\b", "PROTON_USE_WINED3D=1", "%command% %command%",
]


def quoted(text):
    escaped = text.replace("\\", "\\\\").replace('"', '\\"').replace("\t", "\\t")
    return f'"{escaped}"'


def vdf(tree, depth=0):
    tab, out = "\t" * depth, ""
    for key, value in tree.items():
        if isinstance(value, dict):
            out += f"{tab}{quoted(key)}\n{tab}{{\n{vdf(value, depth + 1)}{tab}}}\n"
        else:
            out += f"{tab}{quoted(key)}\t\t{quoted(value)}\n"
    return out


class Home:
    def __init__(self, seed, start, home):
        self.pick, self.start, self.home = random.Random(seed), start, home
        self.installed = {}
        self.write(".config/proton-manager/settings.json", json.dumps({"proxy": "http://127.0.0.1:9"}))
        # Both apps must know nothing of launchers that this computer has.
        self.programs = [name for name in ["steam", "lutris", "heroic"] if self.pick.random() < 0.9]
        for part in [self.steam, self.lutris, self.heroic, self.releases]:
            if self.pick.random() < 0.8:
                part()

    def write(self, path, text):
        path = self.start / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def games(self, highest=2_000_000):
        return self.pick.sample(range(1, highest), self.pick.randint(0, 5))

    def tools(self, folder, marks):
        """Installs some versions, and returns names to use: some are missing."""
        launcher = {".local/share/Steam": "steam", ".local/share/lutris": "lutris"}.get("/".join(folder.split("/")[:3]), "heroic")
        found = self.installed.setdefault(launcher, [])
        for name in self.pick.sample(VERSIONS, self.pick.randint(0, 5)):
            for mark in self.pick.sample(marks, self.pick.randint(1, len(marks))):
                self.write(f"{folder}/{name}/{mark}", "")
            if self.pick.random() < 0.7 and folder.endswith("compatibilitytools.d"):
                inside = {name: {"install_path": ".", "display_name": self.pick.choice([name, *NAMES])}}
                self.write(f"{folder}/{name}/compatibilitytool.vdf", vdf({"compatibilitytools": {"compat_tools": inside}}))
            found.append(name)
        # Most games use an installed version, so that removing it must change them.
        return [*found * 3, *self.pick.sample(VERSIONS, 2), "proton_9", ""]

    def steam(self):
        root = ".local/share/Steam"
        names = self.tools(f"{root}/compatibilitytools.d", ["proton", "version", "toolmanifest.vdf"])
        games = self.games()
        self.write(f"{root}/steam.sh", "")
        apps = {str(game): "1" for game in games}
        self.write(f"{root}/steamapps/libraryfolders.vdf",
                   vdf({"libraryfolders": {"0": {"path": str(self.home / root), "apps": apps}}}))
        for game in games:
            state = {"appid": str(game), "name": self.pick.choice(NAMES), "StateFlags": "4", "installdir": f"Game {game}"}
            self.write(f"{root}/steamapps/appmanifest_{game}.acf", vdf({"AppState": state}))
        chosen = [game for game in [0, *games] if self.pick.random() < 0.8]
        mapping = {
            str(game): {"name": self.pick.choice(names), "config": "", "priority": self.pick.choice(["75", "250"])}
            for game in chosen
        }
        steam = {"CompatToolMapping": mapping, "KeepMe": self.pick.choice(OPTIONS)}
        self.write(f"{root}/config/config.vdf", vdf({"InstallConfigStore": {"Software": {"Valve": {"Steam": steam}}}}))
        apps = {str(game): {"LaunchOptions": self.pick.choice(OPTIONS), "Playtime": "5"} for game in games}
        tree = {"UserLocalConfigStore": {"Software": {"Valve": {"Steam": {"apps": apps}}}}}
        self.write(f"{root}/userdata/1001/config/localconfig.vdf", vdf(tree))

    def lutris(self):
        root = ".local/share/lutris"
        names = self.tools(f"{root}/runners/wine", ["proton", "bin/wine"])
        self.tools(f"{root}/runtime/dxvk", ["x64/d3d11.dll"])
        data = sqlite3.connect(self.start / root / "pga.db") if (self.start / root).is_dir() else None
        if data is None:
            (self.start / root).mkdir(parents=True)
            data = sqlite3.connect(self.start / root / "pga.db")
        data.execute("CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT, directory TEXT, "
                     "installed INTEGER, configpath TEXT)")
        for game in self.games(5000):
            config = f"game-{game}"
            row = (game, self.pick.choice(NAMES), config, self.pick.choice(["wine", "wine", "linux"]),
                   self.pick.choice(["", str(self.home / f"Games/{game}")]), self.pick.choice([1, 1, 0]), config)
            data.execute("INSERT INTO games VALUES (?, ?, ?, ?, ?, ?, ?)", row)
            tool = self.pick.choice(names)
            text = f"# made by hand\ngame:\n  exe: /games/{game}/run.exe\n  args: {json.dumps(self.pick.choice(OPTIONS))}\n"
            if self.pick.random() < 0.8:
                text += f"wine:\n  version: {json.dumps(tool, ensure_ascii=False)}\n  dxvk: true\n"
            text += "system:\n  env:\n    KEEP: 'me'\n"
            self.write(f"{root}/games/{config}.yml", text)
        data.commit()
        data.close()
        if self.pick.random() < 0.5:
            self.write(f"{root}/runners/wine.yml", f"wine:\n  version: {json.dumps(self.pick.choice(names))}\n")

    def heroic(self):
        root = ".config/heroic"
        names = self.tools(f"{root}/tools/proton", ["proton"]) + self.tools(f"{root}/tools/wine", ["bin/wine"])

        def wine():
            kind = self.pick.choice(["proton", "wine"])
            name = self.pick.choice(names)
            tool = f"{self.home}/{root}/tools/{kind}/{name}/" + ("proton" if kind == "proton" else "bin/wine")
            return {"bin": tool, "name": self.pick.choice([name, f"Proton - {name}"]), "type": kind}

        games = [f"game{game}" for game in self.games()]
        installed = [
            {"app_name": game, "title": self.pick.choice(NAMES), "is_installed": True, "runner": "sideload",
             "install": {"platform": self.pick.choice(["Windows", "Windows", "linux"]), "executable": f"/games/{game}/a.exe"}}
            for game in games
        ]
        self.write(f"{root}/sideload_apps/library.json", json.dumps({"games": installed}))
        self.write(f"{root}/config.json", json.dumps({"defaultSettings": {"wineVersion": wine(), "keep": [1, 2.5, None]}}))
        for game in games:
            if self.pick.random() < 0.8:
                settings = {"wineVersion": wine(), "winePrefix": f"/prefix/{game}", "keep": self.pick.choice(NAMES)}
                self.write(f"{root}/GamesConfig/{game}.json",
                           json.dumps({game: settings, "version": "v0", "explicit": True}, indent=2, ensure_ascii=False))

    def releases(self):
        for tool, names in {
            "proton-ge": ["GE-Proton9-1", "GE-Proton9-27", "GE-Proton10-3", "GE-Proton10-20"],
            "wine-vanilla": ["11.23", "11.0-rc2", "9.0"],
            "dxvk-doitsujin": ["v2.7", "v3.2", "v2.7.1"],
        }.items():
            files = {"wine-vanilla": "wine-{}-amd64.tar.xz", "dxvk-doitsujin": "dxvk-{}.tar.gz"}
            found = []
            for name in self.pick.sample(names, self.pick.randint(0, len(names))):
                file = files.get(tool, "{}.tar.gz").format(name.removeprefix("v"))
                asset = {"name": file, "size": self.pick.randint(0, 10**9), "browser_download_url": f"https://example.com/{file}"}
                found.append({"tag_name": name, "assets": [asset], "body": self.pick.choice(NAMES),
                              "published_at": "2026-01-02T03:04:05Z"})
            self.write(f".cache/proton-manager/{tool}.json", json.dumps(found))

    def commands(self):
        general = [["launchers"], ["launchers", "--json"], ["cache"], ["cache", "--json"], ["list"]]
        yield from self.pick.sample(general, 2)
        for launcher in ["steam", "lutris", "heroic"]:
            use = ["--launcher", launcher]
            yield [*use, "list", "--json"]
            for tool in ["proton-ge", "wine-vanilla", "dxvk-doitsujin"]:
                if self.start.joinpath(f".cache/proton-manager/{tool}.json").exists():
                    yield [*use, "list", tool, *self.pick.choice([[], ["--json"]])]
            yield [*use, "tools", *self.pick.choice([[], ["--json"]])]
            folders = sorted(set(self.installed.get(launcher, [])))
            for folder in [*self.pick.sample(folders, min(3, len(folders))), self.pick.choice(VERSIONS)]:
                yield [*use, "uninstall", folder]


def fresh(home, start):
    shutil.rmtree(home, ignore_errors=True)
    shutil.copytree(start, home, symlinks=True)


def run(app, home, programs, command):
    env = {"HOME": str(home), "PATH": str(programs)}
    done = subprocess.run([app, *command], env=env, capture_output=True, timeout=60)
    return [f"exit code {done.returncode}", *done.stdout.decode(errors="replace").splitlines(), "--- errors",
            *done.stderr.decode(errors="replace").splitlines()]


def files(home):
    found = ["--- files"]
    for path in sorted(home.rglob("*")):
        name = path.relative_to(home)
        if path.name == "history.json":
            data = json.loads(path.read_text())
            for change in (change for game in data.values() for change in game):
                assert change["time"]
                change["time"] = "any"
            found.append(f"{name} {json.dumps(data, sort_keys=True)}")
        elif path.is_file():
            found += [f"{name}:", *path.read_bytes().decode(errors="replace").splitlines()]
        else:
            found.append(f"{name}/")
    return found


def compare(seed):
    different, moved = [], 0
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        start, home, programs = work / "start", work / "home", work / "bin"
        start.mkdir()
        programs.mkdir()
        made = Home(seed, start, home)
        (programs / "date").symlink_to("/usr/bin/date")  # Rust asks it for the time of a change.
        for name in made.programs:
            (programs / name).write_text("#!/bin/sh\n")
            (programs / name).chmod(0o755)

        def check(name, rust, blood):
            if rust != blood:
                lines = difflib.unified_diff(rust, blood, "rust", "blood", lineterm="", n=1)
                different.append(f"DIFFERENT: folder {seed}: {name}\n" + "\n".join(list(lines)[:40]))

        commands = list(made.commands())
        # Commands that only read share one copy of the home folder; it must stay as it was.
        reading = [command for command in commands if "uninstall" not in command]
        found = []
        for app in APPS:
            fresh(home, start)
            found.append(([run(app, home, programs, command) for command in reading], files(home)))
        for command, rust, blood in zip(reading, found[0][0], found[1][0]):
            check(" ".join(command), rust, blood)
        check("files after reading", found[0][1], found[1][1])
        for command in commands:
            if command in reading:
                continue
            both = []
            for app in APPS:
                fresh(home, start)
                both.append(run(app, home, programs, command) + files(home))
            check(" ".join(command), *both)
            moved += any("history.json " in line for line in both[0])
    return different, len(commands), moved


def main():
    first = int(sys.argv[1]) if len(sys.argv) > 1 else 1
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 200
    for app in APPS:
        if not os.access(app, os.X_OK):
            sys.exit(f"not built: {app}")
    with ProcessPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(compare, range(first, first + count)))
    bad = [text for different, _, _ in results for text in different]
    print("\n\n".join(bad[:20]))
    print(f"folders={count} commands={sum(done for _, done, _ in results)} "
          f"moved_games={sum(moved for _, _, moved in results)} different={len(bad)}")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
