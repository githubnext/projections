//! Whether what an extractor read still held when it finished: the working
//! tree or clean `HEAD` it ran on in place, and the build outputs it was
//! given. Either changing labels the extraction `stale`, since it may describe
//! neither version.

use anyhow::Result;
use serde_json::Value;

use super::{Runner, build_outputs, placement::Placement};
use crate::limitation::{self, Changed};

impl Runner {
    /// Labels a finished extraction `stale`, with a limitation saying why, for
    /// each input that changed while it ran.
    pub(super) fn label_changed_inputs(&self, definition: &Value, placement: &mut Placement) -> Result<()> {
        if let Some(check) = &placement.check
            && !self.unchanged(check)?
        {
            stale(placement, Changed::WorkingTree);
        }
        if let Some(root) = &placement.root
            && !placement.build_outputs.is_empty()
            && !build_outputs::current(root, definition).is_ok_and(|now| now == placement.build_outputs)
        {
            stale(placement, Changed::BuildOutputs);
        }
        Ok(())
    }
}

fn stale(placement: &mut Placement, changed: Changed) {
    placement.fidelity = "stale";
    placement.limitations.push(limitation::changed_while_running(changed));
}
