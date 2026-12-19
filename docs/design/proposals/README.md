# Proposals

Open design proposals (RFCs) for Projections. Each is a page here with a
`Status:` line under its title; once one is decided, its decisions move into
[decision records](../../../.decisions/README.md) and the page either becomes a
design document in [`docs/design/`](../) or records why it was deferred.

## Writing a proposal

A proposal starts from what's already settled. Before you write one, and again
before you list open questions:

1. Run `npm run tools -- decisions <topic>` for the proposal's topic and the
   words it introduces (for example `pipeline`, `hosted`, `trust`), and
   `npm run tools -- decisions --paths <the areas it changes>`.
2. Add a **Settled decisions this touches** section near the top that cites each
   relevant record by ID and link, and says how the proposal stays within it.
   This section is required.

An open question may not reopen a recorded decision without saying so: if a
proposal needs to change a decision, it says which record it would supersede and
why, and the change lands as a new record that supersedes the old one
([changing a decision](../../../.decisions/README.md#changing-a-decision)). A
new name for an existing thing doesn't escape its decisions: anything that
extracts is an extractor, whatever a proposal calls it, and the extractor
records apply to it.

For example, two questions that are already settled:

- Whether a hosted view or service may extract someone else's repository: no.
  Extraction runs only on the repository owner's compute
  ([0001](../../../.decisions/0001-extraction-on-owners-compute.md)).
- How extractors refer to each other: they don't. Extractions are combined only
  by an explicit downstream extractor that declares `extractor.upstream`
  ([0028](../../../.decisions/0028-extractors-are-self-contained.md)).
