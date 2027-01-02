#!/usr/bin/env python3
"""Does the tasks of gaps.md one after another, until no row can be taken.

  ./loop.py                     Claude Code with its default model
  ./loop.py --model haiku       options that start with "-" go to Claude Code
  ./loop.py PROGRAM [ARGS...]   any other agent that reads its prompt from standard input

A model that stops early does no harm here: this script, not the model, chooses the task, runs
the gate, commits, pushes to the pull request of BRANCH, and starts a fresh model until the task
is finished or blocked.
Stop it with Ctrl+C. The next start goes on with the row that is `doing`. Logs: target/loop/.
"""

import fcntl
import os
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
GAPS = Path("gaps.md")
LOGS = Path("target/loop")
BRANCH = "chore/blood-0.0.28"
OWN_FILES = ["loop.py", "loop_test.py"]
ROUNDS = 8  # fresh models for one task before it is blocked
ROUND_LIMIT = 2 * 60 * 60
GATE_LIMIT = 30 * 60
WAIT = 10 * 60  # after an agent that failed to run, such as at a usage limit
FAILURES = 36  # six hours: longer than a usage limit lasts
GATE = [
    ("check", "blood check"),
    ("test", "blood test"),
    ("lint", "blood lint"),
    ("build", "blood build --opt=z --lto=full"),
    ("offline", "python3 offline.py"),
]
DECKY = ("decky", "cd integrations/decky && npm test && npm run build")

PROMPT = """You work alone in this repository. Nobody can answer questions. Do task {task}: {what}.

Your work from earlier rounds is still in the files: run `git status --short` and `git diff` first, and go on from there.

{problem}RULES OF THIS ROUND
- Do only task {task}, and all of it. Do not stop after a plan or a part, and do not ask whether to go on.
- In gaps.md, change `- [ ]` to `- [x]` for each step of task {task} directly after you finished it. Tick only what is really done. If a step turns out not to be needed, tick it and add the reason to its line.
- Do not remove the task's text or boxes, and do not change the table of rows. The script does that.
- Never commit, stash, reset, push or switch the branch. The script commits.
- Run commands in the foreground and wait for them. Use `blood check` after each file and `blood test -k "name"` for your tests. The script runs the full gate after you.
- Put temporary files in /tmp, not in the repository.
- Only if the task needs something you cannot get (a real game, a program, a person): in the row of task {task}, write `blocked` as the status and the reason as the note.
- Before you end, look at the boxes of task {task} again. If one is still `- [ ]`, go on working.

{how}
THE TASK{only}

{section}"""


def sh(command, **options):
    return subprocess.run(command, text=True, capture_output=True, check=True, **options).stdout


def say(text):
    print(time.strftime("%H:%M"), text, flush=True)


def rows(text):
    """The table of tasks: {"6A": {"what", "needs", "status", "note"}}, in its order."""
    found = {}
    for line in text.splitlines():
        cells = [cell.strip() for cell in line.split("|")]
        if len(cells) >= 7 and re.fullmatch(r"\d+(\.\d+|[A-Z])?", cells[1]):
            needs = re.findall(r"[\w.]+", cells[3])
            note = "|".join(cells[5:-1]).strip()
            found[cells[1]] = {"what": cells[2], "needs": needs, "status": cells[4], "note": note}
    return found


def set_row(text, task, status, note):
    row = rows(text)[task]
    needs = ", ".join(row["needs"]) or "-"
    line = f"| {task} | {row['what']} | {needs} | {status} | {note.replace('|', '/')} |".replace("|  |", "| |")
    return re.sub(rf"^\| *{re.escape(task)} *(\|[^|\n]*){{4,}}\|$", lambda _: line, text, count=1, flags=re.M)


def next_task(table):
    for task, row in table.items():
        if row["status"] == "doing":
            return task
    for task, row in table.items():
        if row["status"] == "open" and all(table.get(n, {}).get("status") == "done" for n in row["needs"]):
            return task
    return None


