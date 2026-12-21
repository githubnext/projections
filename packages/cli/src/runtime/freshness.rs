//! Whether what an extractor read still held when it finished: the working
//! tree or clean `HEAD` it ran on in place, and the build outputs it was
//! given. Either changing labels the extraction `stale`, since it may describe
//! neither version.

use anyhow::Result;
use serde_json::Value;

use super::{Runner, build_outputs, placement::Placement};

impl Runner {
    /// Labels a finished extraction `stale`, with a limitation saying why, for
    /// each input that changed while it ran.
    pub(super) fn label_changed_inputs(&self, definition: &Value, placement: &mut Placement) -> Result<()> {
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
        Ok(())
    }
}

fn stale(placement: &mut Placement, limitation: &str) {
    placement.fidelity = "stale";
    placement.limitations.push(limitation.into());
}
