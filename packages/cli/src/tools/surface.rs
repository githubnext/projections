//! How a host's tool notes name the view it shows, and what they say when it shows none.

/// What notes say when nothing shows a view: how a host's view tools read when it shows none.
#[derive(Clone, Copy, Debug)]
pub struct Absent<'a> {
    /// `the viewer shows nothing`, or `no projection tab is open`: why there is nothing to take a projection from.
    pub missing: &'a str,
    /// `nothing is shown in the viewer`, or `no projection tab is open`: why revisions are the suggested ones.
    pub suggested: &'a str,
}

/// The viewer's words when it shows nothing.
pub const VIEWER_ABSENT: Absent<'static> = Absent {
    missing: "the viewer shows nothing",
    suggested: "nothing is shown in the viewer",
};

/// `words` with its first letter a capital, as a sentence starts.
pub(crate) fn capitalized(words: &str) -> String {
    let mut characters = words.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}
