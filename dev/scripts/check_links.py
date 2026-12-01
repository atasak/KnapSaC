"""The link check: every relative link in the project's Markdown points to a
file that exists, and to a heading that exists in it.

Checks the Markdown in `doc/`, the root `CLAUDE.md` and, if there is one,
`README.md`. `#section` anchors are compared with the ids that mdBook gives the
headings. Code and HTML comments are skipped. It also checks:

- **Paths in backticks** in `CLAUDE.md` and the skills, from the repository
  root. In `CLAUDE.md`, inline code is a path if all of it consists of letters,
  digits, `_`, `.`, `-` and `/`, and it contains a `/` or is a file name with one
  of the extensions in `CLAUDE_PATH`. It must not start with `-` or `/`, and can
  end with a `#section`. Paths in longer commands are not checked. In the skills
  (`.claude/skills/`), only paths like `doc/dev/x.md` are. Every skill must name
  at least one, except those in `OTHER_SKILLS`.
- **Unsupported links:** links and images with a title or with their target in
  angle brackets (`[x](<y.md>)`), and reference links and their definitions. Use
  `[x](y.md)` instead. `[x]` alone is only a reference link if the page defines
  `x`. `[x][y]` and `[x][]` are always reported, because otherwise a missing
  definition would not be found. `<https://...>` is allowed: it is always an
  external address, and those are not checked.
- **`doc/SUMMARY.md`** links to every other page in `doc/`. mdBook builds the
  book outside `doc/`, so there are no generated pages to leave out.
- **Skills of procedures:** each page in `doc/dev/procedures/` has a skill with
  the same name. It names that page, and no other procedure. Other skills may
  name any page.

This is not a complete Markdown parser. For example, it reads most HTML blocks
as normal text.

Run from anywhere: `python3 dev/scripts/check_links.py`. It checks its own
repository, or the folder given as an argument. `--skills <folder>` checks the
skills in that folder instead, for example before they are installed.

Prints each problem as `path:line: problem`, followed by the totals. Exits with
1 if there are problems. Missing files or folders that should be checked are
problems too, so a check that finds nothing to read never passes.
"""

import argparse
import functools
import html
import os.path
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROCEDURES = "doc/dev/procedures"
# Skills installed by other tools, which don't refer to a page in `doc/`.
OTHER_SKILLS = {"graft"}
SKILL_PATH = re.compile(r"([\w.-]+(?:/[\w.-]+)+\.md)(?:#([\w-]+))?")
CLAUDE_PATH = re.compile(
    r"(?!-)((?:[\w.-]+/)+[\w.-]*|[\w.-]+\.(?:cjs|js|json|lock|md|py|rs|sh|toml|txt|ya?ml))"
    r"(?:#([\w-]+))?"
)
EXTERNAL = re.compile(r"[a-z][a-z0-9+.-]*:|/", re.IGNORECASE)
ATTRIBUTES = re.compile(r"\s*\{([^}]*)\}\s*$")
HTML_ID = re.compile(r"<a\s[^>]*\b(?:id|name)=\"([^\"]+)\"")

# Blocks, as in CommonMark. Tabs are replaced by spaces first.
QUOTE = re.compile(r" {0,3}> ?")
ITEM = re.compile(r" {0,3}(?:[-+*]|(\d{1,9})[.)])(?= |$)")
FENCE = re.compile(r" {0,3}(`{3,}(?=[^`]*$)|~{3,})")
HEADING = re.compile(r" {0,3}#{1,6}(?:\s+(.*?))??\s*#*\s*$")
UNDERLINE = re.compile(r" {0,3}(?:=+|-+) *$")
RULE = re.compile(r" {0,3}([-_*])(?: *\1){2,} *$")
TABLE = re.compile(r"(?=.*\|) {0,3}\|? *:?-+:? *(?:\| *:?-+:? *)*\|? *$")
TASK = re.compile(r" *\[[ xX]\](?= )")
# The start and end of HTML blocks that can contain blank lines.
HTML_BLOCKS = [
    (re.compile(r" {0,3}<!--"), re.compile(r"-->")),
    (
        re.compile(r" {0,3}<(?:script|pre|style|textarea)(?=[\s>]|$)", re.IGNORECASE),
        re.compile(r"</(?:script|pre|style|textarea)>", re.IGNORECASE),
    ),
]

