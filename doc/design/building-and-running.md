# Building and running

> **Outline.** Step 10D6 designs this page.

KnapSaC calls `sac2c`, and `sac2c` does not call KnapSaC. `knapsac build` gets
and builds the dependencies, and passes their locations to `sac2c` with options
such as `-T`, `-L`, `-o` and `-olib`. How `sac2c` uses these is on
[the SaC compiler page](sac-compiler-integration.md).

## To design

- How a package is built in the [central cache](central-cache.md), and a project
  in its own directory, in which order, and with which options for `sac2c`.
- What identifies a build, such as the commit, the builds of its dependencies,
  the version of `sac2c`, the target and the options.
- How programs find their libraries at run time.
- `knapsac build` and `knapsac run`, with the exact calls of `sac2c` for an
  example project.