def number(task):
    return re.match(r"\d+", task)[0]


def under_heading(text, title):
    """Start and end of a heading with everything below it, or None."""
    start = re.search(rf"^(#+) {title}", text, re.M)
    if not start:
        return None
    end = re.compile(rf"^#{{1,{len(start[1])}}} ", re.M).search(text, start.end())
    return start.start(), end.start() if end else len(text)


def whole_task(text, task):
    return under_heading(text, f"Task {number(task)}:")


def own_part(text, task):
    """Start and end of what one row covers: a task, a "Step 2.3" or a "Part A"."""
    if "." in task:
        return under_heading(text, f"Step {re.escape(task)}:")
    span = whole_task(text, task)
    if span is None or task.isdigit():
        return span
    start = re.compile(rf"^.*\*\*Part {task[-1]}\b", re.M).search(text, *span)
    if not start:
        return None
    end = re.compile(r"^.*\*\*(Part [A-Z]\b|Tests?:)", re.M).search(text, start.end(), span[1])
    return start.start(), end.start() if end else span[1]


def boxes(text, task):
    """All steps of a task, and those that are not ticked."""
    span = own_part(text, task)
    lines = text[slice(*span)].splitlines() if span else []
    steps = [line.strip() for line in lines if re.match(r"\s*- \[[ xX]\]", line)]
    return steps, [step for step in steps if step.startswith("- [ ]")]


def last_of_task(text, task):
    others = (row for key, row in rows(text).items() if key != task and number(key) == number(task))
    return all(row["status"] == "done" for row in others)


def finish(text, task):
    """Takes the finished task out of the file and sets its row to `done`."""
    start, end = whole_task(text, task) if last_of_task(text, task) else own_part(text, task)
    return set_row(text[:start] + text[end:], task, "done", rows(text)[task]["note"])


def old_lines(text, task):
    """Lines of the checklists that still give a finished task as the place to look."""
    span = under_heading(text, "Where each checklist item is")
    if span is None or not last_of_task(text, task):
        return []
    pattern = rf"^- Tasks? [\d, ]*\b{number(task)}\b[^:\n]*:.*$"
    return [match[0] for match in re.finditer(pattern, text[slice(*span)], re.M)]


def repair(before, after, task):
    """gaps.md after a round, without changes that only this script may make."""
    old, new = rows(before), rows(after)
    if not old.keys() <= new.keys() or len(boxes(after, task)[0]) < len(boxes(before, task)[0]):
        return before, "You removed rows or steps from gaps.md. The file was put back: tick the boxes again."
    for key, row in old.items():
        if key != task and new[key]["status"] != row["status"]:
            after = set_row(after, key, row["status"], row["note"])
    if new[task]["status"] not in ("doing", "blocked"):
        after = set_row(after, task, "doing", new[task]["note"])
    return after, ""


def run(command, log, limit, prompt=None):
    """Runs a command with its output in a log. Nothing it started is left behind."""
    with open(log, "w+", encoding="utf-8") as output:
        process = subprocess.Popen(
            command, shell=isinstance(command, str), stdout=output, stderr=subprocess.STDOUT,
            stdin=subprocess.PIPE if prompt else subprocess.DEVNULL, text=True, start_new_session=True,
        )
        try:
            process.communicate(prompt, timeout=limit)
            code = process.returncode
        except subprocess.TimeoutExpired:
            code = None
        finally:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()
    return code


def tail(log, lines):
    return "\n".join(log.read_text("utf-8", "replace").splitlines()[-lines:])[-6000:]


def count_tests(revision=None):
    command = ["git", "grep", "-hE"]
    if revision is None:
        command.append("--untracked")
    command += ["-e", r'^\s*test "']
    if revision is not None:
        command.append(revision)
    found = subprocess.run([*command, "--", "*.blood"], text=True, capture_output=True)
    if found.returncode not in (0, 1):
        raise RuntimeError(f"Cannot count Blood tests: {found.stderr.strip()}")
    return len(found.stdout.splitlines())


