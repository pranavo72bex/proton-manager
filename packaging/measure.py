#!/usr/bin/env python3
"""Measures the release build and redraws the graph in the README.

usage: packaging/measure.py "what this round changed"
       packaging/measure.py --compare    the Rust and the Blood program, in turn, for about 4 minutes

Opens the window for about 40 seconds. It runs in a home folder of its own, with 200 games and no network,
so each round measures the same work and your own files stay out of it.
"""
import csv
import datetime
import os
import subprocess
import sys
import tempfile
import time
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAM = ROOT / "proton-manager-blood/proton_manager"
# The library that `packaging/wgpu.sh target/wgpu` gets. The packages hold it beside the program.
WGPU = ROOT / "target/wgpu/lib/libwgpu_native.so"
RUST = ROOT / "target/release/proton-manager"
TABLE = ROOT / "docs/measurements.csv"
GRAPH = ROOT / "docs/measurements.svg"
METRICS = {"size_mb": "Program size, MB", "ram_mb": "RAM, idle window, MB", "cpu_ms": "CPU, idle window, ms per second", "start_ms": "Command line start, ms"}
SETTLE, SAMPLE, STARTS = 15, 20, 30

COMPARED = ROOT / "docs/comparison.csv"
COMPARISON = ROOT / "docs/comparison.svg"
MORE = METRICS | {"peak_mb": "Highest RAM, MB", "open_ms": "CPU to open the window, ms"}
ROUNDS = 3


def make_home(home):
    apps = home / ".local/share/Steam/steamapps"
    apps.mkdir(parents=True)
    (home / ".local/share/Steam/config").mkdir()
    for number in range(1000, 1200):
        folder = f"Game {number}"
        (apps / "common" / folder).mkdir(parents=True)
        text = f'"AppState"\n{{\n\t"appid"\t\t"{number}"\n\t"name"\t\t"{folder}"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"{folder}"\n}}\n'
        (apps / f"appmanifest_{number}.acf").write_text(text)
    # The app looks for Steam's program too; this one is empty and never runs.
    (home / "bin").mkdir()
    (home / "bin/steam").touch()
    settings = home / ".config/proton-manager/settings.json"
    settings.parent.mkdir(parents=True)
    settings.write_text('{"proxy":"http://127.0.0.1:9"}')


def cpu_ns(pid):
    return sum(int(path.read_text().split()[0]) for path in Path(f"/proc/{pid}/task").glob("*/schedstat"))


def cpu_ms(pid):
    """All processor time so far, also of threads that have ended."""
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) * 1000 / os.sysconf("SC_CLK_TCK")


def measure(program=PROGRAM, library=WGPU):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as home:
        make_home(Path(home))
        own = ("XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME", "NO_PROXY", "no_proxy")
        env = {key: value for key, value in os.environ.items() if key not in own} | {"HOME": home, "LANG": "C.UTF-8", "PATH": f"{home}/bin:{os.environ['PATH']}"}
        if library:
            env["LD_LIBRARY_PATH"] = str(library.parent)
        starts = []
        for _ in range(STARTS):
            begin = time.perf_counter()
            subprocess.run([program, "list"], env=env, check=True, stdout=subprocess.DEVNULL)
            starts.append((time.perf_counter() - begin) * 1000)
        # Without a network it reports every release list it cannot load.
        window = subprocess.Popen([program], env=env, stderr=subprocess.DEVNULL)
        try:
            time.sleep(SETTLE)
            if window.poll() is not None:
                sys.exit("the window closed before it was measured")
            opened = cpu_ms(window.pid)
            before, begin = cpu_ns(window.pid), time.perf_counter()
            time.sleep(SAMPLE)
            if window.poll() is not None:
                sys.exit("the window closed before it was measured")
            cpu = (cpu_ns(window.pid) - before) / 1e6 / (time.perf_counter() - begin)
            status = Path(f"/proc/{window.pid}/status").read_text()
        finally:
            window.kill()
            window.wait()
    ram = int(status.split("VmRSS:")[1].split()[0]) / 1024
    peak = int(status.split("VmHWM:")[1].split()[0]) / 1024
    size = program.stat().st_size + (library.stat().st_size if library else 0)
    # The fastest start is the one that other programs disturbed least.
    return {"size_mb": f"{size / 1e6:.1f}", "ram_mb": f"{ram:.0f}", "cpu_ms": f"{cpu:.2f}", "start_ms": f"{min(starts):.1f}", "peak_mb": f"{peak:.0f}", "open_ms": f"{opened:.0f}"}


