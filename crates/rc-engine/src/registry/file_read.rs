//! Bounded text and hex reads.

use super::{CommandClass, CommandSpec};

/// This group's rows, sorted by id.
pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "files.read_hex",
        class: CommandClass::Read,
        summary: "A capped window of a file as hex rows, as xxd prints them; private keys withheld",
    },
    CommandSpec {
        id: "files.read_text",
        class: CommandClass::Read,
        summary: "A capped window of a file as text in its detected encoding, and whether it was cut",
    },
];

/// This group's [`super::Command`] variants, each after its id: `command.rs` gathers the
/// groups' lists into the enum, its serde names and [`super::Command::id`].
macro_rules! commands {
    ($next:ident, $rest:tt, { $($done:tt)* }) => {
        $next! { $rest, { $($done)*
            "files.read_hex" => ReadHex(ReadHexRequest),
            "files.read_text" => ReadText(ReadTextRequest),
        } }
    };
}
pub(super) use commands;
