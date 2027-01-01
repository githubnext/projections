//! What explore reads of Aspire AppHosts for `aspire-app-model` before any program runs: whether C# source declares
//! one ([`declares_app_host`]) and what a projection of one reads ([`scope`]), as the
//! `GitHubNext.Projections.Extractors.Aspire` library reads them. Interim, as the bridge is
//! (`docs/builtins/README.md#interim-bundling`).

mod detect;
mod msbuild;
mod scope;

pub use detect::declares_app_host;
pub use scope::scope;
