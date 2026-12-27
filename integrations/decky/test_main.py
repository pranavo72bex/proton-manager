import asyncio
import os
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest import mock

sys.modules["decky"] = decky = types.SimpleNamespace()

import main

STUB = """#!/bin/sh
case "$*" in
  "--launcher steam outdated --json") echo '[{"tool": "proton-ge", "installed": "a", "latest": "b"}]' ;;
  "--launcher steam update") echo "$HOME"; echo "libs:$LD_LIBRARY_PATH" ;;
esac
[ ! -e "$HOME/linger" ] || /bin/sleep 3 &
[ ! -e "$HOME/fail" ] || { echo "first" >&2; echo "no network" >&2; exit 1; }
"""


class Backend(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        decky.DECKY_USER_HOME = folder.name
        env = {"PATH": "/nowhere", "LD_LIBRARY_PATH": "/decky", "LD_LIBRARY_PATH_ORIG": "/own"}
        patch = mock.patch.dict(os.environ, env)
        patch.start()
        self.addCleanup(patch.stop)

    def add(self, name, time):
        path = self.home / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(STUB)
        path.chmod(0o755)
        os.utime(path, (time, time))
        return str(path)

    def call(self, name):
        async def run():
            plugin = main.Plugin()
            await plugin._main()
            try:
                return await getattr(plugin, name)()
            finally:
                await plugin._unload()

        return asyncio.run(run())

    def test_finds_the_program(self):
        with self.assertRaises(RuntimeError):
            main.program(self.home)
        new = self.add("Applications/Proton_Manager-2.AppImage", 200)
        self.add("Applications/Proton_Manager-1.AppImage", 100)
        self.assertEqual(main.program(self.home), new)
        command = self.add(".local/bin/proton-manager", 100)
        self.assertEqual(main.program(self.home), command)

    def test_runs_the_command_with_the_users_environment(self):
        self.add(".local/bin/proton-manager", 100)
        self.assertEqual(self.call("outdated")[0]["latest"], "b")
        self.assertEqual(self.call("update"), [str(self.home), "libs:/own"])

    def test_reports_the_last_line_of_an_error(self):
        self.add(".local/bin/proton-manager", 100)
        (self.home / "fail").touch()
        with self.assertRaisesRegex(RuntimeError, "^no network$"):
            self.call("update")

    def test_does_not_wait_for_a_process_the_command_leaves_behind(self):
        self.add(".local/bin/proton-manager", 100)
        (self.home / "linger").touch()
        start = time.monotonic()
        self.assertEqual(self.call("outdated")[0]["latest"], "b")
        self.assertLess(time.monotonic() - start, 2)

    def test_tells_about_an_update_once(self):
        self.add(".local/bin/proton-manager", 100)
        (self.home / "fail").touch()
        events, problems = [], []

        async def emit(*event):
            events.append(event)

        decky.emit = emit
        decky.logger = types.SimpleNamespace(warning=lambda *args: problems.append(args))

        async def run():
            plugin = main.Plugin()
            checks = 0
            outdated = plugin.outdated

            async def counted():
                nonlocal checks
                checks += 1
                return await outdated()

            async def until(done):
                async with asyncio.timeout(10):
                    while not done():
                        await asyncio.sleep(0.01)

            plugin.outdated = counted
            await plugin._main()
            await until(lambda: problems)
            (self.home / "fail").unlink()
            await until(lambda: events)
            seen = checks
            await until(lambda: checks > seen + 2)
            await plugin._unload()
            await asyncio.wait([plugin.checks])
            self.assertTrue(plugin.checks.cancelled())

        with mock.patch.multiple(main, FIRST_CHECK=0, CHECK_EVERY=0.01):
            asyncio.run(run())
        self.assertEqual(events, [("updates", ["b"])])


if __name__ == "__main__":
    unittest.main()
