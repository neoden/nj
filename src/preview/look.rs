//! How each role looks on the screen. This table is the only place that
//! says it: the builder gives pieces their roles and does not know what a
//! role looks like.
//!
//! Two readers. The layout reads `upper` only: capitals can change the
//! width of the text, so they are applied before it is wrapped. The reader
//! applies the rest when it puts a row into cells.

use super::page::Roles;
use crate::canvas::style::{Face, Ink};

/// How text is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub face: Face,
    /// What the cells say the text is. The terminal layer decides the
    /// colours of an ink, as it does for the editor's text.
    pub ink: Ink,
    /// Shown in capitals.
    pub upper: bool,
}

const PLAIN: Look = Look {
    face: Face::empty(),
    ink: Ink::Text,
    upper: false,
};

/// Ordinary text in this face.
const fn face(face: Face) -> Look {
    Look { face, ..PLAIN }
}

/// One row per role. To show a role another way, change its row.
const LOOKS: [(Roles, Look); 13] = [
    (Roles::TABLE_HEAD, face(Face::BOLD)),
    // Dim, like the editor's own rules.
    (
        Roles::RULE,
        Look {
            ink: Ink::Rule,
            ..PLAIN
        },
    ),
    (Roles::EMPHASIS, face(Face::ITALIC)),
    (Roles::STRONG, face(Face::BOLD)),
    (Roles::STRUCK, face(Face::STRIKE)),
    (Roles::LINK, face(Face::UNDERLINE)),
    (
        Roles::CODE,
        Look {
            ink: Ink::Code,
            ..PLAIN
        },
    ),
    (
        Roles::HEADING_1,
        Look {
            face: Face::BOLD,
            upper: true,
            ..PLAIN
        },
    ),
    (Roles::HEADING_2, face(Face::BOLD)),
    (Roles::HEADING_3, face(Face::BOLD)),
    (Roles::HEADING_4, face(Face::BOLD)),
    (Roles::HEADING_5, face(Face::BOLD)),
    (Roles::HEADING_6, face(Face::BOLD)),
];

/// The look of text with these roles. The faces of all its roles are put
/// together, and it is in capitals if any of them is. The ink is that of
/// the last row here that has one.
pub fn of(roles: Roles) -> Look {
    let mut look = PLAIN;
    for (role, its) in LOOKS {
        if !roles.contains(role) {
            continue;
        }
        look.face |= its.face;
        look.upper |= its.upper;
        if its.ink != Ink::Text {
            look.ink = its.ink;
        }
    }
    look
}
