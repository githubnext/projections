//! Whether what an extractor read still held when it finished: the working
//! tree or clean `HEAD` it ran on in place, the build outputs it was given,
//! and the upstream extractions it was handed. Any that changed label the
//! extraction `stale`, since it may describe neither version.

use anyhow::Result;
use serde_json::Value;

use super::{Runner, build_outputs, placement::Placement};

impl Runner {
    /// Labels a finished extraction `stale`, with a limitation saying why, for
    /// each input that changed while it (or an upstream extraction) ran.
    /// `upstream` holds each upstream extraction's `provenance.execution`.
    pub(super) fn label_changed_inputs(&self, definition: &Value, placement: &mut Placement, upstream: &[Value]) -> Result<()> {
        if let Some(check) = &placement.check
            && !self.unchanged(check)?
        {
            stale(
                placement,
                "The working tree changed while the extractor ran, so this extraction may describe neither version; extract again.",
            );
        }
        if let Some(root) = &placement.root
            && !placement.build_outputs.is_empty()
            && !build_outputs::current(root, definition).is_ok_and(|now| now == placement.build_outputs)
        {
            stale(
                placement,
                "Build outputs changed while the extractor ran, so this extraction may describe neither version; extract again.",
            );
        }
        if upstream_changed(upstream, &placement.build_outputs) {
            stale(
                placement,
                "An upstream extraction's inputs changed while it or this extractor ran, so this extraction may describe neither version; extract again.",
            );
        }
        if placement.fidelity == "exact" && upstream_approximate(upstream) {
            placement.fidelity = "approximate";
            placement.limitations.push(
                "Approximate: an upstream extraction it builds on is approximate (its own limitations say why: dependencies borrowed, an install that failed, prepare steps that didn't run)."
                    .into(),
            );
        }
        Ok(())
    }
}

fn stale(placement: &mut Placement, limitation: &str) {
    placement.fidelity = "stale";
    placement.limitations.push(limitation.into());
}

/// Whether an upstream extraction this run was given is approximate, as one whose install failed or whose prepare
/// steps didn't run is: what is built on it is too, and isn't reused, so a later run tries again.
pub(super) fn upstream_approximate(upstream: &[Value]) -> bool {
    upstream.iter().any(|execution| execution["fidelity"] == "approximate")
}

/// Whether an upstream extraction this run was given went stale, or read other
/// build outputs than `build_outputs` (they changed in between). `upstream`
/// holds each one's `provenance.execution`; one CI published read CI's build
/// outputs, not these.
fn upstream_changed(upstream: &[Value], build_outputs: &[Value]) -> bool {
    upstream.iter().any(|execution| {
        let outputs = execution["buildOutputs"].as_array().map_or(&[][..], Vec::as_slice);
        execution["fidelity"] == "stale" || (!build_outputs.is_empty() && execution["source"] != "ci" && outputs != build_outputs)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_stale_upstream_or_one_that_read_other_build_outputs_is_a_change() {
        let read = [json!({"path": "index.scip", "sha256": "a"})];
        let upstream =
            |fidelity: &str, source: &str, outputs: Value| json!({"source": source, "fidelity": fidelity, "buildOutputs": outputs});
        assert!(!upstream_changed(&[upstream("exact", "local-in-place", json!(read))], &read));
        assert!(upstream_changed(&[upstream("stale", "local-in-place", json!(read))], &read));
        assert!(upstream_changed(&[upstream("stale", "local-in-place", json!([]))], &[]));
        // Rebuilt after the upstream extraction read it: the same path, other bytes.
        let rebuilt = json!([{"path": "index.scip", "sha256": "b"}]);
        assert!(upstream_changed(&[upstream("exact", "local-in-place", rebuilt.clone())], &read));
        assert!(upstream_changed(&[json!({"source": "local-in-place", "fidelity": "exact"})], &read));
        // CI's upstream extraction read CI's build outputs.
        assert!(!upstream_changed(&[upstream("exact", "ci", rebuilt)], &read));
    }
}