def draw(rows):
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 420" font-family="sans-serif" role="img">',
        "<title>Measurements of each improvement round; lower is better</title>",
        '<rect width="800" height="420" rx="8" fill="#fff" stroke="#d0d7de"/>',
    ]
    for index, (key, title) in enumerate(METRICS.items()):
        left, top = 30 + index % 2 * 390, 20 + index // 2 * 200
        values = [float(row[key]) for row in rows]
        # Every axis starts at zero, so a small change does not look like a big one.
        highest = max(values) * 1.15 or 1
        step = 310 / max(len(rows) - 1, 1)
        points = [(left + 15 + i * step, top + 150 - value / highest * 110) for i, value in enumerate(values)]
        parts.append(f'<text x="{left}" y="{top + 14}" font-size="14" font-weight="bold" fill="#1f2328">{title}</text>')
        parts.append(f'<path d="M{left} {top + 150}h340" stroke="#d0d7de"/>')
        line = " ".join(f"{x:.1f},{y:.1f}" for x, y in points)
        parts.append(f'<polyline points="{line}" fill="none" stroke="#0969da" stroke-width="2"/>')
        every = -(-len(rows) // 10)
        for i, (x, y) in enumerate(points):
            parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.5" fill="#0969da"><title>{escape(rows[i]["change"])}</title></circle>')
            if (len(rows) - 1 - i) % every == 0:
                parts.append(f'<text x="{x:.1f}" y="{y - 9:.1f}" font-size="11" text-anchor="middle" fill="#1f2328">{rows[i][key]}</text>')
                parts.append(f'<text x="{x:.1f}" y="{top + 166}" font-size="11" text-anchor="middle" fill="#59636e">{rows[i]["round"]}</text>')
    parts.append('<text x="400" y="408" font-size="12" text-anchor="middle" fill="#59636e">Improvement round; lower is better</text></svg>\n')
    GRAPH.write_text("\n".join(parts))


def draw_comparison(rows):
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 420" font-family="sans-serif" role="img">',
        "<title>The Rust and the Blood program compared; lower is better</title>",
        '<rect width="800" height="420" rx="8" fill="#fff" stroke="#d0d7de"/>',
    ]
    for index, (key, title) in enumerate(MORE.items()):
        left, top = 30 + index % 2 * 390, 20 + index // 2 * 125
        highest = max(float(row[key]) for row in rows) or 1
        parts.append(f'<text x="{left}" y="{top + 14}" font-size="14" font-weight="bold" fill="#1f2328">{title}</text>')
        for i, row in enumerate(rows):
            y, width, color = top + 26 + i * 34, float(row[key]) / highest * 220, ("#59636e", "#0969da")[i]
            parts.append(f'<text x="{left}" y="{y + 17}" font-size="12" fill="#1f2328">{row["program"]}</text>')
            parts.append(f'<rect x="{left + 45}" y="{y}" width="{width:.1f}" height="24" fill="{color}"/>')
            parts.append(f'<text x="{left + 51 + width:.1f}" y="{y + 17}" font-size="12" fill="#1f2328">{row[key]}</text>')
    parts.append('<text x="400" y="408" font-size="12" text-anchor="middle" fill="#59636e">Lower is better. The size of Blood includes its graphics library.</text></svg>\n')
    COMPARISON.write_text("\n".join(parts))


def compare():
    if not RUST.exists():
        sys.exit("run `cargo build --release --locked` first")
    programs = {"Rust": (RUST, None), "Blood": (PROGRAM, WGPU)}
    found = {name: [] for name in programs}
    for _ in range(ROUNDS):
        for name, program in programs.items():
            found[name].append(measure(*program))
            print(name, found[name][-1], flush=True)
    rows = [{"program": name, "date": datetime.date.today().isoformat()} | {key: sorted((one[key] for one in runs), key=float)[ROUNDS // 2] for key in MORE} for name, runs in found.items()]
    with COMPARED.open("w", newline="") as file:
        table = csv.DictWriter(file, rows[0], lineterminator="\n")
        table.writeheader()
        table.writerows(rows)
    draw_comparison(rows)


def main():
    for path, how in ((PROGRAM, "blood build"), (WGPU, "packaging/wgpu.sh target/wgpu")):
        if not path.exists():
            sys.exit(f"run `{how}` first")
    if sys.argv[1:] == ["--compare"]:
        return compare()
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    rows = list(csv.DictReader(TABLE.open())) if TABLE.exists() else []
    row = {"round": str(len(rows)), "date": datetime.date.today().isoformat(), "change": sys.argv[1]} | {key: value for key, value in measure().items() if key in METRICS}
    rows.append(row)
    with TABLE.open("w", newline="") as file:
        table = csv.DictWriter(file, row, lineterminator="\n")
        table.writeheader()
        table.writerows(rows)
    draw(rows)
    print(", ".join(f"{title}: {row[key]}" for key, title in METRICS.items()))


if __name__ == "__main__":
    main()
