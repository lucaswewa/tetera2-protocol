//! Running other programs: npm, which Windows names differently.

use std::process::Command;

/// npm as Windows names it: a `.cmd` script, which `Command` runs only by its full name.
pub fn npm() -> Command {
    Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" })
}
