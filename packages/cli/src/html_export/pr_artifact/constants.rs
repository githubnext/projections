//! What the `--pr-artifact` page's opening comment draws.

/// The Projections mark (a projector seen from the side, its lens a circle) in `#` and spaces, one line each, at the
/// top of the page's opening comment, which is what GitHub's Code view shows first. Drawn for that view's 12px
/// monospace cells, about 2.5 times taller than wide, so the lens reads round there. At most 32 columns wide, with no
/// trailing spaces.
pub const MARK: &[&str] = &[
    "                  #######",
    "               #############",
    "              ####       ####",
    "  #########  ###   #####   ###",
    "###           ####       ####",
    "##             #############",
    "##                #######",
    "##     ######                 ##",
    "##                            ##",
    "##                            ##",
    " ##############################",
    "     ####              ####",
];

/// The most columns a line of the mark takes, as it was drawn; the tests hold it to that.
#[cfg(test)]
pub const MARK_COLUMNS: usize = 32;