def gate():
    """Empty if every check passed, else what the next model must know."""
    before, now = count_tests("HEAD"), count_tests()
    if now < before:
        return f"There were {before} tests and now there are {now}. Put the removed tests back."
    steps = GATE + ([DECKY] if sh(["git", "status", "--porcelain", "integrations/decky"]) else [])
    for name, command in steps:
        say(f"  gate: {name}")
        log = LOGS / f"gate_{name}.log"
        code = run(command, log, GATE_LIMIT)
        end = tail(log, 60)
        if name == "test" and code == 0 and not ("failed=0" in end and "refused=0" in end):
            code = "0, but without failed=0 and refused=0"
        if code != 0:
            result = f"took over {GATE_LIMIT // 60} minutes" if code is None else f"ended with exit {code}"
            return f"`{command}` {result}. Find the cause and fix it. The full log is {log}. Its end:\n\n{end}"
    return ""


def prompt_for(text, task, problem):
    part = "" if task.isdigit() else f" (the text has all parts; yours is only {task})"
    return PROMPT.format(
        task=task, what=rows(text)[task]["what"], only=part,
        problem=f"THE LAST ROUND DID NOT FINISH THE TASK\n{problem}\n\n" if problem else "",
        how=text[slice(*under_heading(text, "How to do a task from this file"))],
        section=text[slice(*whole_task(text, task))],
    )


def commit(message):
    sh(["git", "add", "-A"])
    sh(["git", "commit", "-m", message])
    pushed = subprocess.run(["git", "push", "-q", "origin", BRANCH], text=True, capture_output=True, stdin=subprocess.DEVNULL)
    if pushed.returncode:  # the next push takes this commit along
        say(f"  not pushed: {pushed.stderr.strip()[:200]}")


def block(task, reason):
    """Keeps the work in a stash, so that the next task starts with clean files."""
    name = f"task {task}"
    original = rows(sh(["git", "show", f"HEAD:{GAPS}"]))[task]
    GAPS.write_text(set_row(GAPS.read_text("utf-8"), task, original["status"], original["note"]), "utf-8")
    sh(["git", "reset", "--", str(GAPS)])
    sh(["git", "stash", "push", "-u", "-m", name])
    note = " ".join(f"{reason} (stash: {name})".split())
    GAPS.write_text(set_row(GAPS.read_text("utf-8"), task, "blocked", note), "utf-8")
    commit(f"docs: task {task} is blocked")
    say(f"task {task}: blocked: {note}")


