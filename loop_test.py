#!/usr/bin/env python3
"""Tests loop.py with a stand-in for the model, in a temporary repository: ./loop_test.py"""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import loop

GAPS = """# Open gaps

## How to do a task from this file

Rules.

### Rows

| Task | What | Needs | Status | Note |
|---|---|---|---|---|
| 1 | First | - | open | |
| 2A | Half | 1 | open | |
| 2B | Other half | 2A | open | |
| 3 | Ask | - | owner | wait |

### Task 1: First

- [ ] Do it.

### Task 2: Two parts

- [ ] **Part A:** one.
- [ ] **Part B:** two.

**Tests:** both.

### Task 3: Ask

- [ ] Wait.

## Where each checklist item is

- There: x
- Task 1: y
"""

# Does one small thing in each round and then stops, as a weak model does.
WEAK = """
import re, sys
from pathlib import Path
task = re.search(r"Do task (\\w+):", sys.stdin.read())[1]
gaps = Path("gaps.md")
text = gaps.read_text()
if not Path(task).exists():
    Path(task).write_text("work")
elif task == "1" and "- [ ] Do it." in text:
    gaps.write_text(text.replace("- [ ] Do it.", "- [x] Do it."))
elif task == "1":
    gaps.write_text(text.replace("- Task 1: y", "- There: y"))
else:
    gaps.write_text(text.replace("- [ ] **Part " + task[1], "- [x] **Part " + task[1]))
"""
GIVES_UP = """
from pathlib import Path
Path("half").write_text("work")
gaps = Path("gaps.md")
gaps.write_text(gaps.read_text().replace("| doing | |", "| blocked | no game |"))
"""
BREAKS_FILE = """
from pathlib import Path
Path("gaps.md").unlink()
"""


class Loop(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        self.addCleanup(vars(loop).update, {"ROOT": loop.ROOT, "GATE": loop.GATE, "ROUNDS": loop.ROUNDS})
        loop.ROOT, loop.GATE = Path(folder.name), [("check", "true")]
        os.chdir(folder.name)
        Path("gaps.md").write_text(GAPS)
        Path("sample.blood").write_text('test "tracked test" {}\n')
        Path(".gitignore").write_text("/target\n")
        for command in (
            f"init -q -b {loop.BRANCH}", "config user.name t", "config user.email t@example.com",
            "config commit.gpgsign false", "add -A", "commit -q -m start",
        ):
            subprocess.run(["git", *command.split()], check=True)

    def start(self, model):
        loop.main([sys.executable, "-c", model])
        return {task: row["status"] for task, row in loop.rows(Path("gaps.md").read_text()).items()}

    def git(self, *command):
        return loop.sh(["git", *command])

    def test_goes_on_when_the_model_stops_early(self):
        self.assertEqual(self.start(WEAK), {"1": "done", "2A": "done", "2B": "done", "3": "owner"})
        self.assertEqual(self.git("log", "--format=%s").splitlines(), [
            "feat: other half (task 2B)", "feat: half (task 2A)", "feat: first (task 1)", "start"])
        self.assertEqual(self.git("status", "--porcelain"), "")
        text = Path("gaps.md").read_text()
        self.assertNotIn("Task 2:", text)
        self.assertIn("### Task 3: Ask", text)

    def test_a_failing_gate_blocks_and_keeps_the_work(self):
        loop.GATE, loop.ROUNDS = [("check", "echo broken; false")], 4
        self.assertEqual(self.start(WEAK), {"1": "blocked", "2A": "open", "2B": "open", "3": "owner"})
        self.assertIn("task 1", self.git("stash", "list"))
        self.assertIn("exit 1", loop.rows(Path("gaps.md").read_text())["1"]["note"])
        self.assertEqual(self.git("status", "--porcelain"), "")

        self.git("stash", "pop")
        self.assertEqual(loop.rows(Path("gaps.md").read_text())["1"]["status"], "blocked")
        self.assertTrue(Path("1").exists())

    def test_giving_up_counts_the_second_time(self):
        self.assertEqual(self.start(GIVES_UP)["1"], "blocked")
        self.assertIn("no game", loop.rows(Path("gaps.md").read_text())["1"]["note"])
        self.assertTrue(Path("target/loop/task_1_2.log").exists())
        self.assertFalse(Path("target/loop/task_1_3.log").exists())

    def test_a_damaged_list_is_put_back(self):
        loop.ROUNDS = 2
        self.assertEqual(self.start(BREAKS_FILE), {"1": "blocked", "2A": "open", "2B": "open", "3": "owner"})

    def test_files_of_the_owner_stop_it(self):
        Path("mine").write_text("x")
        with self.assertRaises(SystemExit):
            self.start(WEAK)
        self.assertTrue(Path("mine").exists())
        self.assertEqual(self.git("stash", "list"), "")

    def test_the_real_list_has_steps_for_every_row(self):
        text = (Path(loop.__file__).parent / "gaps.md").read_text("utf-8")
        for task, row in loop.rows(text).items():
            if row["status"] != "done":
                self.assertTrue(loop.boxes(text, task)[0], f"task {task} has no steps")
                text = loop.finish(text, task)
        self.assertEqual({row["status"] for row in loop.rows(text).values()}, {"done"})


if __name__ == "__main__":
    unittest.main()
