# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

## Review findings

Findings from the current design check or full review.

- **The AI could not use graft (found in 1I5).** `.claude/settings.local.json`
  contained `"enabledMcpjsonServers": ["graft"]`. In a new session with the
  sandbox on, graft's server instructions and skill loaded, but Claude Code's
  tool search did not find its tools, such as `mcp__graft__graft_find_code`. The
  cause is unknown. To check, run `/mcp` and see graft's status, any error and
  whether it lists tools. Then ask the AI to call one.
