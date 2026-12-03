# Design draft

Text that goes into the design, the work instructions or the procedures later.
While another session runs a phase, a parallel session writes here instead of
in the pages that the running session may change. Move each section to its
destination once no other session is running, and remove it here.

## Parallel sessions

*Destination:* [work instructions](claude.md#procedures), in place of the
sentence that says that parallel sessions are not part of the workflow yet.
Remove the item from [unplanned work](unplanned-work.md#workflow) at the same
time.

> **Parallel sessions:** one session may run a phase while another plans or
> designs. The planning session changes only:
>
> - the phase files of phases that are not running;
> - [unplanned work](unplanned-work.md);
> - `doc/dev/design-draft.md`, for everything that is later moved into the
>   design, the work instructions or the procedures;
> - `doc/SUMMARY.md` and the [plan's index](plan/index.md), when the user allows
>   it.
>
> Both sessions commit only their own files, by path. The user tells the running
> session about the parallel one.
