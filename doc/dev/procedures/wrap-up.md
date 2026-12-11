# The wrap-up

This completes a phase after its *All checks* item. In Claude Code: `/wrap-up`.

1. **Check that the phase is complete.** Every item except *Wrap-up* is ticked,
   and [To review](../to_review.md) is empty: no review findings, and no entries
   under *Steps*, whichever phase they came from. The only exception is the
   entry of an open step in a later phase. If entries are left, stop and
   review them with the user first (see [the review](review.md)).
2. **Clean up** both `target/claude/design/` and `target/claude/implement/`.
   Remove only files that the AI created in this phase's sessions. Keep files that
   a planned step or another phase still needs, and files that someone else
   created. If you are not sure about a file, keep it and ask the user. Do not
   clean up `$TMPDIR`, because its test directories can belong to other sessions.
3. **Check `.claude/`.** Use `git status` and `git diff` to look for changes that
   no step made. Read `.claude/settings.local.json` separately, if it exists. Git
   ignores it, so it cannot show what changed. Look for settings that you cannot
   explain from the steps or the user's decisions. Tools can change both settings
   files. Report unexpected changes to the user. Do not undo them.
   - **List the stashes** of [running a phase](implement.md) with
     `git stash list`. Give the user the ones of ticked steps, who drops them.
     Keep a stash of an open step, or one that is not clearly from this phase.
4. **Move the phase file** with
   `git mv doc/dev/plan/phase-n.md doc/dev/done/phase-n.md`. Update the links to
   and from it. In `doc/SUMMARY.md`, move its line from the implementation plan
   to the finished phases.
5. **Check the earlier finished phases.** Only links and paths to moved or removed
   files or sections may have changed. See [their index](../done/index.md).
6. **Tick *Wrap-up*** in the moved file. Run the documentation and hook checks
   from [finishing a step](finish-step.md#the-checks). The hook must now show the
   next phase.
7. **Commit** as described in [finishing a step](finish-step.md#the-commit), with
   the message `Phase n: wrap-up`. Name both the old and the new path of the
   phase file, so that the commit includes the move.
8. **Ask the user to push.** The next phase in `doc/SUMMARY.md` is now the
   current one.
