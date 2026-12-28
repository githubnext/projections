//! Interim: runs the Elixir built-ins' programs ([`program`]), until the Elixir extractors publish to hex.pm
//! (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`). The built-ins read Elixir source with the Elixir reader
//! they share, `githubnext_projections_elixir`, in their programs.

pub mod program;
