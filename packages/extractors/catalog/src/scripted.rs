//! The built-in extractors that offer Starlark scripts (experimental, decision 0210), and how the CLI runs one.

use anyhow::{Context as _, Result};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::Script;
use serde_json::Value;

/// A built-in extractor that offers Starlark scripts (experimental, decision 0210): the module a script loads, and how
/// it runs one.
struct Scripted {
    id: &'static str,
    module: &'static str,
    collect: fn(&Context, &Script) -> Result<Value>,
}

/// The built-in extractors that offer scripts.
const SCRIPTED: &[Scripted] = &[
    Scripted {
        id: projections_extractor_openapi_spec::ID,
        module: projections_extractor_openapi_spec::SCRIPT_MODULE,
        collect: projections_extractor_openapi_spec::collect_script,
    },
    Scripted {
        id: projections_extractor_kubernetes_resources::ID,
        module: projections_extractor_kubernetes_resources::SCRIPT_MODULE,
        collect: projections_extractor_kubernetes_resources::collect_script,
    },
    Scripted {
        id: projections_extractor_sql_schema::ID,
        module: projections_extractor_sql_schema::SCRIPT_MODULE,
        collect: projections_extractor_sql_schema::collect_script,
    },
    Scripted {
        id: projections_extractor_graphql_schema::ID,
        module: projections_extractor_graphql_schema::SCRIPT_MODULE,
        collect: projections_extractor_graphql_schema::collect_script,
    },
    Scripted {
        id: projections_extractor_terraform_modules::ID,
        module: projections_extractor_terraform_modules::SCRIPT_MODULE,
        collect: projections_extractor_terraform_modules::collect_script,
    },
    Scripted {
        id: projections_extractor_github_actions_jobs::ID,
        module: projections_extractor_github_actions_jobs::SCRIPT_MODULE,
        collect: projections_extractor_github_actions_jobs::collect_script,
    },
    Scripted {
        id: projections_extractor_bundler_dependencies::ID,
        module: projections_extractor_bundler_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_bundler_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_composer_dependencies::ID,
        module: projections_extractor_composer_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_composer_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_mix_dependencies::ID,
        module: projections_extractor_mix_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_mix_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_go_dependencies::ID,
        module: projections_extractor_go_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_go_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_python_dependencies::ID,
        module: projections_extractor_python_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_python_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_cargo_dependencies::ID,
        module: projections_extractor_cargo_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_cargo_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_workspace_dependencies::ID,
        module: projections_extractor_workspace_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_workspace_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_swift_package_dependencies::ID,
        module: projections_extractor_swift_package_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_swift_package_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_nuget_dependencies::ID,
        module: projections_extractor_nuget_dependencies::SCRIPT_MODULE,
        collect: projections_extractor_nuget_dependencies::collect_script,
    },
    Scripted {
        id: projections_extractor_terraform_infrastructure::ID,
        module: projections_extractor_terraform_infrastructure::SCRIPT_MODULE,
        collect: projections_extractor_terraform_infrastructure::collect_script,
    },
    Scripted {
        id: projections_extractor_azure_what_if::ID,
        module: projections_extractor_azure_what_if::SCRIPT_MODULE,
        collect: projections_extractor_azure_what_if::collect_script,
    },
    Scripted {
        id: projections_extractor_tetragon_policies::ID,
        module: projections_extractor_tetragon_policies::SCRIPT_MODULE,
        collect: projections_extractor_tetragon_policies::collect_script,
    },
    Scripted {
        id: projections_extractor_github_agentic_workflows::ID,
        module: projections_extractor_github_agentic_workflows::SCRIPT_MODULE,
        collect: projections_extractor_github_agentic_workflows::collect_script,
    },
    Scripted {
        id: projections_extractor_mcp_server::ID,
        module: projections_extractor_mcp_server::SCRIPT_MODULE,
        collect: projections_extractor_mcp_server::collect_script,
    },
    Scripted {
        id: projections_extractor_openrewrite_data_tables::ID,
        module: projections_extractor_openrewrite_data_tables::SCRIPT_MODULE,
        collect: projections_extractor_openrewrite_data_tables::collect_script,
    },
    Scripted {
        id: projections_extractor_xcode_modules::ID,
        module: projections_extractor_xcode_modules::SCRIPT_MODULE,
        collect: projections_extractor_xcode_modules::collect_script,
    },
    Scripted {
        id: projections_extractor_scip_file_references::ID,
        module: projections_extractor_scip_file_references::SCRIPT_MODULE,
        collect: projections_extractor_scip_file_references::collect_script,
    },
    Scripted {
        id: projections_extractor_code_statistics::ID,
        module: projections_extractor_code_statistics::SCRIPT_MODULE,
        collect: projections_extractor_code_statistics::collect_script,
    },
    Scripted {
        id: projections_extractor_repository_map::ID,
        module: projections_extractor_repository_map::SCRIPT_MODULE,
        collect: projections_extractor_repository_map::collect_script,
    },
    Scripted {
        id: projections_extractor_command_output::ID,
        module: projections_extractor_command_output::SCRIPT_MODULE,
        collect: projections_extractor_command_output::collect_script,
    },
    Scripted {
        id: projections_extractor_renderer_scenarios::ID,
        module: projections_extractor_renderer_scenarios::SCRIPT_MODULE,
        collect: projections_extractor_renderer_scenarios::collect_script,
    },
];

/// The IDs of the built-in extractors that offer scripts.
pub fn scripted() -> impl Iterator<Item = &'static str> {
    SCRIPTED.iter().map(|scripted| scripted.id)
}

/// The module a script for the built-in extractor `id` loads, when it offers scripts.
pub fn script_module(id: &str) -> Option<&'static str> {
    SCRIPTED.iter().find(|scripted| scripted.id == id).map(|scripted| scripted.module)
}

/// Runs the built-in extractor `id` with the pipeline `script` composes for it.
pub fn collect_script(id: &str, cx: &Context, script: &Script) -> Result<Value> {
    let scripted = SCRIPTED
        .iter()
        .find(|scripted| scripted.id == id)
        .with_context(|| format!("The built-in extractor {id} doesn't offer scripts"))?;
    (scripted.collect)(cx, script).with_context(|| format!("Extractor {id}"))
}
