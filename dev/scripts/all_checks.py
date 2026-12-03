"""All checks: every check in `doc/dev/procedures/all-checks.md`, in one table.

Runs the checks one at a time. The output of each goes to
`target/claude/all-checks/<check>.log`; old logs are removed first. If a check
fails, the others still run.

Run from anywhere: `python3 dev/scripts/all_checks.py`. Prints each result as
it is known, followed by the table. Exits with 1 if a check failed or could not
start.
"""

import os
import shlex
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOGS = ROOT / "target" / "claude" / "all-checks"

PASSED = "passed"
FAILED = "FAILED"
NOT_RUN = "not run"


@dataclass
class Check:
    name: str
    command: list
    env: dict = field(default_factory=dict)
    result: str = NOT_RUN
    reason: str = ""
    seconds: float = 0.0

    @property
    def log(self):
        return LOGS / f"{self.name.replace(' ', '-')}.log"


def checks():
    """Every check, in the order in which they run."""
    link_check = ["--manifest-path", "dev/link_check/Cargo.toml"]
    return [
        Check("links", ["cargo", "run", "--quiet", *link_check]),
        Check("hook tests", ["node", "--test", ".claude/helpers/current-step.test.cjs"]),
        Check("book", ["mdbook", "build", "doc"]),
        Check("formatting", ["cargo", "fmt", "--", "--check"]),
        Check(
            "clippy",
            ["cargo", "clippy", "--all-targets", "--", "-D", "warnings"],
        ),
        Check("build", ["cargo", "build"]),
        Check(
            "api docs",
            ["cargo", "doc", "--no-deps"],
            env={"RUSTDOCFLAGS": "-D warnings"},
        ),
        Check("tests", ["cargo", "test"]),
        Check("link check formatting", ["cargo", "fmt", *link_check, "--", "--check"]),
        Check(
            "link check clippy",
            ["cargo", "clippy", *link_check, "--all-targets", "--", "-D", "warnings"],
        ),
        Check("link check tests", ["cargo", "test", *link_check]),
    ]


def run(check):
    """Runs one check, writes its output to its log and stores its result."""
    started = time.monotonic()
    with check.log.open("w", encoding="utf-8") as log:
        log.write(f"$ {shlex.join(check.command)}\n\n")
        log.flush()
        try:
            code = subprocess.run(
                check.command,
                cwd=ROOT,
                env={**os.environ, **check.env},
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=subprocess.STDOUT,
            ).returncode
        except OSError as error:
            check.reason = f"could not start: {error}"
            log.write(f"{check.reason}\n")
        else:
            check.result = PASSED if code == 0 else FAILED
            check.reason = "" if code == 0 else f"exit code {code}"
            log.write(f"\nexit code: {code}\n")
    check.seconds = time.monotonic() - started


def table(done):
    """The table of all checks, as lines."""
    rows = [("check", "result", "time", "details")]
    for check in done:
        log = str(check.log.relative_to(ROOT))
        details = ", ".join(part for part in (check.reason, log) if part)
        rows.append((check.name, check.result, f"{check.seconds:.0f} s", details))
    widths = [max(len(row[column]) for row in rows) for column in range(4)]
    lines = ["  ".join(cell.ljust(width) for cell, width in zip(row, widths)).rstrip() for row in rows]
    lines.insert(1, "  ".join("-" * width for width in widths))
    return lines


def main():
    LOGS.mkdir(parents=True, exist_ok=True)
    for old in LOGS.glob("*.log"):
        old.unlink()

    todo = checks()
    for number, check in enumerate(todo, 1):
        run(check)
        print(f"[{number}/{len(todo)}] {check.name}: {check.result}", flush=True)

    print()
    print("\n".join(table(todo)))
    print()
    counts = {r: sum(check.result == r for check in todo) for r in (PASSED, FAILED, NOT_RUN)}
    print(", ".join(f"{count} {result}" for result, count in counts.items()))
    return 1 if any(check.result != PASSED for check in todo) else 0


if __name__ == "__main__":
    sys.exit(main())
