/*
 * KnapSaC's own version of sac2c's `src/include/getoptions.h`, for the table
 * of sac2c's options (see "The table" in doc/design/sac2c-options.md).
 *
 * `build.rs` runs the C preprocessor on the function `AnalyseCommandlineSac2c`
 * with this file. Each macro writes a record that starts with `@` instead of
 * code, and drops the action that sac2c runs. An option with a block, from
 * `ARGS_OPTION_BEGIN` to `ARGS_OPTION_END`, keeps the code of its block,
 * between `@OPTION` and `@END`; `build.rs` only reads the records in it.
 *
 * Every macro of sac2c's `getoptions.h` is defined here. A macro that sac2c
 * adds later stays in the output with its name, and `build.rs` reports it.
 */

#ifndef KNAPSAC_GETOPTIONS_H
#define KNAPSAC_GETOPTIONS_H

#define ARGS_BEGIN(argc, argv)
#define ARGS_END()

/* An option without an argument, matched exactly. */
#define ARGS_FLAG(s, ...) @FLAG s
/* An option with an argument, joined to it or in the next word. */
#define ARGS_OPTION(s, ...) @OPTION s @END
/* An option whose argument may be missing. */
#define ARGS_OPTION_ALLOW_EMPTY(s, ...) @OPTIONAL s
/* An option matched exactly, whose argument is always the next word. */
#define ARGS_FIXED(s, ...) @FIXED s

#define ARGS_OPTION_BEGIN(s) @OPTION s
#define ARGS_OPTION_END(s) @END

#define ARG_CHOICE_BEGIN()
#define ARG_CHOICE(choice, ...) @CHOICE choice
#define ARG_CHOICE_END()

#define ARG_FLAGMASK_BEGIN() @MASK
#define ARG_FLAGMASK(c, ...) @FLAG_CHAR c
#define ARG_FLAGMASK_END() @MASK_END

#define ARG_NUM(id)
#define ARG_INT(id)
#define ARG_RANGE(id, min, max)

#define ARGS_ARGUMENT(...)
#define ARGS_UNKNOWN(...)
#define ARGS_ERROR(msg)

#define CONVERT_TO_TYPEOF(x)

#endif /* KNAPSAC_GETOPTIONS_H */
