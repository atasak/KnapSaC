"""All checks: every check in `doc/dev/procedures/all-checks.md`, in one table.

Runs the checks one at a time. The output of each goes to
`target/claude/all-checks/<check>.log`; old logs are removed first. If a check
fails, the others still run. The check of the minimum Rust version only runs
if rustup has a toolchain whose rustc has the `rust-version` of `Cargo.toml`:
the toolchain named after that version, or `stable`.

Run from anywhere: `python3 dev/scripts/all_checks.py`. Prints each result as
it is known, followed by the table. Exits with 1 if a check failed or could not
start.
"""

import os
import shlex
import subprocess
import sys
import time
import tomllib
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
    # Returns the command, decided when the check runs, and "" or why it
    # cannot run. If it is set, `command` is only shown while it is unknown.
    prepare: object = None
    result: str = NOT_RUN
    reason: str = ""
    seconds: float = 0.0

    @property
    def log(self):
        return LOGS / f"{self.name.replace(' ', '-')}.log"


def rust_version():
    """The `rust-version` in `Cargo.toml`."""
    with (ROOT / "Cargo.toml").open("rb") as file:
        return tomllib.load(file)["package"]["rust-version"]


def rustc_version(toolchain):
    """The version of rustc in `toolchain`, such as "1.100.1", and "" if
    rustup cannot run it, followed by the reason."""
    try:
        found = subprocess.run(
            ["rustup", "run", toolchain, "rustc", "--version"],
            cwd=ROOT,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
        )
    except OSError as error:
        return "", f"could not start: {error}"
    if found.returncode != 0:
        lines = found.stderr.strip().splitlines()
        return "", lines[0] if lines else f"rustup exit code {found.returncode}"
    # "rustc 1.100.1 (20ddd0171 2026-11-25)"
    words = found.stdout.split()
    if len(words) < 2:
        return "", f"unexpected output of rustc: {found.stdout.strip()}"
    return words[1], ""


def matching_toolchain(version):
    """The toolchain whose rustc has the version `version`, and "" if there is
    none, followed by the reason.

    Tries the toolchain named `version`, then `stable`. Their rustc must have
    the version's numbers, with any further number left free: `1.100` accepts
    1.100.1, because a patch release adds nothing to the standard library.
    """
    wanted = version.split(".")
    reasons = []
    for toolchain in (version, "stable"):
        found, reason = rustc_version(toolchain)
        if found and found.split(".")[: len(wanted)] == wanted:
            return toolchain, ""
        reasons.append(f"{toolchain}: {reason or 'rustc ' + found}")
    return "", f"no toolchain with rustc {version} ({'; '.join(reasons)})"


def rust_version_command(toolchain):
    """The check of the minimum Rust version, with `toolchain`. It has its own
    target directory, so that it does not replace the files that the other
    checks build with the default toolchain."""
    return ["rustup", "run", toolchain, "cargo", "test", "--locked", "--target-dir", "target/rust-version"]


def prepare_rust_version(version):
    """The check of the minimum Rust version with the toolchain that matches
    `version`, and "" or why there is none."""
    toolchain, reason = matching_toolchain(version)
    return (rust_version_command(toolchain) if toolchain else None), reason


def checks():
    """Every check, in the order in which they run."""
    link_check = ["--manifest-path", "dev/link_check/Cargo.toml"]
    version = rust_version()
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
        Check(
            "real sac2c tests",
            [
                "dev/scripts/with_sac2c.sh",
                "cargo", "test", "--no-fail-fast", "with_the_real_sac2c",
            ],
            # Until 16I12 has run the first build from `vendor/`, overnight in
            # phase 22: the user's local builds. 16I12 removes this.
            env={
                "KNAPSAC_SAC2C_BUILD": os.environ.get(
                    "KNAPSAC_SAC2C_BUILD", "/home/niek/sac/sac2c/build_p"
                ),
                "KNAPSAC_STDLIB_BUILD": os.environ.get(
                    "KNAPSAC_STDLIB_BUILD", str(ROOT / "target" / "stdlib" / "build")
                ),
            },
        ),
        Check(
            "rust version",
            rust_version_command("<toolchain with rustc " + version + ">"),
            prepare=lambda: prepare_rust_version(version),
        ),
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
        if check.prepare:
            command, check.reason = check.prepare()
            if check.reason:
                log.write(f"$ {shlex.join(check.command)}\n\nnot run: {check.reason}\n")
                check.seconds = time.monotonic() - started
                return
            check.command = command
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
