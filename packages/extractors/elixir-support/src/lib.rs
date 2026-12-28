//! Interim: runs the Elixir built-ins' programs ([`program`]), until the Elixir extractors publish to hex.pm
//! (`.decisions/0101-elixir-extractors-bundled-until-hex.md`). The built-ins read Elixir source with the Elixir reader
//! they share, `githubnext_projections_elixir`, in their programs.

pub mod program;
