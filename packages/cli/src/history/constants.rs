/// Git's tag glob for a bare, v-prefixed release (including prereleases).
pub(super) const PRODUCT_RELEASE_TAG: &str = "v[0-9]*.[0-9]*.[0-9]*";

/// Exclude tags in subdirectories, including module paths beginning with `v`.
pub(super) const PATH_PREFIXED_TAG: &str = "*/*";
