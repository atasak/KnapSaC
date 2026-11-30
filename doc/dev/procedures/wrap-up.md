# The wrap-up

This completes a phase after its *All checks* item. In Claude Code: `/wrap-up`.

1. **Check that the phase is complete.** Every item except *Wrap-up* is ticked,
   and [To review](../to_review.md) has no entries left for this phase.
2. **Clean up.** Remove the files that this phase's sessions created in
   `target/claude/implement/`, except those that a planned step still needs. Do
   not remove files that someone else created.
3. **Check `.claude/`.** Use `git status` and `git diff` to look for changes that
   no step made. Tools can change these settings. Report any changes to the user.
   Do not undo them.
4. **Update the development pages.** Check that
   [What is implemented](../implemented.md), [Known problems](../problems.md) and
   the [development overview](../README.md) describe the new situation.
5. **Move the phase file** with
   `git mv doc/dev/plan/phase-n.md doc/dev/done/phase-n.md`. Update the links to
   and from it. In `doc/SUMMARY.md`, move its line from the implementation plan
   to the finished phases.
6. **Check the earlier finished phases.** Only links and paths to moved files may
   have changed. See [their index](../done/index.md).
7. **Tick *Wrap-up*** in the moved file. Run the documentation and hook checks
   from [finishing a step](finish-step.md#the-checks). The hook must now show the
   next phase.
8. **Commit** as described in [finishing a step](finish-step.md#the-commit), with
   the message `Phase n: wrap-up`. Name both the old and the new path of the
   phase file, so that the commit includes the move.
9. **Ask the user to push.** The next phase in `doc/SUMMARY.md` is now the
   current one.