# Inline text
ANGLE = r"<(?:\\.|[^<>\\\n])*>"
TITLE = r"""("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\((?:\\.|[^()\\])*\))"""
NESTED = r"\((?:\\\S|[^\s()\\]|\((?:\\\S|[^\s()\\])*\))*\)"
TARGET = re.compile(
    rf"\(\s*(?:({ANGLE}|(?!<)(?:\\\S|[^\s()\\]|{NESTED})+)(?:\s+{TITLE})?\s*)?\)"
)
LABEL = re.compile(r"\[((?:\\.|[^\[\]\\])*)\]", re.DOTALL)
DEFINITION = re.compile(
    rf"\[(?!\^)((?:\\.|[^\[\]\\])*[^\s\[\]\\](?:\\.|[^\[\]\\])*)\]:\s*({ANGLE}|(?!<)\S+)"
    rf"(?:\s+{TITLE})?[ ]*(?:\n|$)"
)
TOKEN = re.compile(
    r"""\\[!-/:-@\[-`{-~]
    |`+
    |<(?:
        [a-z][a-z0-9+.-]{1,31}:[^\s<>]*                                  # address
        |/?[a-z][a-z0-9-]*                                               # tag
         (?:\s+[a-z_:][\w:.-]*(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'=<>`]+))?)*\s*/?
        |!--.*?--
    )>
    |!?\[
    |\]""",
    re.VERBOSE | re.IGNORECASE | re.DOTALL,
)


def table_cells(row):
    """The cells of a table row. `\\|` does not end a cell."""
    row = re.sub(r"(?<!\\)\|$", "", row.strip().removeprefix("|"))
    return [cell.replace("\\|", "|").strip() for cell in re.split(r"(?<!\\)\|", row)]


def blocks(text):
    """The text outside code blocks, as a list of (kind, line number, text).

    The kind is "paragraph", "heading" or "cell" (of a table). Nothing inline,
    such as a link or code, continues from one of these into another.
    """
    found = []
    containers = []  # the indentation of each open list item, None for a quote
    paragraph, start = [], 0
    ending = None  # what ends the current code fence or HTML block
    table = empty_item = False

    def close(kind="paragraph"):
        nonlocal table
        if paragraph:
            found.append((kind, start, "\n".join(paragraph)))
            paragraph.clear()
        table = False

    for number, line in enumerate(text.split("\n"), 1):
        line = line.expandtabs(4)

        # Which open quotes and list items does this line continue?
        matched = 0
        for indentation in containers:
            if indentation is None:
                quote = QUOTE.match(line)
                if not quote:
                    break
                line = line[quote.end() :]
            elif line[:indentation].strip():
                break
            elif empty_item and not line.strip() and matched == len(containers) - 1:
                break  # an empty item ends at a blank line
            else:
                line = line[indentation:]
            matched += 1
        inside = matched == len(containers)
        empty_item = False

        if ending and inside:
            if ending.search(line):
                ending = None
            continue
        ending = None

        # Which quotes and list items start on this line?
        task = False
        while True:
            quote, item = QUOTE.match(line), ITEM.match(line)
            if quote:
                line, indentation = line[quote.end() :], None
            elif item and not RULE.match(line):
                rest = line[item.end() :]
                if paragraph and inside and (not rest.strip() or item[1] not in (None, "1")):
                    break  # this can't interrupt a paragraph
                spaces = len(rest) - len(rest.lstrip())
                indentation = item.end() + (spaces if rest.strip() and spaces < 5 else 1)
                line = line[indentation:]
            else:
                break
            close()
            containers[matched:] = [indentation]
            matched += 1
            inside = True
            task = indentation is not None
            empty_item = task and not line.strip()

        fence, heading = FENCE.match(line), HEADING.match(line)
        html_end = next((end for begin, end in HTML_BLOCKS if begin.match(line)), None)
        if not line.strip():
            close()
        elif line.startswith("    ") and not paragraph:
            close()  # indented code
        elif fence:
            close()
            ending = re.compile(rf"^ {{0,3}}{fence[1]}{fence[1][0]}* *$")
        elif html_end:
            close()
            ending = None if html_end.search(line) else html_end
        elif heading:
            close()
            found.append(("heading", number, heading[1] or ""))
        elif paragraph and inside and UNDERLINE.match(line):
            close("heading")
        elif RULE.match(line):
            close()
        elif table and inside:
            found.extend(("cell", number, cell) for cell in table_cells(line))
        elif (
            paragraph
            and inside
            and TABLE.match(line)
            and len(table_cells(line)) == len(table_cells(paragraph[-1]))
        ):
            header = paragraph.pop()
            close()
            found.extend(("cell", number - 1, cell) for cell in table_cells(header))
            table = True
        elif paragraph:
            paragraph.append(line.strip())
            continue  # also if this line leaves out `>` or the indentation
        else:
            close()
            start = number
            paragraph.append((TASK.sub("", line, count=1) if task else line).strip())
        del containers[matched:]
    close()
    return found


