"""Decky Loader backend: runs the proton-manager command for native Steam."""

import asyncio
import json
import os
import shutil
import tempfile
from pathlib import Path

import decky

# Seconds. The first check waits until the network and the interface are up.
FIRST_CHECK = 60
CHECK_EVERY = 6 * 60 * 60


def program(home):
    """The command from PATH or ~/.local/bin, or else the newest AppImage in ~/Applications."""
    path = os.pathsep.join([os.environ.get("PATH", os.defpath), str(home / ".local/bin")])
    found = shutil.which("proton-manager", path=path)
    if found:
        return found
    images = (home / "Applications").glob("Proton_Manager*.AppImage")
    images = [image for image in images if os.access(image, os.X_OK)]
    if not images:
        raise RuntimeError("Proton Manager was not found. Put its AppImage in ~/Applications and make it executable.")
    return str(max(images, key=lambda image: image.stat().st_mtime))


def environment(home):
    env = {**os.environ, "HOME": str(home)}
    # Decky Loader points this at its own bundled libraries.
    original = env.pop("LD_LIBRARY_PATH_ORIG", None)
    env.pop("LD_LIBRARY_PATH", None)
    if original:
        env["LD_LIBRARY_PATH"] = original
    return env


class Plugin:
    async def _main(self):
        self.lock = asyncio.Lock()
        self.process = None
        self.checks = asyncio.create_task(self._check())

    async def _unload(self):
        self.checks.cancel()
        if self.process and self.process.returncode is None:
            self.process.terminate()

    async def _check(self):
        """Tells the interface about each update once, until Decky Loader restarts."""
        told = set()
        await asyncio.sleep(FIRST_CHECK)
        while True:
            try:
                found = {(tool["tool"], tool["latest"]) for tool in await self.outdated()}
                if found - told:
                    await decky.emit("updates", sorted(latest for _, latest in found - told))
                    told |= found
            except Exception as e:
                decky.logger.warning("The check for updates failed: %s", e)
            await asyncio.sleep(CHECK_EVERY)

    async def _run(self, *args):
        home = Path(decky.DECKY_USER_HOME)
        # Files, not pipes: the AppImage's cleanup process keeps a pipe open long after the command ends.
        async with self.lock:
            with tempfile.TemporaryFile() as out_file, tempfile.TemporaryFile() as err_file:
                self.process = await asyncio.create_subprocess_exec(
                    program(home), "--launcher", "steam", *args,
                    env=environment(home),
                    stdin=asyncio.subprocess.DEVNULL,
                    stdout=out_file,
                    stderr=err_file,
                )
                await self.process.wait()
                out_file.seek(0)
                err_file.seek(0)
                out, err = out_file.read(), err_file.read()
        if self.process.returncode:
            lines = err.decode(errors="replace").strip().splitlines()
            raise RuntimeError(lines[-1] if lines else "Proton Manager stopped with an error.")
        return out.decode(errors="replace")

    async def outdated(self):
        return json.loads(await self._run("outdated", "--json"))

    async def update(self):
        return (await self._run("update")).splitlines()
