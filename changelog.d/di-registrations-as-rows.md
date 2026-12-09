---
section: fixes
---

- **The dependency-injection renderer lists a service's registrations, each with its own change** (#PR). A service registered more than once was drawn as its last registration, so appending one (bitwarden/server#8917 appended `ConfigureForwardedHeadersOptions` to `IConfigureOptions<ForwardedHeadersOptions>`) read as a swapped implementation, a lifetime change and `Registration count 1 → 2`. Its card now lists every registration in order with its implementation and lifetime, marks the one a single injection resolves (`Resolved (last wins)`), and matches registrations across revisions by implementation, so an appended or inserted registration is one added row and the others stay unchanged. The summary bar no longer has a `registration count changed` fact; the registrations figure counts them.