def normal(label):
    """A link label in the form in which labels are compared."""
    return " ".join(label.split()).casefold()


def code_text(code):
    """The text of inline code, from the text between its backticks."""
    code = code.replace("\n", " ")
    return code[1:-1] if code.strip() and code[0] == code[-1] == " " else code


def inline(text, position, labels):
    """Yields (kind, position, value) for what the check needs from a block.

    The kind is "code", "html", "link", "image" or "unsupported". For the last
    one, the value is the problem. `labels` are the labels that the page defines.
    """
    open_brackets = []  # (is it an image, where its text starts)
    while token := TOKEN.search(text, position):
        found, position = token[0], token.end()
        if found.startswith("\\"):
            continue
        if found.startswith("`"):
            end = re.compile(rf"(?<!`){found}(?!`)").search(text, position)
            if end:
                yield "code", token.start(), code_text(text[position : end.start()])
                position = end.end()
        elif found.startswith("<"):
            yield "html", token.start(), found
        elif found.endswith("["):
            open_brackets.append((found == "![", position))
        elif found == "]" and open_brackets:
            image, start = open_brackets.pop()
            if start is None:
                continue  # a link can't contain another link
            content = text[start : token.start()]
            target, label = TARGET.match(text, position), LABEL.match(text, position)
            if target:
                position = target.end()
                path = target[1] or ""
                if target[2]:
                    yield "unsupported", token.start(), f"link with a title: {path}"
                if path.startswith("<"):
                    yield "unsupported", token.start(), f"link in angle brackets: {path}"
                elif not target[2]:
                    yield "image" if image else "link", token.start(), path
                if not image:
                    open_brackets = [(i, s if i else None) for i, s in open_brackets]
                continue

            named = label and label[1].strip() and not label[1].startswith("^")
            collapsed = label and not label[1]
            plain = LABEL.fullmatch(f"[{content}]") and not content.startswith("^")
            if named:
                # `[x][y](z.md)` is `[x]` and a link, unless `y` is defined.
                reference = normal(label[1]) in labels or (
                    content.strip()
                    and not content.startswith("^")
                    and not TARGET.match(text, label.end())
                )
            elif collapsed:
                reference = plain and content.strip()
            else:
                reference = plain and normal(content) in labels
            if reference:
                whole = f"[{content}]"
                if named or collapsed:
                    whole += label[0]
                    position = label.end()
                yield "unsupported", token.start(), f"reference link: {' '.join(whole.split())}"


@functools.cache
def parse(path):
    """The headings of a Markdown file, and everything that `inline` finds, as
    a list of (kind, line number, value)."""
    found, labels, texts = [], set(), []
    for kind, first, text in blocks(path.read_text(encoding="utf-8")):
        position = 0
        if kind == "heading":
            found.append((kind, first, text))
        while kind == "paragraph" and (definition := DEFINITION.match(text, position)):
            labels.add(normal(definition[1]))
            line = first + text.count("\n", 0, position)
            wrong = f"definition of a reference link: [{' '.join(definition[1].split())}]"
            found.append(("unsupported", line, wrong))
            position = definition.end()
        texts.append((first, text, position))
    for first, text, start in texts:
        for kind, position, value in inline(text, start, labels):
            found.append((kind, first + text.count("\n", 0, position), value))
    return sorted(found, key=lambda entry: entry[1])


def heading_text(heading):
    """The text mdBook makes an id from: without markup, but with code."""
    text = []
    # This gives normal text, backticks, code, normal text, and so on.
    parts = re.split(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)", heading, flags=re.DOTALL)
    for number, part in enumerate(parts):
        if number % 3:
            text.append(code_text(part) if number % 3 == 2 else "")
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


