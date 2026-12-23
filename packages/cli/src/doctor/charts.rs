//! A Helm chart a definition renders whose `charts/` directory lacks dependencies it lists from a repository, which
//! `helm template` fails without: rendering it fetches them only with `--remote`, so the checkout needs them otherwise.

use projections_extractor_catalog::candidacy::{chart_advice, chart_needs};
use serde_json::Value;
use std::path::Path;

/// The built-ins that render the chart `inputs.helm.chart` names.
const RENDER_CHARTS: [&str; 2] = ["kubernetes-resources", "tetragon-policies"];

/// What the chart `definition` renders, in the project at `project`, lacks of the dependencies it lists from a
/// repository, and what to do: nothing for a definition that renders no chart, or a chart that lacks none (one in
/// another directory of the repository is built from it). Explore says the same of a chart it proposes, so an
/// adopted proposal's need isn't said twice.
pub(super) fn missing(project: &Path, definition: &Value) -> Option<String> {
    if !RENDER_CHARTS.contains(&definition["extractor"].as_str()?) {
        return None;
    }
    // A file of rendered manifests is read instead of any chart.
    if !definition["inputs"]["renderedManifestsPath"].is_null() {
        return None;
    }
    let chart = definition["inputs"]["helm"]["chart"].as_str()?;
    let directory = project.join(chart);
    if !directory.is_dir() {
        return None;
    }
    chart_advice(chart, &chart_needs(&directory)).map(|advice| advice.message)
}

#[cfg(test)]
mod tests {
    use super::missing;
    use serde_json::json;
    use std::fs;

    #[test]
    fn a_chart_lacking_a_dependency_from_a_repository_says_what_fetches_it() {
        let root = tempfile::tempdir().unwrap();
        let chart = root.path().join("charts/stack");
        fs::create_dir_all(chart.join("charts")).unwrap();
        fs::write(
            chart.join("Chart.yaml"),
            "apiVersion: v2\nname: stack\nversion: 1.0.0\ndependencies:\n  - {name: grafana, version: \"10.1.*\", repository: \"oci://registry.example/charts\"}\n  - {name: common, version: 1.0.0, repository: \"file://../common\"}\n",
        )
        .unwrap();
        fs::write(
            chart.join("Chart.lock"),
            "dependencies:\n  - {name: grafana, version: 10.1.2, repository: \"oci://registry.example/charts\"}\n  - {name: common, version: 1.0.0, repository: \"file://../common\"}\n",
        )
        .unwrap();
        let definition = json!({"id": "stack", "extractor": "kubernetes-resources", "inputs": {"helm": {"chart": "charts/stack"}}});
        let message = missing(root.path(), &definition).unwrap();
        assert!(
            message.contains("(grafana 10.1.2, common 1.0.0)") && message.contains("pass --remote"),
            "building the local one fetches the other again: {message}"
        );
        fs::write(chart.join("charts/grafana-10.1.2.tgz"), "").unwrap();
        fs::write(chart.join("charts/common-1.0.0.tgz"), "").unwrap();
        assert_eq!(missing(root.path(), &definition), None);
        assert_eq!(
            missing(root.path(), &json!({"extractor": "kubernetes-resources", "inputs": {}})),
            None
        );
        fs::remove_file(chart.join("charts/common-1.0.0.tgz")).unwrap();
        let rendered = json!({"extractor": "tetragon-policies", "inputs": {"helm": {"chart": "charts/stack"}, "renderedManifestsPath": "rendered.yaml"}});
        assert_eq!(missing(root.path(), &rendered), None, "a rendered file is read instead");
    }
}
