//! Maven POMs, by their direct dependencies: each `<dependency>` directly under the project's `<dependencies>`. The
//! versions `<dependencyManagement>` pins, the build's plugins and their dependencies, and profiles' dependencies
//! (whether a profile is active isn't known) declare none; nor do comments, CDATA sections or exclusions.

use super::jvm_go::coordinate;
use super::xml::{Event, Kind, events};

/// Where a direct dependency is: its element's ancestors, from the root.
const DIRECT: [&str; 3] = ["project", "dependencies", "dependency"];

/// The coordinate a dependency's children name: its group and its artifact.
const GROUP: &str = "groupId";
const ARTIFACT: &str = "artifactId";

/// A POM's direct dependencies' families.
pub(super) fn maven(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut path: Vec<&str> = Vec::new();
    let (mut group, mut artifact) = (None, None);
    for event in events(text) {
        match event {
            Event::Tag(tag) if tag.kind == Kind::Open => path.push(tag.name),
            Event::Tag(tag) if tag.kind == Kind::Close => {
                if path == DIRECT {
                    found.extend(group.zip(artifact).and_then(|(group, artifact)| coordinate(group, artifact)));
                    (group, artifact) = (None, None);
                }
                // A close tag closes its element and any left open inside it.
                if let Some(open) = path.iter().rposition(|name| *name == tag.name) {
                    path.truncate(open);
                }
            }
            Event::Text(text) => match path.split_last() {
                Some((&GROUP, parent)) if parent == DIRECT => group = Some(text),
                Some((&ARTIFACT, parent)) if parent == DIRECT => artifact = Some(text),
                _ => {}
            },
            Event::Tag(_) => {}
        }
    }
    found
}

#[cfg(test)]
mod tests;
