# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

### 22D4: The C code and the build script (reconsider at the end of phase 22)

- **The CUDA part of `knapsac-build-c.sh` is accepted untested.** On `seq`,
  the script's FibreIO part ran with the real `sac2c` and made
  `FibreScan.tab.h`, `src/FibreIO/lex.FibreScan.o` and
  `src/FibreIO/FibreScan.tab.o`. Its CUDA part never ran: the check
  `"$@" -CBACKEND` = `Cuda`, and `nvcc` through `-cc ccmod` (`-cuda`, then
  `-dw`) on `bench.cu`, where CMake uses `ccrmod`. Inside the sandbox,
  `dev/scripts/with_sac2c.sh` could not build `sac2c` with CUDA:
  `libsac-cuda` and `libsac-cuda_reg` failed with GCC 16, which defaults to
  C23, on `typedef int bool;` in `include/runtime/essentials_h/bool.h:35`
  (log in `target/claude/design/sac2c-cuda-build.log`). Outside the sandbox,
  your own `cmake -DCUDA=on` build works without anything special. Why the
  two differ is not known. Decided for now: ignore it, and accept that the
  CUDA part may not be fully correct. At the end of phase 22, decide whether
  22I1's test builds `Benchmarking` for `cuda` with your CUDA build, and
  whether the sandbox's build of `sac2c` needs a fix.

## Review findings

Findings from the current design check or full review.