def one_round(agent, task, turn, problem):
    """One fresh model. Returns "done", "blocked", or the problem that the next one must solve."""
    before, head = GAPS.read_text("utf-8"), sh(["git", "rev-parse", "HEAD"]).strip()
    log, failures = LOGS / f"task_{task}_{turn}.log", 0
    say(f"task {task}: round {turn} of {ROUNDS}, {log}")
    while (code := run(agent, log, ROUND_LIMIT, prompt_for(before, task, problem))) not in (0, None):
        failures += 1
        if failures == FAILURES:
            sys.exit(f"The agent cannot run. Its output:\n{tail(log, 15)}")
        say(f"  the agent ended with exit {code}, next try in {WAIT // 60} minutes: {tail(log, 1)}")
        time.sleep(WAIT)
    if sh(["git", "branch", "--show-current"]).strip() != BRANCH:
        sys.exit(f"The model left the branch {BRANCH}. Look at `git status` before you start again.")
    if sh(["git", "rev-parse", "HEAD"]).strip() != head:
        sh(["git", "reset", "--soft", head])  # the files stay; only a commit that skipped the gate goes

    text, damage = repair(before, GAPS.read_text("utf-8") if GAPS.exists() else "", task)
    row = rows(text)[task]
    stuck = row["status"] == "blocked"
    GAPS.write_text(set_row(text, task, "doing", "" if stuck else row["note"]), "utf-8")
    if damage:
        return damage
    if stuck:
        if turn > 1 and row["note"]:
            block(task, row["note"])
            return "blocked"
        return f"It was given up with this reason: {row['note'] or 'none'}. Try another way. If it is true, write `blocked` and the reason again."
    steps, left = boxes(text, task)
    if not steps:
        sys.exit(f"Task {task} has no steps (`- [ ]`) in gaps.md. Add them, then start again.")
    if left:
        return "These steps are not ticked. Do them:\n" + "\n".join(left)
    if old := old_lines(text, task):
        return 'In "Where each checklist item is" of gaps.md, move these lines to "There":\n' + "\n".join(old)
    if problem := gate():
        return problem

    GAPS.write_text(finish(GAPS.read_text("utf-8"), task), "utf-8")
    code_changed = any(line[3:] != str(GAPS) for line in sh(["git", "status", "--porcelain"]).splitlines())
    what = row["what"][0].lower() + row["what"][1:]
    commit(f"{'feat' if code_changed else 'docs'}: {what} (task {task})")
    say(f"task {task}: done")
    return "done"


def do_task(agent, task):
    problem = ""
    for turn in range(1, ROUNDS + 1):
        problem = one_round(agent, task, turn, problem)
        if problem in ("done", "blocked"):
            return
        say("  not finished: " + problem.splitlines()[0][:150])
    block(task, f"{ROUNDS} rounds did not finish it: {problem.splitlines()[0][:200]}")


def agent_command(words):
    if words and not words[0].startswith("-"):
        command = words
    else:
        bundled = Path.home().glob(".vscode*/extensions/anthropic.claude-code-*/resources/native-binary/claude")
        program = shutil.which("claude") or max(map(str, bundled), default="claude")
        command = [program, "-p", "--permission-mode", "auto", *words]
    if not shutil.which(command[0]):
        sys.exit(f"Program not found: {command[0]}")
    return command


def main(words):
    if words in (["-h"], ["--help"]):
        sys.exit(__doc__)
    for closed in (signal.SIGHUP, signal.SIGTERM):  # a closed terminal must stop the model too
        signal.signal(closed, lambda *_: sys.exit("Stopped."))
    os.chdir(ROOT)
    os.environ["PATH"] = f"{Path.home()}/.blood/bin:{os.environ['PATH']}"
    agent = agent_command(words)
    LOGS.mkdir(parents=True, exist_ok=True)
    with open(LOGS / "lock", "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            sys.exit("Another loop is running here.")
        loop(agent)


def loop(agent):
    if sh(["git", "branch", "--show-current"]).strip() != BRANCH:
        sys.exit(f"Run `git switch {BRANCH}` first.")

    while True:
        if sh(["git", "status", "--porcelain", "--", *OWN_FILES]):
            sys.exit("loop.py or loop_test.py is not committed. Commit it first: a task must not carry it along.")
        text = GAPS.read_text("utf-8")
        table = rows(text)
        task = next_task(table)
        if task is None:
            break
        if table[task]["status"] == "open":
            changed = sh(["git", "status", "--porcelain"]).splitlines()
            if others := [line for line in changed if line[3:] != str(GAPS)]:
                sys.exit("These changes belong to no task. Commit or stash them first:\n" + "\n".join(others))
            if changed:
                commit("docs: update the open gaps")
            GAPS.write_text(set_row(text, task, "doing", table[task]["note"]), "utf-8")
        do_task(agent, task)

    for task, row in table.items():
        if row["status"] != "done":
            print(f"{row['status']:8} {task:4} {row['what']}: {row['note']}")
    print("LOOP FINISHED")


if __name__ == "__main__":
    main(sys.argv[1:])