@functools.cache
def headings(path):
    """The anchors of a Markdown file as mdBook renders it."""
    used, ids = set(), set()
    for kind, _, text in parse(path):
        if kind == "html":
            ids.update(HTML_ID.findall(text))
        if kind != "heading":
            continue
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
    return used | ids


def problem(file, anchor):
    """What is wrong with a link to this file and anchor, or None."""
    if not file.exists():
        return "missing file"
    if anchor and file.suffix == ".md" and anchor not in headings(file):
        return "missing section"
    return None


def named_paths(path, pattern):
    """Yields (line number, path, anchor) for the paths in backticks."""
    for kind, number, value in parse(path):
        named = pattern.fullmatch(value) if kind == "code" else None
        if named:
            yield number, named[1], named[2]


def check_file(path, root, pattern):
    """Yields (line number, problem) for one Markdown file. Its inline code that
    matches the pattern, if there is one, is checked as a path."""
    targets = []
    for kind, number, value in parse(path):
        if kind == "unsupported":
            yield number, f"unsupported {value}"
        elif kind in ("link", "image"):
            target, _, anchor = value.partition("#")
            if EXTERNAL.match(target) or not (target or anchor):
                continue
            targets.append((number, path.parent / target if target else path, target, anchor))
    if pattern:
        for number, target, anchor in named_paths(path, pattern):
            targets.append((number, root / target, target, anchor))
    for number, file, target, anchor in targets:
        wrong = problem(file, anchor)
        if wrong:
            yield number, f"{wrong}: {target}" + (f"#{anchor}" if anchor else "")


def check_summary(root, pages):
    """Yields each problem with the list of pages in `doc/SUMMARY.md`."""
    summary = root / "doc" / "SUMMARY.md"
    if not summary.is_file():
        yield "doc/SUMMARY.md:1: missing file"
        return
    listed = {
        os.path.normpath(summary.parent / value)
        for kind, _, value in parse(summary)
        if kind == "link"
    }
    for page in pages:
        if page != summary and str(page) not in listed:
            yield f"{page.relative_to(root)}:1: the page is not in doc/SUMMARY.md"


def check_procedures(root, skills):
    """Yields each problem with the skills of the procedures."""
    procedures = {f"{PROCEDURES}/{path.name}": path for path in (root / PROCEDURES).glob("*.md")}
    if not procedures:
        yield f"{PROCEDURES}:1: no procedures to check"
    for page, path in sorted(procedures.items()):
        skill = skills / path.stem / "SKILL.md"
        if not skill.is_file():
            yield f"{page}:1: the procedure has no skill: {path.stem}"
            continue
        shown = skill.relative_to(root) if skill.is_relative_to(root) else skill
        named = {os.path.normpath(name): line for line, name, _ in named_paths(skill, SKILL_PATH)}
        if page not in named:
            yield f"{shown}:1: the skill does not name its procedure: {page}"
        for other, line in named.items():
            if other in procedures and other != page:
                yield f"{shown}:{line}: the skill names another procedure: {other}"


def check(root, skills):
    """The number of files checked, and the problems as lines of text."""
    pages = sorted((root / "doc").rglob("*.md"))
    skill_files = sorted(skills.glob("*/SKILL.md"))
    problems = []
    if not pages:
        problems.append("doc:1: no pages to check")
    if not skill_files:
        problems.append(f"{skills}:1: no skills to check")
    patterns = {path: None for path in pages}
    if (root / "CLAUDE.md").is_file():
        patterns[root / "CLAUDE.md"] = CLAUDE_PATH
    else:
        problems.append("CLAUDE.md:1: missing file")
    if (root / "README.md").is_file():
        patterns[root / "README.md"] = None
    patterns.update({path: SKILL_PATH for path in skill_files})

    for path, pattern in patterns.items():
        shown = path.relative_to(root) if path.is_relative_to(root) else path
        for number, wrong in sorted(check_file(path, root, pattern)):
            problems.append(f"{shown}:{number}: {wrong}")
        if path in skill_files and path.parent.name not in OTHER_SKILLS:
            if not any(named_paths(path, SKILL_PATH)):
                problems.append(f"{shown}:1: the skill names no page")
    problems.extend(check_summary(root, pages))
    problems.extend(check_procedures(root, skills))
    return len(patterns), problems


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
