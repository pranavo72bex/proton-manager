"""Decky Loader backend: runs the proton-manager command for native Steam."""

import asyncio
import json
import os
import shutil
from pathlib import Path

import decky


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

    async def _unload(self):
        if self.process and self.process.returncode is None:
            self.process.terminate()

    async def _run(self, *args):
        home = Path(decky.DECKY_USER_HOME)
        async with self.lock:
            self.process = await asyncio.create_subprocess_exec(
                program(home), "--launcher", "steam", *args,
                env=environment(home),
                stdin=asyncio.subprocess.DEVNULL,
                stdout=asyncio.subprocess.PIPE,
                stderr=asyncio.subprocess.PIPE,
            )
            out, err = await self.process.communicate()
        if self.process.returncode:
            lines = err.decode(errors="replace").strip().splitlines()
            raise RuntimeError(lines[-1] if lines else "Proton Manager stopped with an error.")
        return out.decode(errors="replace")

    async def outdated(self):
        return json.loads(await self._run("outdated", "--json"))

    async def update(self):
        return (await self._run("update")).splitlines()
