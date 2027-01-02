#!/usr/bin/env python3
"""Runs the real program against stand-in launchers and a server on this computer.

No launcher, account or internet is needed: ./offline.py [PROGRAM]

The program accepts only https, and trusts only the certificates of the system. So it runs
in a mount namespace of its own (`unshare`), where a certificate made for this run takes the
place of those. The system itself is not changed.
"""

import io
import json
import os
import shutil
import ssl
import subprocess
import sys
import tarfile
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PROGRAM = str(Path(__file__).resolve().parent / "proton_manager")

GAMES = {"620": "GE-Proton10-20", "400": "proton_9"}
ROWS = "".join(
    f'\t\t\t\t\t"{game}"\n\t\t\t\t\t{{\n\t\t\t\t\t\t"name"\t\t"{tool}"\n\t\t\t\t\t\t"config"\t\t""\n'
    f'\t\t\t\t\t\t"priority"\t\t"250"\n\t\t\t\t\t}}\n'
    for game, tool in GAMES.items()
)
CONFIG = (
    '"InstallConfigStore"\n{\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n\t\t\t{\n'
    '\t\t\t\t"CompatToolMapping"\n\t\t\t\t{\n' + ROWS + '\t\t\t\t}\n\t\t\t\t"KeepMe"\t\t"yes"\n'
    "\t\t\t}\n\t\t}\n\t}\n}\n"
)


HOST = "files.example.com"
# Where the system certificates can be; the program takes the first that is there.
TRUSTED = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/pki/tls/cacert.pem",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/etc/ssl/cert.pem",
]


def certificates(folder):
    """A certificate authority for this run, and a certificate for HOST signed by it."""
    ca, ca_key, cert, key, request, extra = (
        str(folder / name) for name in ["ca.pem", "ca.key", "cert.pem", "cert.key", "cert.csr", "extra"]
    )
    new_key = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
    Path(extra).write_text(f"subjectAltName=DNS:{HOST}\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\n")
    for command in [
        ["req", "-x509", *new_key, "-keyout", ca_key, "-out", ca, "-days", "2", "-subj", "/CN=Offline test CA",
         "-addext", "keyUsage=critical,keyCertSign"],
        ["req", *new_key, "-keyout", key, "-out", request, "-subj", f"/CN={HOST}"],
        ["x509", "-req", "-in", request, "-CA", ca, "-CAkey", ca_key, "-CAcreateserial", "-out", cert,
         "-days", "2", "-extfile", extra],
    ]:
        subprocess.run(["openssl", *command], check=True, capture_output=True)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    return ca, context


class Server(BaseHTTPRequestHandler):
    """A proxy that answers for HOST itself, with the files of one test, and refuses every other host."""

    protocol_version = "HTTP/1.1"

    def do_CONNECT(self):
        if self.path != f"{HOST}:443":
            self.answer(502, b"")
            return
        self.send_response(200)
        self.end_headers()
        self.close_connection = True
        try:
            with Offline.tls.wrap_socket(self.connection, server_side=True) as secure:
                Files(secure, self.client_address, self.server)
        except OSError:
            pass  # The program ended the connection; its own message says why.

    def answer(self, status, body):
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


class Files(Server):
    def do_GET(self):
        body = self.server.files.get(self.path.rsplit("/", 1)[-1])
        self.answer(404 if body is None else 200, body or b"")


def archive(folder, file, text):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as tar:
        info = tarfile.TarInfo(f"{folder}/{file}")
        info.size, info.mode = len(text), 0o755
        tar.addfile(info, io.BytesIO(text.encode()))
    return out.getvalue()


def tool_vdf(name):
    return f'"compatibilitytools"\n{{\n  "compat_tools"\n  {{\n    "{name}"\n    {{\n    }}\n  }}\n}}\n'


def names(folder):
    return sorted(entry.name for entry in folder.iterdir()) if folder.exists() else []


def steam_is_running():
    for comm in Path("/proc").glob("[0-9]*/comm"):
        try:
            if comm.read_text().strip() == "steam":
                return True
        except OSError:
            pass
    return False


