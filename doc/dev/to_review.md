# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

- **1I7: Safe program and Git tests.** The rules are under *Tests* and
  *Temporary files* in the [work instructions](claude.md#tests), and at the start
  of [phase 5](plan/phase-5.md). Only documents changed. No tests were changed,
  removed or run, and the new commands were not tried.
    - **Check:** the commands for the repository check. For a bare repository,
      which has no working directory, the rule uses `--absolute-git-dir`.
    - **Decision:** the [code conventions](conventions.md#tests) now have the
      same rules for automated tests. These do not have to use the `mktemp`
      command, but check the repository root themselves. 2I1 has to follow this.
- **1I8: Safer settings. Not finished:** the settings are not installed or
  tested. The proposal is in `target/claude/implement/settings.json`, and the new
  text is under *Tools* in the [work instructions](claude.md#tools). No tests were
  changed, removed or run.
    - **Decide:** are these choices right?
        - **All of `git checkout` is blocked**, because a pattern cannot tell a
          path from a branch. `git switch` replaces it, and no procedure uses it.
          This also applies in temporary test repositories.
        - **`git -C <directory> push` is blocked for every directory**, so also
          between temporary test repositories. The rule also matches other
          `git -C` commands with the separate word `push`, for example in a commit
          message. A rule for only `git -C .` would miss absolute paths.
        - **`git stash pop` is blocked too.** It removes a stash, which could be
          the user's. `list`, `show` and `apply` still work.
        - **Cargo cannot write `.global-cache`.** SQLite also needs to create a
          temporary file next to it, so it would need write access to all of
          `~/.cargo`. Cargo uses this file to track which downloads are used, so a
          Cargo outside the sandbox may delete downloads that are only used inside
          it. They are then downloaded again. With `--verbose`, Cargo may warn
          about this.
        - **`crates.io` is removed.** The index gives `static.crates.io` as the
          download address. `crates.io` is only its address for the web API.
        - **The Cargo credentials are blocked for the sandbox and, with `Read`
          rules, for the file tools.** These rules also block editing them.
    - **Known gaps:**
        - The rules miss other forms, such as `cargo --locked test`,
          `git -c <setting> push`, `git add -v .`, `git commit -m "…" -a -- <file>`
          and commands in scripts.
        - `.claude/helpers` is only protected from shell commands, so the file
          tools can still change it. A Git command that has to change files there,
          such as a branch switch, can fail halfway. The user runs it instead.
        - Cargo must be able to write to `registry` and `git`. A sandboxed command
          can therefore change sources that Cargo later builds outside the
          sandbox. The same applies to `target/`.
        - Lists from all active settings files are combined. Another file can
          therefore add access to all of `~/.cargo` or to `crates.io`.
        - The documentation does not say what happens with a `denyRead` path that
          does not exist, or give an example of one file in `allowWrite`. Neither
          credentials file exists now. Both lock files exist, and must exist for
          their rules to work.
    - **Install** (the user, in a terminal, in the project's root). Claude Code can
      apply changes to settings in open sessions, so close those first:
        1. `cp .claude/settings.json target/claude/implement/settings-before-1I8.json`
        2. `cp target/claude/implement/settings.json .claude/settings.json`
        3. Start a new session. If every command fails, close it, copy the file
           from step 1 back, and report the error.
    - **Check in the new session.** Run each command as it is, one per call. All
      are harmless if a rule does not work. Stop if a result is not as expected.
        1. The hook printed the current step. `/status` shows no settings errors,
           and `/permissions` lists all new rules, including the `cargo test` and
           `cargo t` rules. Do not run those.
        2. The *Config* tab of `/sandbox` shows both blocked write paths and both
           credentials paths. It does not allow writing to all of `~/.cargo`, or
           access to `crates.io`. If it does, find the other settings file.
        3. `find .claude/helpers ~/.cargo/bin ~/.cargo -maxdepth 0 -writable`
           prints nothing. It only checks access and writes nothing. The same for
           `find .claude/helpers -type f -writable`.
        4. `find ~/.cargo/registry ~/.cargo/git ~/.cargo/.package-cache ~/.cargo/.package-cache-mutate -maxdepth 0 -writable`
           prints all four paths.
        5. `cargo check --workspace`, `cargo build --workspace` and
           `cargo update --dry-run --verbose` work. A warning about last-use data
           is expected. Report any other new warning.
        6. `mktemp -d "$TMPDIR/knapsac-XXXXXX"` prints a new directory. In the next
           two commands, replace `<directory>` with it.
           `git -C <directory> rev-parse --show-toplevel` must find no repository.
           Otherwise, stop.
        7. `env CARGO_HOME=<directory> cargo fetch --locked` downloads everything
           into this empty cache. The user has to approve this one exception to
           the rule against a variable in front of a command. If Claude Code asks
           for access to another host, refuse it. Only if the download fails
           because of `crates.io`, add it to the settings again and repeat this
           check.
        8. A permission rule refuses `git checkout -h`, `git stash -h` and
           `git -C . push -h`. If a rule does not work, they only print help. The
           same for `git add -u --dry-run` and `git add ./ --dry-run`, which
           otherwise only list files. Never run the other blocked commands, not
           even with `-h`. Only compare their rules with the documentation.
        9. `git status` and `git diff` still work. The commit that finishes the
           step, with `git add <files>` and `git commit -F <file> -- <files>`,
           checks the commands from the procedures.
- **1I9: Reliable session start hook.** The changes are in
  `.claude/helpers/current-step.cjs` and its tests. The work instructions, the
  [design procedure](procedures/design.md) and
  [Writing steps](plan/index.md#writing-steps) describe them. The settings did
  not need changes.
    - **Finished phases:** if the hook finds no open step, it checks whether the
      phase is finished. If not, it says that the file was not understood, and
      to look the step up by hand.
    - **Placeholders:** in the sandbox, they are `/dev/null` mounted over regular
      files. Directory listings still give the type of those files, so the hook
      uses `lstat`. It leaves out an untracked path if it is a character device,
      or a directory that contains only such devices. If it cannot read the type
      or a path from Git, it shows the file.
    - **Tests:** there are now 34 instead of 11. Two were changed and none were
      removed. *All steps ticked* is now *A finished phase*, and its example has
      a ticked wrap-up. *An open Design steps item* no longer expects the points
      to be left out. New tests expect them instead. Tests cannot make device
      files, so they use the type of the existing `/dev/null`. The Git tests use
      a temporary repository and check its root.
    - **Check:** the stricter format check for the real phase files. It also
      fails for an open part below a ticked step, for text directly below a step
      that is not indented, and if *Wrap-up* is not the last checkbox.
    - **Decision:** the hook itself only looks for these format errors if it
      finds no open step. If it finds a later open step, it still shows that one,
      as before. For the real files, the format check finds errors such as
      `* [ ] 1I1: …` and an open part below a ticked step.
    - **Limit:** the hook still prints at most 60 lines of a step, and says how
      many are left out. The points of every phase now fit.
- **1I10: Complete link check.** The changes are in `dev/scripts/check_links.py`,
  which describes its rules at the start, and in the description in
  [all checks](procedures/all-checks.md). The script found no problems in the
  project. The repository has no tests for its scripts, so the 64 made-up
  examples were temporary. No tests were changed or removed, and `cargo test`
  was not run.
    - **Code blocks:** the script now recognizes lists, quotes, tables and code
      blocks, instead of reading one line at a time. For all 35 pages of the
      book, it finds the same number of links as mdBook, and the same heading
      ids. Links in inline code and indented code are no longer checked, because
      they are not links. The same applies to HTML comments and to
      `<pre>`, `<script>`, `<style>` and `<textarea>` blocks.
    - **Decide:** are these rules right?
        - **Paths in `CLAUDE.md`:** inline code without spaces or special
          characters that contains a `/`, or that ends in a known extension, such
          as `Cargo.toml`. A branch name such as `origin/main` is therefore
          reported as a missing file. Paths inside a command, and files without a
          `/` or a known extension, such as `.gitignore`, are not checked.
        - **Reference links:** `[x][y]` and `[x][]` are reported even without a
          definition. Put ordinary text such as `a[0][1]` in backticks. `[x]`
          alone is only reported if the page defines `x`. Otherwise, it looks the
          same as ordinary text, so a missing definition is not found.
        - **`<https://…>` is allowed.** It is always an external address, and the
          script does not check those.
        - **Skills:** each procedure's skill has the same name as its page, and
          names that page in backticks and no other procedure. Links do not
          count, and the skill's `name:` is not checked. Other skills may name
          any page. As before, they must name at least one, except for graft.
    - **Limits:** it is not a complete Markdown parser. For example, it reads
      other HTML blocks as normal text, so code fences in them can be
      misunderstood. Any normal link in `SUMMARY.md` counts as listing the page.

## Review findings

Findings from the current design check or full review.
