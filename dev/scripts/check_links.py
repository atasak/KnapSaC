"""The link check: every relative link in the project's Markdown points to a
file that exists, and to a heading that exists in it.

Checks the Markdown in `doc/`, the root `CLAUDE.md` and, if there is one,
`README.md`. It also checks the skills in `.claude/skills/`: their links, and
the paths they name in backticks (`doc/dev/x.md`). Those paths start at the
repository root. Every skill must name at least one, except those in
`OTHER_SKILLS`. `#section` anchors are compared with the ids that mdBook gives
the headings.

Run from anywhere: `python3 dev/scripts/check_links.py`. It checks its own
repository, or the folder given as an argument. `--skills <folder>` checks the
skills in that folder instead, for example before they are installed.

Prints each problem as `path:line: problem`, followed by the totals. Exits with
1 if there are problems. Missing files or folders that should be checked are
problems too, so a check that finds nothing to read never passes.
"""

import argparse
import html
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# Skills installed by other tools, which don't refer to a page in `doc/`.
OTHER_SKILLS = {"graft"}
LINK = re.compile(r"\]\(([^)\s#]*)(?:#([^)\s]*))?\)")
SKILL_PATH = re.compile(r"`([\w.-]+(?:/[\w.-]+)+\.md)(?:#([\w-]+))?`")
HEADING = re.compile(r"^#{1,6}\s+(.*?)\s*#*\s*$")
ATTRIBUTES = re.compile(r"\s*\{([^}]*)\}\s*$")
HTML_ID = re.compile(r"<a\s[^>]*\b(?:id|name)=\"([^\"]+)\"")


def unfenced(path):
    """Yields (line number, line) for the lines outside fenced code."""
    fenced = False
    for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
            continue
        if not fenced:
            yield number, line


def heading_text(heading):
    """The text mdBook makes an id from: without markup, but with code."""
    text = []
    for part in re.split(r"(`[^`]*`)", heading):
        if part.startswith("`") and part.endswith("`") and len(part) > 1:
            text.append(part[1:-1])
            continue
        part = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", part)
        part = re.sub(r"<[^>]+>", "", part)
        part = re.sub(r"\\(.)", r"\1", part.replace("*", "").replace("~~", ""))
        part = re.sub(r"(?<![^\W_])_+|_+(?![^\W_])", "", part)
        text.append(html.unescape(part))
    return "".join(text)


def heading_id(text):
    """mdBook's `id_from_content`."""
    return "".join(
        c if c.isalnum() or c in "_-" else "-"
        for c in text.strip().lower()
        if c.isalnum() or c in "_-" or c.isspace()
    )


def headings(path, cache):
    """The anchors of a Markdown file as mdBook renders it."""
    if path in cache:
        return cache[path]
    used, ids = set(), set()
    for _, line in unfenced(path):
        ids.update(HTML_ID.findall(line))
        match = HEADING.match(line)
        if not match:
            continue
        text = match.group(1)
        attributes = ATTRIBUTES.search(text)
        given = None
        if attributes:
            text = text[: attributes.start()]
            given = next((a[1:] for a in attributes.group(1).split() if a.startswith("#")), None)
        id = given or heading_id(heading_text(text))
        if id in used:
            counter = 1
            while f"{id}-{counter}" in used:
                counter += 1
            id = f"{id}-{counter}"
        used.add(id)
    cache[path] = used | ids
    return cache[path]


def problem(file, anchor, cache):
    """What is wrong with a link to this file and anchor, or None."""
    if not file.exists():
        return "missing file"
    if anchor and file.suffix == ".md" and anchor not in headings(file, cache):
        return "missing section"
    return None


def check_file(path, root, is_skill, cache):
    """Yields (line number, problem) for one Markdown file."""
    named = 0
    for number, line in unfenced(path):
        targets = []
        for target, anchor in LINK.findall(line):
            if re.match(r"^([a-z][a-z0-9+.-]*:|/)", target) or not (target or anchor):
                continue
            targets.append((path.parent / target if target else path, target, anchor))
        if is_skill:
            for target, anchor in SKILL_PATH.findall(line):
                named += 1
                targets.append((root / target, target, anchor))
        for file, target, anchor in targets:
            wrong = problem(file, anchor, cache)
            if wrong:
                yield number, f"{wrong}: {target}" + (f"#{anchor}" if anchor else "")
    if is_skill and named == 0 and path.parent.name not in OTHER_SKILLS:
        yield 1, "the skill names no page"


def check(root, skills):
    """The number of files checked, and the problems as lines of text."""
    pages = sorted((root / "doc").rglob("*.md"))
    skill_files = sorted(skills.glob("*/SKILL.md"))
    problems = []
    if not pages:
        problems.append("doc:1: no pages to check")
    if not skill_files:
        problems.append(f"{skills}:1: no skills to check")
    if (root / "CLAUDE.md").is_file():
        pages.append(root / "CLAUDE.md")
    else:
        problems.append("CLAUDE.md:1: missing file")
    if (root / "README.md").is_file():
        pages.append(root / "README.md")

    cache = {}
    for path in pages + skill_files:
        shown = path.relative_to(root) if path.is_relative_to(root) else path
        for number, wrong in check_file(path, root, path in skill_files, cache):
            problems.append(f"{shown}:{number}: {wrong}")
    return len(pages) + len(skill_files), problems


def main():
    parser = argparse.ArgumentParser(description="Checks the project's links.")
    parser.add_argument("root", nargs="?", type=Path, default=ROOT)
    parser.add_argument("--skills", type=Path, help="check the skills in this folder instead")
    arguments = parser.parse_args()
    root = arguments.root.resolve()
    skills = arguments.skills.resolve() if arguments.skills else root / ".claude" / "skills"

    count, problems = check(root, skills)
    for line in problems:
        print(line)
    print(f"{count} files checked, {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