class Offline(unittest.TestCase):
    maxDiff = None

    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        ca, cls.tls = certificates(Path(folder.name))
        places = {os.path.realpath(place) for place in TRUSTED if os.path.exists(place)}
        mounts = "".join(f"mount --bind '{ca}' '{place}' && " for place in sorted(places))
        cls.start = ["unshare", "--user", "--map-root-user", "--mount", "sh", "-c", mounts + 'exec "$@"', "sh"]

    def computer(self, files=None):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        server = ThreadingHTTPServer(("127.0.0.1", 0), Server)
        server.files = files or {}
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.proxy = f"http://127.0.0.1:{server.server_port}"
        self.address = f"https://{HOST}"
        self.write(".config/proton-manager/settings.json", json.dumps({"proxy": self.proxy}))
        for program in ["steam", "lutris", "heroic", "bottles"]:
            self.write(f"bin/{program}", "")

    def write(self, path, text):
        path = self.home / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def releases(self, provider, releases):
        """Stores a release list where the program keeps the ones it has downloaded."""
        found = [
            {"tag_name": tag, "assets": [{"name": file, "size": 1, "browser_download_url": f"{self.address}/{file}"}]}
            for tag, file in releases
        ]
        self.write(f".cache/proton-manager/{provider}.json", json.dumps(found))

    def run_program(self, *args):
        # Only the program itself gets the pretend PATH: `unshare`, `sh` and `mount` need the real one.
        env = ["env", "-i", f"HOME={self.home}", f"PATH={self.home / 'bin'}", f"XDG_DATA_DIRS={self.home / 'share'}"]
        return subprocess.run([*self.start, *env, PROGRAM, *args], capture_output=True, text=True, timeout=60)

    def good(self, *args):
        done = self.run_program(*args)
        self.assertEqual(done.returncode, 0, (args, done.stdout, done.stderr))
        return done.stdout

    def bad(self, *args):
        done = self.run_program(*args)
        self.assertNotEqual(done.returncode, 0, (args, done.stdout))
        return done.stderr

    def json(self, *args):
        return json.loads(self.good(*args, "--json"))

    # One test, because every part depends on whether a `steam` process exists.
    def test_steam_update_moves_games_and_waits_while_steam_runs(self):
        if steam_is_running():
            self.skipTest("close Steam to run this test")
        new = archive("GE-Proton11-19", "compatibilitytool.vdf", tool_vdf("GE-Proton11-19"))
        self.computer({"GE-Proton11-19.tar.gz": new})
        self.releases(
            "proton-ge", [("GE-Proton11-19", "GE-Proton11-19.tar.gz"), ("GE-Proton10-20", "GE-Proton10-20.tar.gz")]
        )
        tools = self.home / ".local/share/Steam/compatibilitytools.d"
        config = self.home / ".local/share/Steam/config/config.vdf"
        self.write(config, CONFIG)
        self.write(tools / "GE-Proton10-20/compatibilitytool.vdf", tool_vdf("GE-Proton10-20"))

        # Steam would overwrite an edit made now, so the game and its version must stay.
        script = self.home / "steam"
        script.write_text("#!/bin/sh\necho ready\nread -r wait\n")
        script.chmod(0o755)
        with subprocess.Popen([script], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as running:
            try:
                running.stdout.readline()
                self.assertTrue(steam_is_running())
                self.assertIn("close Steam first", self.bad("uninstall", "GE-Proton10-20"))
                self.assertIn("close Steam first", self.good("update"))
                self.assertEqual(names(tools), ["GE-Proton10-20", "GE-Proton11-19"])
                self.assertEqual(config.read_text(), CONFIG)
            finally:
                running.kill()

        shutil.rmtree(tools / "GE-Proton11-19")
        self.good("update")
        self.assertEqual(names(tools), ["GE-Proton11-19"])
        self.assertEqual(config.read_text(), CONFIG.replace("GE-Proton10-20", "GE-Proton11-19"))
        self.assertIn("up to date", self.good("update"))

        self.good("uninstall", "GE-Proton11-19")
        self.assertEqual(names(tools), [])
        left = config.read_text()
        self.assertNotIn('"620"', left)
        self.assertIn("proton_9", left)
        self.assertIn("KeepMe", left)

    def test_installs_into_the_folder_each_launcher_reads(self):
        self.computer(
            {
                "GE-Proton11-19.tar.gz": archive("GE-Proton11-19", "proton", "ge"),
                "wine-11.23-amd64.tar.gz": archive("wine-11.23-amd64", "bin/wine", "wine"),
                "dxvk-3.2.tar.gz": archive("dxvk-3.2", "x64/d3d11.dll", "dxvk"),
            }
        )
        self.releases("proton-ge", [("GE-Proton11-19", "GE-Proton11-19.tar.gz")])
        self.releases("wine-vanilla", [("11.23", "wine-11.23-amd64.tar.gz")])
        self.releases("dxvk-doitsujin", [("v3.2", "dxvk-3.2.tar.gz")])
        for root in [".local/share/lutris", ".config/heroic", ".local/share/bottles"]:
            (self.home / root).mkdir(parents=True)
        found = [line.split(" ")[0] for line in self.good("launchers").splitlines()]
        self.assertEqual(found, ["lutris", "heroic", "bottles"])

        lutris, heroic, bottles = ".local/share/lutris", ".config/heroic/tools", ".local/share/bottles"
        for launcher, tool, folder, file in [
            ("lutris", "proton-ge", f"{lutris}/runners/wine/GE-Proton11-19", "proton"),
            ("lutris", "wine-vanilla", f"{lutris}/runners/wine/wine-11.23-amd64", "bin/wine"),
            ("lutris", "dxvk-doitsujin", f"{lutris}/runtime/dxvk/dxvk-3.2", "x64/d3d11.dll"),
            ("heroic", "proton-ge", f"{heroic}/proton/GE-Proton11-19", "proton"),
            ("heroic", "wine-vanilla", f"{heroic}/wine/wine-11.23-amd64", "bin/wine"),
            ("bottles", "proton-ge", f"{bottles}/runners/GE-Proton11-19", "proton"),
            ("bottles", "wine-vanilla", f"{bottles}/runners/kron4ek-wine-11.23-amd64", "bin/wine"),
            ("bottles", "dxvk-doitsujin", f"{bottles}/dxvk/dxvk-3.2", "x64/d3d11.dll"),
        ]:
            with self.subTest(launcher=launcher, tool=tool):
                self.good("--launcher", launcher, "install", tool)
                folder = self.home / folder
                self.assertTrue((folder / file).is_file())
                self.assertIn(folder.name, self.good("--launcher", launcher, "list").splitlines())
                self.good("--launcher", launcher, "uninstall", folder.name)
                self.assertFalse(folder.exists())

    def test_a_failed_download_leaves_nothing_behind(self):
        self.computer({"GE-Proton11-19.tar.gz": archive("GE-Proton11-19", "proton", "ge")[:-6]})
        versions = ["GE-Proton11-19", "GE-Proton11-18"]
        self.releases("proton-ge", [(version, f"{version}.tar.gz") for version in versions])
        tools = self.home / ".local/share/Steam/compatibilitytools.d"
        tools.mkdir(parents=True)
        for version in versions:
            self.bad("install", "proton-ge", version)
            self.assertEqual(names(tools), [])

    def test_without_a_list_or_a_connection_it_reports_an_error(self):
        self.computer()
        self.assertIn("proton-manager:", self.bad("install", "proton-ge"))
        self.assertIn("no launcher was found", self.bad("list"))

    def test_commands_for_other_programs_print_json(self):
        self.computer()
        self.releases(
            "proton-ge", [("GE-Proton11-19", "GE-Proton11-19.tar.gz"), ("GE-Proton10-20", "GE-Proton10-20.tar.gz")]
        )
        self.write(".local/share/Steam/config/config.vdf", CONFIG)
        folder = self.home / ".local/share/Steam/compatibilitytools.d/GE-Proton10-20"
        self.write(folder / "compatibilitytool.vdf", tool_vdf("GE-Proton10-20"))

        self.assertEqual(self.json("list"), [{"tool": "proton-ge", "folder": folder.name, "path": str(folder)}])
        newest = self.json("list", "proton-ge")[0]
        self.assertEqual(newest["folder"], "GE-Proton11-19")
        self.assertEqual(newest["url"], f"{self.address}/GE-Proton11-19.tar.gz")
        update = [{"tool": "proton-ge", "installed": "GE-Proton10-20", "latest": "GE-Proton11-19"}]
        self.assertEqual(self.json("outdated"), update)
        # The commands of the Decky plugin and of mpm.toml.
        self.assertEqual(self.json("--launcher", "steam", "outdated"), update)
        self.assertEqual([tool["id"] for tool in self.json("search", "LUXTORPEDA")], ["luxtorpeda"])
        self.assertEqual(self.json("search", "no such tool"), [])

        cache = self.home / ".cache/proton-manager"
        self.assertEqual(self.json("cache")["path"], str(cache))
        self.assertGreater(self.json("cache")["size"], 0)
        self.good("cache", "clear")
        self.assertFalse((cache / "proton-ge.json").exists())
        self.assertTrue(folder.is_dir(), "clearing the cache must keep installed versions")
        self.bad("uninstall", "x", "--json")

    def test_commands_for_health_print_text_and_json(self):
        self.computer()
        self.write(".local/share/Steam/config/config.vdf", CONFIG)
        checks = self.json("check")
        self.assertIsInstance(checks, list)
        self.assertNotEqual(checks, [])
        for check in checks:
            self.assertEqual(set(check), {"name", "ok", "found", "problem", "fix"})
            self.assertIsInstance(check["ok"], bool)
        self.good("check")
        report = self.good("report")
        self.assertTrue(report.startswith("Proton Manager"))
        self.bad("report", "--json")
        self.assertEqual(self.good("version"), self.good("--version"))

    def test_a_tool_of_the_users_catalog_is_listed_and_needs_https(self):
        self.computer()
        mine = {"id": "mine", "title": "Mine", "category": "Proton", "releases": "https://example.com/mine.json"}
        self.write("mine.json", json.dumps({"tools": [mine]}))
        settings = {"proxy": self.proxy, "catalog": "~/mine.json"}
        self.write(".config/proton-manager/settings.json", json.dumps(settings))
        releases = [
            {
                "tag_name": tag,
                "assets": [{"name": f"{tag}.tar.gz", "browser_download_url": f"{scheme}://example.com/{tag}.tar.gz"}],
            }
            for tag, scheme in [("Mine-2", "http"), ("Mine-1", "https")]
        ]
        self.write(".cache/proton-manager/custom-mine.json", json.dumps(releases))
        self.assertEqual(self.good("list", "custom-mine"), "Mine-1\n")
        self.bad("list", "mine")


if __name__ == "__main__":
    if len(sys.argv) > 1 and not sys.argv[1].startswith("-"):
        PROGRAM = os.path.abspath(sys.argv.pop(1))
    unittest.main()
