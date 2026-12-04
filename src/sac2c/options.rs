//! The table of `sac2c`'s options, which `build.rs` makes from `sac2c`'s source
//! code (see "The table" in `doc/design/sac2c-options.md`).

/// An option of `sac2c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sac2cOption {
    /// The name without the dash, such as `O` or `check`.
    pub name: &'static str,
    /// How it takes its argument.
    pub kind: OptionKind,
    /// Which arguments it accepts.
    pub values: OptionValues,
    /// Whether it exists only in a debug build of `sac2c`.
    pub debug: bool,
    /// What KnapSaC allows it for.
    pub class: OptionClass,
}

/// How an option takes its argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    /// No argument. The word must be the option exactly, such as `-g`.
    Flag,
    /// An argument, joined to the option, as in `-O3`, or in the next word.
    Argument,
    /// Like [`Argument`](OptionKind::Argument), but the argument may be
    /// missing, as for `-h`.
    OptionalArgument,
    /// The word must be the option exactly, and the next word is its
    /// argument, as for `-Xc`.
    Fixed,
}

/// Which arguments an option accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionValues {
    /// Any argument, which `sac2c` checks itself, or none.
    Any,
    /// One of these words, such as `simple` for `-mt_bind`.
    Choices(&'static [&'static str]),
    /// Any of these characters, such as `c` for `-check`.
    Flags(&'static str),
}

/// The class of an option (see "Classes of options" in
/// `doc/design/sac2c-options.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionClass {
    /// Allowed in every command.
    Allowed,
    /// Changes only what `sac2c` prints.
    OutputOnly,
    /// Exists only in a debug build of `sac2c`.
    Debug,
    /// Controlled by KnapSaC.
    ControlledByKnapsac,
    /// Never passed to `sac2c`.
    Never,
    /// Stops or replaces the build.
    StopsBuild,
    /// Internal to `sac2c`.
    Internal,
    /// Has no effect in `sac2c`.
    NoEffect,
}

include!(concat!(env!("OUT_DIR"), "/sac2c_options.rs"));
