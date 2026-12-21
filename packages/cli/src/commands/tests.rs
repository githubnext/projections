use clap::Parser;

use super::Sources;
use crate::network::Remote;

/// A command that takes `Sources` and a revision range, as `compare` does.
#[derive(Parser)]
struct Command {
    #[command(flatten)]
    sources: Sources,
    range: Option<String>,
}

fn remote(args: &[&str]) -> (Remote, Option<String>) {
    let command = Command::try_parse_from(std::iter::once("projections").chain(args.iter().copied())).unwrap();
    (command.sources.policy().remote, command.range)
}

#[test]
fn remote_is_on_alone_takes_a_value_only_after_equals_and_ci_still_turns_it_on() {
    // A range after it is the range, not its value.
    assert_eq!(remote(&["--remote", "HEAD~1..HEAD"]), (Remote::On, Some("HEAD~1..HEAD".to_owned())));
    assert_eq!(remote(&["--remote=off"]).0, Remote::Off);
    assert_eq!(remote(&["--remote=auto"]).0, Remote::Auto);
    assert_eq!(remote(&[]).0, Remote::Unset);
    assert_eq!(remote(&["--ci"]).0, Remote::On);
    assert_eq!(remote(&["--ci", "--remote=off"]).0, Remote::Off);
}
