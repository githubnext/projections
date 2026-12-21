# Proposal: what extractions may contain

Status: **proposed, revised**. The direction is agreed: extractions contain only
what they need, allowlists come before masking, and values from outside the
repository stay out by default. This proposal designs the details: the order in
which the rules decide, the shared utility, the minimal diagnostics, how an
operator grants a definition's request for outside values, the canary check, the
documentation and the migration. It also audits every built-in extractor against
the policy. The second revision follows two independent reviews, one of the
policy and one that re-read the audit's findings in the code.
[Review responses](#review-responses) lists what each raised and what changed.

An extraction copies values from a repository, and sometimes from the tools an
extractor runs, into JSON. That JSON then travels further than the repository
does. A password or token that reaches an extraction, or an extraction's error,
is copied to every surface below.

## The problem

[The security architecture](../../guides/security.md) covers what attacker code
can do: trust, sandboxed comparators and renderers, verified artifacts. It says
nothing about what an extraction may contain. Each extractor decides for itself,
and five different rules have grown up:

| Rule                      | Where                                                                                                                                                                                                                                            |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Tool-marked sensitivity   | `terraform-plan` (`src/sensitive.rs`) replaces values Terraform marks sensitive, and any other string that contains one, because sensitivity is lost when a value is copied through some attributes.                                             |
| Allowlist                 | `github-actions-jobs` copies no `env` values, secrets, `with:` inputs or shell commands. `workspace-dependencies` keeps only the scheme and host of a registry URL, and a fingerprint instead of the integrity hash.                             |
| Name heuristic            | `terraform-configuration` (`sensitive_name`, public and replaceable by a stage) and `azure-what-if` (its own private `sensitive_name`, with a different list of exceptions) replace values under secret-sounding names with `(sensitive value)`. |
| URL credentials           | `dotnet-support` strips the user information from URLs in a failed tool's output (`without_credentials`); `go-request-flows` keeps only a URL's host.                                                                                            |
| The user's responsibility | `command-output` documents "never print secrets".                                                                                                                                                                                                |

The open pull request
[#1157](https://github.com/githubnext/projections/pull/1157)
(`kubernetes-resources`) adds a sixth, with its own name list, URL pattern and
setting pattern.

Rules that differ by extractor are hard to explain, test and extend. A team
can't add "our DSNs hold passwords" once; it has to find each extractor's rule,
if it has one. And none of them is tested against the case that matters most:
values that never were in the repository.

### Values from outside the repository

Several built-ins run tools that can read values nobody committed:

- `terraform-infrastructure` runs `terraform plan`, which reads remote state and
  refreshes it from the cloud. Without `--trust`, it reads `planJsonPath`, a
  file an earlier CI step usually writes with `terraform show -json`: the same
  state, including every unchanged resource's attributes, which the plan's
  console output never prints.
- `azure-what-if` calls Azure Resource Manager (ARM) for full resource payloads,
  or reads them from `whatIfJsonPath` without `--trust`.
- `dotnet-di` and `efcore-schema` start the application's host in the
  `Development` environment, where its user secrets are readable, and their
  default definitions pass `HOME`.
- `django-schema` imports the project's settings module, which usually reads
  `SECRET_KEY` and database settings from the environment or a `.env` file.
- `spring-di` and `nestjs-di` start the application.
- `command-output` copies a command's output.

These values can reach the extraction directly (a column default the running
model computed), or indirectly, through a tool's failure text.

### Where extractions and diagnostics go

| Surface                                                                                              | What it carries                                                                                                | Readers                                                                     |
| ---------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| The CI artifact and its manifest                                                                     | Saved extractions; each failed projection's `diagnostics`                                                      | Everyone who can read the repository's Actions artifacts                    |
| Pull request comments, their images and their HTML viewers (`compare@v0`, `publish@v0`)              | Drawn comparisons, change lists, and a failed head's first diagnostic                                          | Everyone who can read the pull request; images are committed to a branch    |
| Job summaries and `::error` annotations                                                              | Failure diagnostics                                                                                            | Everyone who can read the run                                               |
| Verification output and SARIF                                                                        | Structural rule violations, with the fields they name                                                          | Code scanning readers                                                       |
| HTML exports                                                                                         | The whole extraction or comparison, in a standalone file                                                       | Whoever the file is sent to                                                 |
| The CLI's `--json` error document, the viewer's jobs API, MCP tool results and prepare-step failures | Raw extractor stderr (up to 64 KiB in `--json`, 1 MiB in the jobs API), and a prepare step's last output lines | The local user, anyone with the viewer's URL, and an agent's model provider |
| The extraction cache in the user's cache directory                                                   | Saved extractions, reused within an environment fingerprint                                                    | The local user                                                              |
| Screenshots of any of these                                                                          | Whatever was on screen                                                                                         | Anyone                                                                      |

The runner chooses a failed projection's diagnostic by reading the failure
report an extractor wrote, and, when there is none, by picking the line of its
stderr that names the error. The Rust SDK's `serve` writes a failure report only
for an error made with `fail`; for every other error, such as a tool that
failed, the runner scrapes stderr. And `Failure::said()` puts the last 3 KiB of
a failed tool's stderr into the error. So a tool's raw output reaches every
surface above that shows diagnostics.

## The policy

1. **An extraction contains only the values it needs to draw and compare.**
   Allowlists, which copy only fields known to be safe, are preferred to masking
   or filtering, which copy everything they don't recognize.
2. **Values from outside the repository are never emitted unless the tool shows
   they come from the repository, or an operator grants the definition's request
   for them.** A definition can ask; it can't grant itself. The grant comes from
   outside the revision being reviewed.
3. **One shared, composable redaction utility** in the SDKs holds the name rule,
   credential patterns, the placeholder and the values known to be sensitive.
   Built-ins and custom extractors share it, and a team extends it with a stage,
   as for every built-in
   ([built-ins from public parts](../built-ins-from-public-parts.md)). Masking
   is the backstop where an allowlist isn't feasible, never a grant.
4. **It's enforced.** Each built-in's tests show what it does emit and what it
   withholds, with canary values planted in its fixtures, its environment and
   its tools, and those tests' results are recorded.
5. **It's documented** in a "What extractions may contain" section of the
   security guide, with author and operator responsibilities, which grows only
   as the protections it describes ship.

### Terms

- **Repository values** are read from the revision's files: source, manifests,
  lockfiles and other files the revision tracks.
- **Outside values** are anything else: values a tool or a running application
  reads from state, the environment, user secrets, a credential store, a cloud
  API or the network, and free text a process prints. A file an earlier step
  wrote (`planJsonPath`, `whatIfJsonPath`, build outputs) holds whatever that
  step put in it, so its contents are classified by what they are, not by where
  the extractor read them: a Terraform plan's attribute values are state.
- **A sensitivity marking** is a tool saying a value is secret: Terraform's
  `sensitive` and `*_sensitive` trees, a sensitive variable. It withholds what
  it marks, and says nothing about the rest: an unmarked outside value is still
  outside. Terraform's providers leave a Lambda function's environment variables
  unmarked, for one.
- **A provenance marking** is a tool showing where a value came from. A value
  the tool traces to the repository is a repository value. In a Terraform plan,
  that's a planned value equal to the `constant_value` the plan's
  `configuration` gives that attribute, with no `references`. Equality matters:
  with `lifecycle.ignore_changes`, the configuration can hold an innocent
  literal while the planned value keeps what state holds, so a planned value
  that differs from its configured literal is outside. An expression that
  references a variable or a data source traces to `TF_VAR_*`, an untracked
  `.tfvars` file or a remote secret, so it doesn't qualify either.
- **A typed field** is one whose meaning the tool documents and whose values are
  constrained so that it can't hold a secret: a package version, a resource
  type, a CLR type name, a framework-defined lifetime. A string field with a
  well-known name isn't typed.
- **A field group** is a named set of fields an extractor documents, such as
  `terraform-infrastructure`'s `state-attributes`. Requests and grants name
  field groups, not whole categories.

A committed secret is still a leak when it is copied: an extraction copies it
somewhere with different readers and a longer life. So committed literals under
secret-sounding names, in URL credentials and in objects that hold secrets by
type (a Kubernetes Secret) are withheld too. A committed secret under an
innocent name is shown: no rule can tell it from any other string, and the
[documentation](#documentation) says so.

### The order of the rules

For each fact an extractor could emit, the first rule that decides wins:

1. **Not needed: omitted.** A fact no drawing, comparison or diagnostic needs is
   left out.
2. **Known sensitive: withheld.** A value a tool marks sensitive, a value under
   a secret-sounding name, credentials in a URL, a payload that holds secrets by
   type and a value of the environment's secrets are withheld, whatever its
   origin, whatever is granted, and whatever a stage says about names.
3. **Typed, or a reviewed structural fact: emitted.** Typed fields, and the
   structural facts each built-in documents (names, kinds, relationships,
   counts), with their constraints and what an unknown variant becomes.
4. **Anything else needs positive evidence.** A repository value, or one a
   provenance marking traces to the repository, may be emitted when the built-in
   selects it. An outside value is emitted only in a field group an operator
   granted. A value of mixed or unknown origin is outside. When origin can't be
   established, the structure stays and the value doesn't: the attribute is
   listed, without what it holds.
5. **Backstop.** Marks and credential patterns are applied to everything that
   passed, as a last line, never as a reason to emit.

Repository literals are eligible, not chosen: a built-in still emits only the
literals its drawing needs.

### Withheld values in comparisons

Two values that both read `(sensitive value)` are not known to be equal: the
underlying values may differ. So a withheld value is never evidence that nothing
changed. Where the tool reports its own change classification (Terraform's
actions, what-if's change types), the extraction keeps it beside the withheld
value, and the comparison uses it. Otherwise the built-in lists a limitation
("values under secret-sounding names are withheld, so a change to one alone
doesn't show"), as `kubernetes-resources` already does for Secrets. No
fingerprint of a withheld value is computed to keep change detection: an
unsalted digest of a short secret can be reversed by guessing.

## The shared utility

### Rust

A `redaction` module in `projections-extractor-sdk`, public like the rest of the
crate. It separates three things: **selection**, which each built-in does with
its own typed stages and which no generic helper can do for it; **rules**, the
extensible heuristics for names and text; and **marks**, the exact values known
to be sensitive in this run.

```rust
/// What a withheld value reads.
pub const SENSITIVE: &str = "(sensitive value)";

/// The values known to be sensitive in one extraction: the environment's secrets, what a tool marked, what a stage
/// marked. One per request, shared by the context and every stage; it only grows, and never exposes its values.
#[derive(Clone)]
pub struct Marks(/* Rc<RefCell<…>>, shared */);

impl Marks {
    /// Marks `value`.
    pub fn mark(&self, value: &str);
    /// Marks the scalars of `value` that a parallel tree of booleans (Terraform's `*_sensitive`) marks.
    pub fn mark_tree(&self, value: &Value, sensitive: &Value);
    /// Whether `text` contains a marked value.
    pub fn reveals(&self, text: &str) -> bool;
}

/// The rules for withholding values: name rules and text rules, over the run's marks.
#[derive(Clone)]
pub struct Redaction { /* rules, and the run's Marks */ }

impl Redaction {
    /// This rule with `rule` asked first about every name: `Some(true)` it holds a secret, `None` no opinion.
    /// `Some(false)` only answers the name heuristic; it never shows a marked value, a credential or a typed secret.
    pub fn with_names(self, rule: impl Fn(&str) -> Option<bool> + 'static) -> Self;
    /// This rule with `rule` replacing what it finds in free text, after the shared patterns: a house DSN format.
    pub fn with_text(self, rule: impl Fn(&str) -> Option<String> + 'static) -> Self;
    /// The run's marks, to add to.
    pub fn marks(&self) -> &Marks;
    /// Whether `name` holds a secret, by the name rules.
    pub fn sensitive_name(&self, name: &str) -> bool;
    /// A literal written under `name`: `SENSITIVE` when the name holds a secret or it reveals a mark, else the literal
    /// without credentials. A reference (`$(DB_PASSWORD)`, `${{ secrets.TOKEN }}`) is kept.
    pub fn value<'a>(&self, name: &str, value: &'a str) -> Cow<'a, str>;
    /// Free text, such as a command line: credentials, secret-sounding settings and marks replaced.
    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str>;
    /// A JSON value, each string by the key it is under, an array's items by the array's, and an object with a `name`
    /// and a `value` (`{"name": "DB_PASSWORD", "value": …}`) by its `name`.
    pub fn json(&self, name: &str, value: &Value) -> Value;
}

/// The default name rule, public so a rule can wrap it.
pub fn sensitive_name(name: &str) -> bool;
/// `url` without its user information or credential query parameters.
pub fn without_credentials<'a>(url: &'a str) -> Cow<'a, str>;
/// Whether a text only refers to a value held elsewhere (`$(NAME)`, `${NAME}`, `${{ secrets.NAME }}`).
pub fn reference(text: &str) -> bool;
```

`Context::redaction()` returns the run's `Redaction`, holding the run's `Marks`.
A stage can add rules and marks; it can't remove either, because the marks are
shared and the boundary below reads them from the context, not from whatever
`Redaction` a stage holds. Built-ins whose helper runs before their stages
(`spring-beans` analyses the application before it composes) take the context's
`Redaction` into their stage state when they're built.

### The name rule

The default merges the existing lists. A name holds a secret when, with `_`, `-`
and `.` removed and lowercased, it contains `password`, `passwd`, `passphrase`,
`secret`, `token`, `credential`, `connectionstring`, `sas`, `apikey`,
`privatekey`, `accesskey`, `encryptionkey` or `signingkey`, or ends in `key`
after a separator (`tls.key`, `signing_key`), and doesn't end in a suffix that
only identifies or describes one: `id`, `ids`, `arn`, `arns`, `uri`, `url`,
`name`, `names`, `ref`, `path`, `file`, `dir`, `source`, `type`, `version`,
`size`, `length`, `ttl`, `expiry`, `seconds`, `minutes`, `vault`, `policy`,
`policies`, `permissions`, `enabled`, `count`, `rotation`, `usage`, `spec` or
`algorithm`. A bare `key` and a `publickey` aren't secret. Against today's
lists, `azure-what-if` starts showing values under names ending in `arn`,
`enabled`, `count`, `rotation`, `usage`, `spec` and `algorithm` and a bare
`key`, as `terraform-configuration` already does; both start withholding the
words only `kubernetes-resources` lists. The pull request that merges them lists
each golden that changes.

### The text grammar

`text()` and `without_credentials` replace, in order:

- a URL's user information, `scheme://user:password@host`, ending at the first
  `/`, `?`, `#`, whitespace, quote or closing bracket;
- credential query parameters, by the name rule plus `sig` (an Azure SAS
  signature) and `code` (an Azure Functions key) (`?sig=…`, `?access_token=…`,
  `&api_key=…`);
- settings whose name holds a secret, written `name=value`, `name: value` or
  `--name value`, which covers ADO.NET and ODBC connection strings
  (`Password=…;`) and command lines. A value that starts with a quote runs to
  its closing quote, honoring the quoting rules of the format it's in (a doubled
  quote inside a connection string, a backslash in a shell word); one that
  starts with `{` (ODBC's `PWD={…}`) runs to its closing `}`, with `}}` read as
  a literal brace; any other runs to `;`, `&` or whitespace. A quote that never
  closes withholds the rest of the text, failing closed;
- a DSN's password, `user:password@tcp(` and `user:password@(`;
- every mark, whole or inside a longer string.

A mark under six characters is withheld only where it is a whole value, so a
marked `1` never blanks every port. That's the one exception to "wherever it
appears", and the canary check plants a short canary to show the whole-value
case works.

### Extending it with a stage

Each built-in keeps its `Redaction` in the state its stages share
(`terraform-configuration`'s `Database`, a schema's `Schema`), where
`terraform-configuration` has `Database::secret` today. A team's stage before
the reading stage extends it:

```rust
use projections_extractor_terraform_configuration::{STAGE_CONFIGURATION, Stage, defaults};

fn main() -> std::process::ExitCode {
    // At Example Freight, `*_dsn` holds a password, `token_bucket_*` sizes a rate limiter, and the billing service's
    // DSNs look like `billing://<account>/<secret>`.
    let house = Stage::new("house secrets", |database| {
        database.redaction = database
            .redaction
            .clone()
            .with_names(|name| {
                if name.ends_with("_dsn") {
                    Some(true)
                } else if name.starts_with("token_bucket_") {
                    Some(false)
                } else {
                    None
                }
            })
            .with_text(|text| text.strip_prefix("billing://").map(|rest| {
                let account = rest.split('/').next().unwrap_or_default();
                format!("billing://{account}/(sensitive value)")
            }));
        Ok(())
    });
    projections_extractor_terraform_configuration::main(|options| defaults(options).before(STAGE_CONFIGURATION, [house]))
}
```

The stage's `Some(false)` for `token_bucket_secret` shows its value unless that
value is marked or looks like a credential. `Database::secret` stays as a
deprecated alias for one release: a rule set there becomes a name rule.

Each built-in's README gets a line in its "Extending" section, and its
conformance test composes a house rule like this one.

### TypeScript, Go and Python

Rust comes first and is the reference. The TypeScript SDK follows, because
`nestjs-di`, `effect-di` and `typescript-public-api` are written in it; then Go,
for `go-public-api` and `go-request-flows`; Python last, for custom extractors.
Each gets the same names in the [concept table](../../contracts/extractors.md),
which `extractor-sdks.test.mjs` checks:

| Concept         | TypeScript             | Python                  | Rust                             | Go                   |
| --------------- | ---------------------- | ----------------------- | -------------------------------- | -------------------- |
| The placeholder | `SENSITIVE`            | `SENSITIVE`             | `redaction::SENSITIVE`           | `Sensitive`          |
| The rule        | `Redaction`            | `Redaction`             | `redaction::Redaction`           | `Redaction`          |
| The run's rule  | `Request.redaction`    | `Request.redaction`     | `Context::redaction`             | `Request.Redaction`  |
| The name rule   | `sensitiveName()`      | `sensitive_name()`      | `redaction::sensitive_name`      | `SensitiveName`      |
| URL credentials | `withoutCredentials()` | `without_credentials()` | `redaction::without_credentials` | `WithoutCredentials` |

Names alone don't keep them consistent, so a shared file of behavioral cases,
`packages/schemas/fixtures/redaction.json` (names, literals, texts, URLs, JSON
values and marks, each with its expected output), is run by every SDK's tests,
the way `extractor-helpers.json` is today. An SDK ships its utility only once it
passes every case.

Helpers in other languages (the .NET, Java, Python and Node helpers that run an
application) don't redact. They select structural facts, report marks, and leave
the rest to the Rust side: see [running applications](#running-applications).

## Diagnostics

A diagnostic is the one place where free text from a tool meets a public
surface, so it gets a fixed shape. The **envelope** is what reaches the CI
artifact, pull request comments, job summaries and annotations:

- a stable **code** (`TOOL_FAILED`, `BUILD_FAILED`, `TRUST_REQUIRED`);
- a **summary** the extractor wrote itself, from its own vocabulary, never a
  tool's message: "dotnet build failed with 3 errors";
- a **location** the extractor validated, a path relative to the project and a
  line, when there is one;
- **counts**, and a **remediation** the extractor wrote: "run `dotnet build`
  locally to see them".

A tool's message, a compiler's error text and an application's exception are
**payload**: arbitrary text, however well parsed, since a compiler quotes the
source line and an application formats whatever it likes. Payload goes to the
run's log (the terminal, or the CI job's log) through `text()`, and never into
the envelope. Seeing it in a saved artifact is a local debugging choice:
`--diagnostics full` on the CLI, never a CI default and never something a
definition asks for. A CI log isn't treated as safe either: GitHub Actions masks
only the secrets the workflow registered, so the payload is redacted on its way
there too.

### The boundary

The SDK's `main` and `serve` apply it, so no extractor has to remember:

- **Every error becomes a failure report.** `serve` writes a failure report for
  every error, not only for `fail`'s: an error that isn't a `Failed` becomes
  `TOOL_FAILED` or `EXTRACTOR_FAILED` with a summary built from the extractor's
  own context strings (`Extractor tool dotnet failed`), without `said()`. So the
  runner never needs to scrape stderr for an SDK extractor.
- **The runner stops promoting stderr lines.** For an extractor that wrote no
  report (a custom extractor speaking the protocol directly), the runner keeps
  its stderr in the log and gives the envelope a generic `EXTRACTOR_FAILED`,
  naming the log. A line it picked from stderr appears only with
  `--diagnostics full`.
- **The extraction.** Every mark in the finished extraction is replaced, by the
  marks the run learned by the time it writes, not only those known when a value
  was read. A mark found in an item's ID, a relationship's endpoints or an
  object key isn't replaced, because two IDs could collapse into one: the
  extraction fails with `SENSITIVE_IDENTITY`, naming the field path, never the
  value. A built-in builds IDs from selected facts, with credentials already
  stripped, so this only catches a bug.
- **Stderr and the log** pass through `text()` with all marks on the way out.
- **The CLI's own surfaces** follow the same shape: the `--json` error document,
  the viewer's jobs API, MCP tool results and prepare-step failures carry the
  envelope by default and redacted payload only with `--diagnostics full`. A
  prepare step's environment gets the same marks as an extractor's, which covers
  proxy variables with credentials (`HTTPS_PROXY=http://user:pass@…`).

The extractor contract's
[stderr and failure report](../../contracts/extractors.md) sections change with
it, so custom extractors know what the runner shows.

## Requesting and granting outside values

### The request

A definition asks for outside values with `disclose`, naming each field group it
wants and why:

```json
{
  "id": "staging-infrastructure",
  "extractor": "terraform-infrastructure",
  "inputs": {"planJsonPath": ".projections/inputs/staging-plan.json"},
  "disclose": {
    "state-endpoints": "Reviewers need to see the load balancer and database endpoints the plan changes in staging."
  }
}
```

- **Field groups are declared by the extractor.** A built-in's descriptor lists
  the groups it can emit outside values in, each with its fields, a sentence
  saying what it covers, and the kind it reports as: `environment`, `tool`,
  `state` or `application`. `projections extractor view <id>` lists them. A
  group the built-in doesn't declare is an invalid definition. A custom
  extractor declares its groups in its definition's `extractor.groups`, and
  reads grants with `Context::granted(group)`.
- **The reason is required**, for the reviewer. It doesn't authorize anything.
- **It's part of the definition digest**, because it can change what an
  extraction contains.

### The grant

A request does nothing until an operator grants it, from outside the revision
being extracted:

- **Locally**, with `--allow-disclose <projection>/<group>` on the command, or
  the same list in the user's own configuration, never a file in the repository.
- **In CI**, with the Action's `allow-disclose` input. Its documentation and
  `projections init`'s workflow fill it from a repository variable
  (`${{ vars.PROJECTIONS_ALLOW_DISCLOSE }}`), which only repository
  administrators change and a pull request can't.

The effective grant is the intersection of request and grant. A request without
a grant is withheld and listed in the extraction's `metadata.limitations`
("asked for `state-endpoints`; not granted"); a grant without a request does
nothing. The extraction's provenance records the effective grant, and the CI
manifest records it per projection, so every consumer can tell what was
disclosed without reading the values. Requests, grants and their intersection
are logged, never the values.

Why not let the base revision's definition decide, as comparisons do? Because a
CI job projects the commit it checked out, with that commit's definitions: a
pull request's job extracts with the head's definition, and a projection the
pull request adds or redefines has no base definition at all. The base default
governs how a comparison is judged; it was never a publication decision.

What this doesn't stop: someone who can edit the workflow that runs with the
credentials outside values come from can already print those credentials, so a
grant in a workflow file is no weaker than the workflow itself. Fork pull
requests run without secrets, so the tools that produce outside values can't
reach them there. The cap protects against what's realistic: a definition change
that widens what a projection shows without anyone deciding to.

### Publishing is capped by the base

Consumers combine artifacts and run from the default branch's workflow (the pull
request comment workflow runs on `workflow_run`), so they sit outside the pull
request too. Before they draw, export or comment:

- **`compare@v0`** compares what each projection's head is granted with the base
  artifact's. A group's name isn't enough, since a redefined custom extractor
  can put new fields in a group already granted. So the manifest records, for
  each effective grant, the group's scope digest: the built-in's name and
  version, or the definition digest for a custom extractor, whose digest covers
  its sources and its `extractor.groups`. A projection with any effective grant
  isn't drawn, exported or put in the comment unless the base artifact has the
  same grant with the same scope digest. That covers a projection the pull
  request adds or redefines (both of which draw the head alone today) and a
  group whose meaning changed. The comment says "This pull request widens what
  `staging-infrastructure` shows (`state-endpoints`): it is drawn once that's
  merged."
- **Hosted views** apply the same rule, and label a projection with any
  effective grant: "shows values from outside the repository: state".
- **HTML exports** of an extraction with an effective grant carry the same label
  inside the page.

### Caching and reuse

An extraction with an effective grant is never written to the shared extraction
cache, since state and live values change without the revision changing. Every
extraction records the policy version it was made under, and the cache key
includes it and the effective grants, so a changed default or a revoked grant
never serves an older extraction. Changing defaults doesn't rewrite what was
already published: an artifact keeps what it had until it expires.

### Files an earlier step wrote

`planJsonPath` and `whatIfJsonPath` don't require `--trust`, and that's correct:
trust decides whether repository code runs, and reading a file runs nothing.
Requiring trust wouldn't help either, since the step that wrote the file ran
with whatever credentials the workflow gave it. What protects the values is the
content rule: a plan file's attribute values are state, so they're emitted only
where a provenance marking traces them to the repository or a grant allows them,
whether `terraform-infrastructure` ran Terraform itself or read the file. The
same goes for `metadataPath`, `manifestJsonPath` and every pre-exported
snapshot.

### `command-output`

A command can be the right thing to run without everything it prints being the
right thing to publish. So `command-output`'s stdout is a field group, `stdout`
(kind `tool`), and needs a grant like any other. Until it's granted, the
projection shows the command and its exit status, with the limitation saying the
output wasn't granted. A granted stdout still passes through `text()`, and
existing definitions keep working, with a warning naming the grant, for one
release.

## Running applications

`dotnet-di`, `efcore-schema`, `spring-di`, `nestjs-di` and `django-schema` run
the application to learn what it composes. Reflecting over each framework's
configuration providers to mark outside values is brittle: custom providers
aren't enumerable, values are transformed before use, and some hosts never build
a configuration at all. So they get simpler defaults that don't depend on each
framework:

- **Build with the toolchain's homes; run with an empty one.** Building may need
  `HOME`, `NUGET_PACKAGES` or `GRADLE_USER_HOME`. Running the application
  doesn't: the helper process gets a fresh, empty `HOME`, `USERPROFILE` and
  `APPDATA`, unless an `application` group is granted. Each runtime is told in
  its own terms too, since not every one reads those variables: the Java helper
  starts with `-Duser.home` set to the empty directory, because the JVM takes
  `user.home` from the account rather than `HOME` on Linux. On Windows, .NET
  finds `APPDATA` through the shell's known folders, which no environment
  variable redirects, so the .NET helper also removes the user-secrets
  configuration source before the host builds. User secrets
  (`~/.microsoft/usersecrets`), cloud credential files, `.netrc` and package
  credentials are then absent, and `application` canaries on Linux, macOS and
  Windows show it. The environment stays the `Development` one these built-ins
  default to, since many applications register services only there.
- **Values a running application computed need verbatim provenance.** A default,
  SQL fragment, key or condition message the application produced is emitted
  only when it appears verbatim in the revision's tracked files within the
  extractor's scope, which shows it was written in the repository. Otherwise the
  field stays and its value reads `(not from the repository)`, with a
  limitation. A transformed value fails the check and is withheld, which fails
  closed.
- **Free text is selected away.** Spring's condition report keeps each
  condition's name and outcome, not its message. Exceptions become envelopes.

## The canary check

### What a test asserts

A canary test asserts the whole intended output, not only the absence of
secrets. For each scenario:

- **The permitted output.** The complete set of fields the built-in emits for
  the fixture, with a visible, permitted value (a **control**) that must appear,
  so a test that never read its fixture fails.
- **The withheld output.** No canary appears anywhere it mustn't.
- **The decision.** For built-ins with field groups: no request; a request for
  an undeclared group; a request without a grant; a narrow grant; a revoked
  grant. Known sensitive values stay withheld in every case, and identical
  inputs under the same grant give identical extractions.
- **The failure.** A deliberate failure gives the expected code and summary and
  no canary, and shows the fixture was exercised.

### Canaries

A canary is a fixed, distinctive string planted where a secret could be, such as
`pj-canary-environment-7f3a9c`. The SDKs' testing modules give each kind one,
and search for it as written, JSON-escaped, percent-encoded, base64 (standard
and URL-safe), as hex bytes (as `django-schema` serializes a binary default),
and as its SHA-256 in hex, whole and as any 12-character prefix. The encoding
search is a backstop: the field assertions above are the evidence.

Each scenario also plants:

- a **short** canary (`k9`), which must be withheld where it's a whole value;
- one with URL-special characters (`p@ss/w:rd#1`), inside a URL's user
  information;
- an Azure SAS signature (`?sv=…&sig=…`), an ADO.NET connection string
  (`Password=…;`), the same with a quoted value holding `;` and a doubled quote,
  an ODBC brace value (`PWD={…;}}…}`), a quoted command-line value with a space,
  and a DSN (`user:…@tcp(`);
- one that would end up in an item's ID if a built-in built IDs from raw values
  (a Git source URL with credentials, a keyed service's key), to show IDs are
  built from stripped values.

| Kind          | Planted                                                                                                                        |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `committed`   | In a fixture file, under a secret-sounding name, in a URL's user information, and in any object that holds secrets by type.    |
| `environment` | In a declared environment variable, under a secret-sounding name and inside a URL in an innocently named one (`DATABASE_URL`). |
| `tool`        | In a stub tool's stdout, in a field the extractor reads.                                                                       |
| `diagnostics` | On a stub tool's stderr and in its failure, in a run that succeeds and in one that fails.                                      |
| `state`       | In state or a live API's response: marked sensitive, unmarked, copied into an unmarked attribute, and set by a variable.       |
| `application` | Where the running application could read it: user secrets, a `.env` file, the environment. Native suites only.                 |

### Where it looks

The SDK test runs the built-in through the test context and checks the
extraction, warnings, failure report and error. The CLI's built-in suite runs
each canary fixture end to end and checks what each audience receives, by its
deterministic inputs rather than by reading pixels: the saved extraction, a
comparison of two canary revisions, the CI artifact directory and manifest, the
pull request comment's Markdown and change list, the job summary and
annotations, verification output and SARIF, the HTML export's embedded data, the
`--json` error document, the jobs API and MCP results. A rendered image is
covered by checking the comparison it was drawn from, plus a few representative
visual checks.

### Enforcement

Each `.built-ins/extractors/<name>.yaml` gains a `canaries` entry naming its
tests and the kinds they cover:

```yaml
canaries:
  test: packages/extractors/terraform-plan/tests/canaries.rs
  kinds: [committed, environment, tool, diagnostics, state]
```

`npm run check:built-ins` requires one for every built-in extractor, with
`committed`, every kind its field groups report as, and `tool` and `diagnostics`
for any built-in that runs a program. Built-ins without one are listed under
`canaries-pending`, a ratchet like `pending`: it only shrinks, each entry names
the phase that retires it, and a new built-in has canaries from the start.

A declared test isn't the same as a test that ran, so the check has two parts.
`check:built-ins` stays offline and fast: it checks declarations only, that each
built-in names its tests and kinds and that the tests exist. After a pull
request's suites finish, a CI job compares that commit's own test evidence with
the declarations and fails when a declared canary test didn't run or didn't
pass, so a new or renamed test counts from the pull request that adds it.
Separately, a scheduled job watches `main`'s recent runs and opens an issue when
a native suite stops running its canaries. Tests that need a toolchain
(`application`, real Terraform or `dotnet`) run in the native suites that pin
those toolchains; every built-in also has a stub-tool variant that runs
everywhere. The guide claims "every built-in is tested" only once
`canaries-pending` is empty.

### Custom extractors

A custom extractor is repository code, so nothing can force canaries on it.
`projections check` does an advisory check: after extracting, it looks for the
values of the declared environment variables with secret-sounding names, and the
user information of URLs in any declared variable, in the extraction and its
diagnostics, and reports a finding naming the variable, never the value. It's
limited to those values, and the guide says so. The `projections init` starters
(`extract.mjs`, `extract.py`, `extract.go`, `extract.swift`) gain a comment
pointing at the SDK's `Redaction`; `extract.go` moves to the Go SDK so its
failures get the boundary.

## Documentation

The security guide gains a "What extractions may contain" section after Layer 6
and rows in its responsibilities table. This is the text it ends up with; each
phase adds only the sentences and rows it makes true, so the guide never
promises a protection before it ships. Phase 1 adds diagnostics and the shared
rule for committed secrets; phase 2 committed credentials in dependencies;
phases 3 and 4 outside values; phase 5 requests and grants; phase 6 the testing
claim, once `canaries-pending` is empty, and the custom extractor check.

> ## What extractions may contain
>
> An extraction travels further than your repository: into CI artifacts, pull
> request comments, images, HTML exports and screenshots. So it contains only
> the values it needs to draw and compare.
>
> - **Built-ins copy fields they know are safe**, rather than copying everything
>   and masking what they recognize.
> - **Values from outside the repository are withheld**: state, the environment,
>   user secrets, cloud APIs and what a process prints, unless the tool shows
>   they were written in the repository or an operator grants a definition's
>   request for them. A definition can't grant itself, and a pull request that
>   widens what a projection shows isn't drawn in its comment.
> - **Secrets written in the repository are withheld** where a rule can tell:
>   under secret-sounding names (`password`, `client_secret`, `api_key`), in a
>   URL's credentials, in connection strings, and in objects that hold secrets
>   by type, such as a Kubernetes Secret. They read `(sensitive value)`. A
>   secret under a name that doesn't sound like one is shown as written.
> - **Failures say what failed, not what a tool printed.** CI artifacts and
>   comments carry a code, a summary and a location; the tool's own messages
>   stay in the job's log, redacted.
> - **Every built-in is tested** with canary values planted in its fixtures,
>   environment and tool output.
>
> | Surface              | Author and operator responsibility                                                                                                                                         |
> | -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
> | Grants               | Grant a request only where the projection's readers may see those values. Keep CI grants in a repository variable, not in the workflow file.                               |
> | Names of secrets     | If your secrets go by names or formats the shared rule doesn't recognize, extend it with a stage rather than relying on it.                                                |
> | Custom extractors    | Use the SDK's `Redaction` for any value that isn't a typed field, never print outside values, and test with the SDK's canaries. `projections check`'s finding is advisory. |
> | Declared environment | Declare only the variables an extractor needs. A declared `HOME` opens the credential files in it to the tools that read them.                                             |
> | Debugging output     | `--diagnostics full` puts tools' redacted messages in saved output. Use it locally, and don't publish what it writes.                                                      |
> | Artifacts and logs   | Artifacts and CI logs of a public repository are public. Set retention to what the extractions warrant.                                                                    |

Layer 1's "No `HOME`, tokens, or proxies are passed through unless declared"
stays true, and gains the note that several built-ins' default definitions
declare `HOME` for their toolchain. The
[extractor contract](../../contracts/extractors.md) changes with
[the boundary](#the-boundary).

## The audit

Every built-in extractor in `.built-ins/extractors/`, read from its code, and
then re-read by an independent reviewer, whose corrections are folded in. The
library a built-in composes is named where it differs. Severity:

- **High**: can emit outside values that may be live secrets, in its extraction
  or diagnostics, with no allowlist or marking that excludes them, in its
  default configuration.
- **Medium**: emits committed literals that commonly hold secrets (URLs with
  credentials, configuration literals, unrecognized configuration), with no
  handling or an ad hoc rule; or emits outside values only in an opt-in mode or
  with an environment the definition must declare.
- **Low**: emits committed literals that rarely hold secrets (column defaults,
  public API constants, source text of declarations it couldn't read), or is
  already handled but not by the shared rule.
- **None**: emits only names, types, paths, counts and versions.

### Across built-ins: High

| Finding                                  | Where                                                                                                                                                                                                                                                                                                               | Fix                                                                            |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| A tool's raw output becomes a diagnostic | `Failure::said()` puts a failed tool's last 3 KiB of stderr in the error; `serve` writes a failure report only for `fail`; the runner then picks a stderr line. Every built-in that runs a program inherits it, and the diagnostic reaches the manifest, the pull request comment, the job summary and annotations. | [The boundary](#the-boundary), phase 1                                         |
| The CLI's own surfaces carry raw stderr  | The `--json` error document (64 KiB), the viewer's jobs API (1 MiB), MCP's prepare results, and prepare-step failures, whose environment includes `HTTP_PROXY` and `HTTPS_PROXY`                                                                                                                                    | The same envelope and marks, phase 1                                           |
| Pull requests can publish a widened head | `compare@v0` draws, exports and comments a redefined or added projection's head extraction alone                                                                                                                                                                                                                    | [Publishing is capped by the base](#publishing-is-capped-by-the-base), phase 5 |

### High

| Built-in                                      | Values it can emit                                                                                               | From outside                                                                                                                                                                   | Current handling                                                        | Gap                                                                                                                                                                                                    | Fix                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `terraform-infrastructure` (`terraform-plan`) | Every attribute value of every planned resource, including unchanged ones                                        | Yes: `terraform plan` reads remote state and refreshes it; `planJsonPath`, read without trust, holds the same                                                                  | Terraform's sensitive markings, and unmarked copies of marked values    | Unmarked attributes (a Lambda function's environment variables, rendered user data) and values set from variables or data sources are copied as they are                                               | Emit an attribute's value only where it equals the `constant_value`, without `references`, that the plan's `configuration` gives it; list other attributes without values, keeping Terraform's actions as the change signal; `state-attributes` group for the rest; keep `mark_tree`; add the name and text rules                                                                                                                                                                                                                                                                                |
| `azure-what-if`                               | Resource properties, tags, SKU, location, IDs                                                                    | Yes: ARM returns each resource's live payload; `whatIfJsonPath`, read without trust, holds the same                                                                            | Its own name rule; template expressions read `(known after deployment)` | ARM marks nothing sensitive, so live values under innocent names are copied, including `{"name": …, "value": …}` settings (App Service `appSettings`, Container Apps `env`) and SAS signatures in URLs | In every change type, keep the property paths and what-if's change classification (`Create`, `Modify`, `Delete`, `NoChange`, `Ignore`, `NoEffect`) and emit a value only when it equals a literal in the compiled template or a committed parameters file (the run path compiles the template itself; a `whatIfJsonPath` needs `templateJsonPath` beside it), else only with `live-properties` granted. `delta` shows that a property changes, not where its value came from: `before` is live state, and a parameter can come from outside; `json()` for name/value pairs; SAS rule in `text()` |
| `efcore-schema`                               | Column `defaultValue`, `defaultValueSql`, computed SQL, comments, index filters, check SQL                       | Yes: it runs the app host or a design-time factory in `Development`, with `HOME` passed, so user secrets are readable                                                          | Failure text loses URL credentials only                                 | Model values computed from configuration are copied; exception text (ADO.NET `Password=…;` included) reaches diagnostics                                                                               | [Running applications](#running-applications): empty home, verbatim provenance for defaults and SQL; envelopes for failures                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `dotnet-di`                                   | Type names, lifetimes, factory names, keyed-service keys (in `data.key` and in item IDs)                         | Yes: same host, same environment                                                                                                                                               | A typed allowlist; failure text loses URL credentials only              | A keyed-service key is serialized from the runtime object, which can come from configuration, into IDs too; exception messages reach diagnostics                                                       | Empty home; keys pass verbatim provenance before the ID is built; envelopes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `spring-di` (`spring-beans`)                  | Bean names and types, qualifiers, condition report messages                                                      | Yes: it builds and starts the application context, with `HOME` passed                                                                                                          | None                                                                    | Condition messages are free text the running framework writes from its environment; startup failures (data sources, brokers, vaults) reach diagnostics with no redaction at all                        | Empty home; condition names and outcomes only; envelopes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `django-schema`                               | Column `default` and `dbDefault` as the imported model evaluates them, field options, `backend`, limitation text | Yes: it imports the settings module, which reads the environment or a `.env` file; a default can be `os.environ[...]` (callable defaults are serialized by name, never called) | None                                                                    | Evaluated defaults, constraint definitions and exception text (`type: message`) can hold environment values                                                                                            | Empty home; verbatim provenance for defaults and definitions; `backend` stays (a dotted module name); envelopes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |

### Medium

| Built-in                                        | Values it can emit                                                                                                       | Current handling                                                                                        | Gap                                                                                                                                                | Fix                                                                                         |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| `command-output`                                | The command's whole stdout                                                                                               | Size and control-character checks; trust required; an empty environment unless declared                 | Whatever the command prints is copied                                                                                                              | The `stdout` group and its grant; `text()` over stdout; environment marks                   |
| `nestjs-di`                                     | Modules, provider tokens (in IDs and labels), injection links                                                            | A typed allowlist; trust required; no environment by default; providers aren't instantiated (`preview`) | String tokens are copied into IDs; the application's errors reach diagnostics through its failure report                                           | Tokens checked against verbatim provenance before IDs are built; envelopes (TypeScript SDK) |
| `swift-package-dependencies`                    | Package URLs, requirements, pins                                                                                         | None; `dump-package` is opt-in and needs trust and a declared environment                               | Package URLs keep their credentials, from `Package.swift`, `Package.resolved`, `manifestJsonPath` or an evaluated manifest                         | `without_credentials` on every location                                                     |
| `cargo-dependencies`                            | Names, versions, `source` strings (in `data.source` and in item IDs)                                                     | None; its default definition passes `HOME` and `CARGO_HOME`                                             | Git sources keep their credentials, in IDs too; `cargo metadata` can report registries from the user's Cargo configuration, outside the repository | `without_credentials` on sources before IDs are built; registry names are typed fields      |
| `terraform-modules` (`terraform-configuration`) | Arguments as written, variable defaults, module `source`                                                                 | Public name rule, replaceable by a stage; sensitive variables' defaults withheld                        | A module `source` (`git::https://user:token@…`) and URLs in other arguments keep their credentials                                                 | `Redaction`, keeping the stage; text rule                                                   |
| `bundler-dependencies`                          | Versions, `source` remotes, Git options                                                                                  | None                                                                                                    | Remotes keep their credentials                                                                                                                     | `without_credentials`                                                                       |
| `composer-dependencies`                         | Requirements, versions, source and dist references                                                                       | None                                                                                                    | Source and dist URLs keep their credentials                                                                                                        | `without_credentials`                                                                       |
| `mix-dependencies`                              | Requirements, versions, Git URLs                                                                                         | Unreadable code-written options are left out                                                            | Git URLs keep their credentials                                                                                                                    | `without_credentials`                                                                       |
| `python-dependencies`                           | Specifiers, markers, locked sources (in `data.source` and, for a version with several sources, in IDs), skipped lines    | Index options (`--extra-index-url`) are dropped                                                         | A lockfile's source and a skipped `-e` or direct-URL requirement (`pkg @ https://user:token@…`) keep their credentials                             | `without_credentials` on sources before IDs are built; `text()` on skipped lines            |
| `workspace-dependencies`                        | Dependency specifiers as written (`data.version` and the relationship's label), registry origins, integrity fingerprints | Registries reduced to scheme and host; integrity hashes to a fingerprint                                | A specifier (`git+https://user:token@example.test/repo.git`) keeps its credentials                                                                 | `without_credentials` on specifiers                                                         |
| `github-agentic-workflows`                      | Recognized settings, secret names, and every unrecognized front matter value (`unrecognizedValues`)                      | Secret names, never values, for references                                                              | An unrecognized field's value is copied whole, whatever it holds                                                                                   | Allowlist: keep unrecognized field names; values through `json()`                           |

### Low

| Built-in                                 | Values it can emit                                                        | Current handling                                                                                                                                                 | Fix                                                                               |
| ---------------------------------------- | ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `aspire-app-model` (`aspire`)            | Resource names, images, commands, arguments, unresolved call text         | Reads source statically; parameter and connection string values are never read (`secret: true` only)                                                             | `value()` on arguments; `committed` canaries                                      |
| `tetragon-policies`                      | Policy selectors and values, unmodelled selector fields                   | Reads manifests, or `helm template`/`kustomize build` of committed charts and values files; a failed `helm` or `kustomize` run inherits the failure-text finding | `json()` on unmodelled fields; `tool` canaries for the rendered path              |
| `openrewrite-data-tables`                | Paths, types, method names, dependency coordinates from build output CSVs | Column allowlist                                                                                                                                                 | None beyond the canaries; the columns are typed                                   |
| `renderer-scenarios`                     | Scenario titles, descriptions and the synthetic extractions they hold     | None                                                                                                                                                             | `committed` canaries; the content is renderer test data an author wrote           |
| `django-migrations` (`django`)           | Field defaults and options from migrations, read statically               | None                                                                                                                                                             | `value()` on defaults under the field's name                                      |
| `ecto-schema` (`ecto`)                   | Defaults, options, unread and skipped statement text                      | None                                                                                                                                                             | `value()` on defaults; `text()` on unread text                                    |
| `go-orm-schema` (`go-orm`)               | Tag defaults and settings                                                 | Only recognized tag keys                                                                                                                                         | `value()` on defaults                                                             |
| `jpa-schema` (`jpa`)                     | Column definitions and defaults, enum values                              | Literal arguments only                                                                                                                                           | `value()` on defaults                                                             |
| `prisma-schema` (`prisma`)               | Defaults, enum values, native types                                       | The datasource `url` is never copied                                                                                                                             | `value()` on defaults                                                             |
| `rails-schema` (`active-record`)         | Defaults, check and index expressions, skipped declaration text           | None                                                                                                                                                             | `value()` on defaults; `text()` on skipped text                                   |
| `rails-routes` (`rails-routing`)         | Paths, constraints, defaults, unresolved declaration text                 | Labels capped at 80 characters                                                                                                                                   | `text()` on unresolved text                                                       |
| `phoenix-routes` (`phoenix-routing`)     | Paths, hosts, options, unresolved declaration text                        | Labels capped at 80 characters                                                                                                                                   | `text()` on unresolved text                                                       |
| `github-actions-jobs` (`github-actions`) | Triggers, runners, conditions, images, action references, matrix values   | Allowlist: no `env` values, secrets, `with:` inputs, credentials or `run:` text                                                                                  | URL rule on images; the model allowlist for others                                |
| `openapi-spec` (`openapi`)               | Defaults, enums, `const`, security scheme names, selected extensions      | Examples, descriptions and servers are left out                                                                                                                  | `json()` on extensions; `value()` on defaults                                     |
| `python-public-api` (`python-api`)       | Signatures, default arguments, constant values                            | Parses in isolated Python; imports nothing                                                                                                                       | `value()` on constants and defaults                                               |
| `typescript-public-api`                  | Signatures, constant initializers, defaults                               | Compiler analysis; runs no project code                                                                                                                          | `value()` on constants (TypeScript SDK)                                           |
| `go-public-api` (`sdk-go`)               | Signatures, constant values                                               | Type-checks; runs no project code                                                                                                                                | `Value()` on constants                                                            |
| `rust-public-api`                        | Signatures, constants, discriminants, attributes                          | None                                                                                                                                                             | `value()` on constants                                                            |
| `swift-public-api` (`swift-api`)         | Declarations, default arguments                                           | None                                                                                                                                                             | `value()` on defaults                                                             |
| `dotnet-public-api`                      | Signatures, attributes and their constant arguments                       | Failure text loses URL credentials                                                                                                                               | `value()` on attribute arguments                                                  |
| `effect-di`                              | Tags, layers, unresolved expression text                                  | Static analysis                                                                                                                                                  | `text()` on unresolved text                                                       |
| `scip-file-references`                   | Paths, symbols, positions, the indexer's name and version                 | Only references to definitions in the repository; a failed indexer inherits the failure-text finding                                                             | None beyond the canaries                                                          |
| `go-dependencies`                        | Module paths, versions, `replace` targets                                 | None, and `go.mod`'s grammar doesn't allow credentials in a module path or a `replace` target                                                                    | `without_credentials` anyway, since it costs nothing                              |
| `nuget-dependencies`                     | Package identities, versions, frameworks                                  | Restore failures are summarized; URL credentials stripped; its default definition passes `HOME`, so restore reads the user's NuGet credentials                   | Versions resolved from a feed are typed fields; restore failures become envelopes |
| `xcode-modules`                          | Module names, SDKs, imports, package pins                                 | Only selected build settings                                                                                                                                     | URL rule on pins                                                                  |

### None

`repository-map` emits paths, sizes and counts, and `code-statistics` counts by
language. `go-request-flows` (`sdk-go`) keeps only a URL constant's host
(`net/url`'s `Hostname()`), which drops credentials, so its first-revision
Medium row was wrong.

`workspace-dependencies` is the model for registries, though its specifiers are
a Medium row above: a registry is reduced to its scheme and host, an integrity
hash to its algorithm and a fingerprint, and registry configuration is read for
its registries, never its credentials.

### Corrections from the second reading

- `spring-di`'s default stages don't emit annotation attributes; only custom
  stages can read them, as convention facts. Its row now lists qualifiers.
- `python-dependencies` drops index options, so `--extra-index-url` never
  reached `metadata.skipped`; `-e` and direct-URL requirements do.
- `go-request-flows` was a false positive, above.
- Three rows moved from High to Medium, because outside values reach them only
  in an opt-in mode or with an environment the definition must declare:
  `command-output`, `nestjs-di` and `swift-package-dependencies`.
  `go-dependencies` moved to Low. The failure-text finding moved to High.
- IDs: `dotnet-di`, `nestjs-di`, `cargo-dependencies` and `python-dependencies`
  build item IDs from values the audit lists, so their fixes strip or check
  values before building IDs.

## Kubernetes resources (#1157)

[#1157](https://github.com/githubnext/projections/pull/1157) reads committed
manifests only, so its values are all repository values, and it already does the
most important thing right: a Secret's `data` and `stringData` show their keys,
never their values, and the `last-applied-configuration` annotation, which
repeats the whole object, is dropped. That's an allowlist by type, the policy's
preferred form. It also reads `{name, value}` pairs by their `name`, which the
shared `json()` adopts.

**Now, before it merges:**

1. Make the rule replaceable by a stage. `sensitive_name` is private and
   `values()` calls it directly, so a team can't add "our `*_dsn` variables hold
   passwords" without forking, which the rule for built-ins forbids. Keep it on
   the state the stages share, as `terraform-configuration`'s `Database::secret`
   does, so the switch to `Redaction` later is internal.
2. Keep `SENSITIVE` reading `(sensitive value)`, as it does.
3. Grow the existing test (`no_secret_in_a_manifest_is_in_its_extraction`) into
   a canary test: plant values in a container's `args` after `--token`, in an
   annotation, in a URL in a ConfigMap and in `renderedManifestsPath`, and
   assert none is in the extraction, its limitations, its skipped list or a
   comparison of two revisions. Add a control value under an innocent name that
   must appear, and assert the fields the fixture's objects should produce.
4. Don't widen the name, URL or setting rules further in this pull request.
   Their differences from `terraform-configuration`'s list are resolved once, in
   [the name rule](#the-name-rule).

**Later, from the shared utility:** the name rule, URL and setting patterns and
`refers` move into `Redaction` (its `reference` is `refers`, generalized), and
the built-in's own copies go. Its digest of long and multi-line texts stays: it
digests text the rules didn't withhold, so it reveals nothing the extraction
couldn't have shown, and keeps a multi-line configuration file out of the
extraction. If Helm or Kustomize rendering comes later, behind `--trust`, the
rendered output is repository values only as long as it's rendered from
committed charts and values files, and it gets `tool` and `diagnostics`
canaries.

## The runtime helpers' convention facts

Giving `django-schema` and `efcore-schema` public parts, as planned, moves their
helpers to writing **convention facts** (a model's bases, its `Meta` options, a
property's value converter) for stages to draw from. The helpers run the
application, so any value they read could come from configuration: a class
attribute set from settings, a field option such as `key_id=settings.KMS_KEY`,
an annotation's value. Under rule 1 the facts are an allowlist of structure:
names and types, never values.

| Helper  | Allowed                                                                                                                                                                                                                                                                                      | Not emitted                                                           |
| ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| Django  | Model class and its bases, the names of plain class attributes, the names of the `Meta` options the class declared, manager names and classes, field class and its bases, a field's deconstructed path and the names of its options                                                          | Attribute values, `Meta` option values, deconstructed argument values |
| EF Core | Entity type and its names, bases, interfaces and attributes (whose arguments C# requires to be compile-time constants), base entity, discriminator property, ownership, whether a query filter exists, each property's name, type, shadow flag, converter and provider type, annotation keys | Annotation values, discriminator values, query filter expression text |

In code, the allowlist is the fact types themselves: each helper builds its
facts from named fields only. The values the built-ins already draw (column
defaults and SQL) are covered by [running applications](#running-applications).

## Migration

Fast, deterministic fixes to what is published come first; exceptions come last,
once the defaults they relax exist and are tested.

- **Phase 1: diagnostics and the Rust utility.** `redaction` in the Rust SDK and
  the shared cases file; `Context::redaction()` with the environment's marks;
  [the boundary](#the-boundary): every error a failure report, no tool text in
  envelopes, the runner no longer promoting stderr lines, `text()` over the log,
  and the CLI's `--json`, jobs API, MCP and prepare-step surfaces;
  `--diagnostics full`. `terraform-plan`, `terraform-configuration`,
  `azure-what-if` and `dotnet-support` switch to the shared rules. The canary
  helpers and the first tests (the boundary's), with `canaries` and
  `canaries-pending` in `.built-ins/`. Its first change, shared diagnostics
  without tools' text, is done; what's left of it is listed under
  [phase 1's follow-ups](#phase-1-decisions-and-follow-ups).
- **Phase 2: committed credentials.** `without_credentials` in every Medium
  dependency row, before IDs are built; `github-agentic-workflows`' unrecognized
  values. Each lands with its built-in's canaries.
- **Phase 3: state.** `terraform-infrastructure`'s `constant_value` rule and
  `azure-what-if`'s change-type rules, both for files and for runs, with `state`
  canaries and the tools' change signals kept beside withheld values.
- **Phase 4: running applications.** Empty homes, verbatim provenance, Spring's
  condition allowlist and envelopes for exceptions in the .NET, Java, Python and
  Node helpers; the TypeScript SDK's utility, which `nestjs-di` needs.
- **Phase 5: requests and grants.** Field groups in descriptors, `disclose`,
  `--allow-disclose` and the Action's `allow-disclose`, the provenance and
  manifest records, the consumers' cap, the cache rule and the export label;
  `command-output`'s `stdout` group.
- **Phase 6: the rest.** The Go and Python SDKs, the Low rows, the custom
  extractor check and the starters, until `canaries-pending` is empty.

Each phase is a series of pull requests, and the guide gains what each makes
true. An extraction records the policy version it was made under, which is part
of its cache key, so reuse never crosses a change of policy. A built-in's
digests change each time its output does, which may be more than once across the
phases; already-published artifacts aren't rewritten.

## Bugs tracked separately

Code that is wrong today, whatever this proposal decides, is fixed in its own
pull requests rather than here:

- URL credentials in dependency sources and specifiers (the Medium dependency
  rows, and `terraform-modules`' URLs):
  [#1188](https://github.com/githubnext/projections/pull/1188), which adds
  `redaction::without_credentials` to the Rust SDK, the first piece of the
  shared utility.

The failure-text finding is a bug today too, but its fix is this proposal's
diagnostics envelope, a product decision about what CI shows, so it lands as
phase 1 once the envelope is agreed rather than as a separate fix.

## Phase 1: decisions and follow-ups

Phase 1 is implemented, held for review until the 0.7.0 release is out. Its
decisions, which the owner accepted:

- Raw stderr stays out of shared output. An extractor that writes no failure
  report is said by how it exited, with a pointer to the run's log, linked to
  the run's attempt in GitHub Actions. The extractor contract tells custom
  extractor authors to report a failure with `fail` and a summary of their own
  when they want its reason shown.
- The diagnostic code stays `RUNNER_ERROR`, and no schema changes.
- `spring-di`'s helper diagnosis is the failure's first error as a whole, so its
  remedy is in the log rather than the shared summary, until the helper
  separates the two.

Follow-ups, each its own change:

- `spring-di`: the Java helper writes its own remedy (which service, which input
  to set) apart from the application's exception text, so the remedy can be the
  shared summary again.
- Warnings: an extractor's warnings are recorded among a saved extraction's
  limitations as written. They carry tools' messages too, so they need the same
  envelope, with message-only warnings an extractor wrote itself kept.
- The CLI's own surfaces: the `--json` error document's `stderr`, the viewer's
  jobs API `outputs`, MCP results and prepare-step failures still carry raw
  output.
- The other SDKs: the Go SDK's `Main` and the TypeScript and Python SDKs write a
  failure report only for `fail`, so their extractors' other errors are said by
  how they exited until they report every error as the Rust SDK does.
- `--diagnostics full`, to put tools' redacted messages in saved output for
  local debugging.

## Alternatives considered

- **Mask everything with a name rule and stop there.** Cheap, but a rule only
  catches names it knows. It's the backstop here, not the design.
- **Scan extractions in the runner** for things that look like secrets (entropy,
  known token formats). It would catch some committed secrets under innocent
  names, but it's a heuristic about values that flags hashes and IDs, and it
  can't know what a tool marked. The boundary applies exact marks only.
- **Never run applications.** It would close the runtime rows at once and lose
  the built-ins that exist because static reading can't answer the question
  (what the container actually registers, what the model actually maps).
- **Let the definition opt in.** The first revision did. A definition is part of
  the revision under review, and a pull request's CI job extracts with its own
  definitions, so it could grant itself. The request stays in the definition;
  the grant moved to the operator.
- **Require `--trust` for `planJsonPath` and `whatIfJsonPath`.** Trust decides
  whether repository code runs; reading a file runs nothing, and the step that
  wrote the file isn't governed by Projections' trust. The content rule covers
  both paths instead.
- **Reflect over each framework's configuration to mark outside values.** Custom
  providers aren't enumerable and values are transformed before use. An empty
  home and verbatim provenance fail closed instead.
- **A per-extractor input for the request.** One field means one place to look,
  one check and one manifest record, and the same mechanism for custom
  extractors.

## Open questions

- Should hosted views withhold projections with an effective grant from readers
  without push access, rather than only labeling them?
- Verbatim provenance searches the extractor's scope for each runtime value.
  Large monorepos may need an index; the first implementation measures it on the
  largest fixture before choosing.
- Should `committed` canaries extend to a renderer's own text, such as tooltip
  copy built from several fields? Renderers only see the extraction, so this
  proposal checks the extraction and the surfaces built from it.

## Review responses

Two reviews of the first revision: one of the policy (P), and one that re-read
the audit in the code (C).

| Point                                                                                   | From | Decision                                                                                                                                                                                                                                   |
| --------------------------------------------------------------------------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A definition must not be able to grant itself outside values                            | P, C | Adopted: [the request and the grant](#requesting-and-granting-outside-values) are separate, and the grant comes from outside the revision                                                                                                  |
| `compare@v0` draws a redefined or added projection's head alone                         | C    | Confirmed in `pull-request/render.mjs`. Adopted: [publishing is capped by the base](#publishing-is-capped-by-the-base)                                                                                                                     |
| `planJsonPath` and `whatIfJsonPath` don't require trust                                 | C    | Confirmed. Not adopted as a trust change; [explained](#files-an-earlier-step-wrote), and closed by the content rule                                                                                                                        |
| Give the rules a precedence                                                             | P    | Adopted: [the order of the rules](#the-order-of-the-rules)                                                                                                                                                                                 |
| Withheld values must not look equal in comparisons                                      | P    | Adopted: [withheld values in comparisons](#withheld-values-in-comparisons)                                                                                                                                                                 |
| Grants should name fields, not categories                                               | P    | Adopted: field groups, each reporting a kind                                                                                                                                                                                               |
| A minimal diagnostic contract now, not behind an exception                              | P, C | Adopted: [diagnostics](#diagnostics), phase 1                                                                                                                                                                                              |
| `serve` doesn't always write a failure report                                           | C    | Confirmed in `sdk/src/entry.rs`. The first revision's claim was wrong; the boundary now makes it so                                                                                                                                        |
| More surfaces carry raw stderr or extraction values                                     | C    | Adopted: [the surfaces table](#where-extractions-and-diagnostics-go), the boundary, and the canary check's list                                                                                                                            |
| Terraform's `configuration` includes references, not only literals                      | C    | Adopted: only a planned value equal to a `constant_value` without `references` counts                                                                                                                                                      |
| What-if's `delta` is empty for `Create` and `NoChange`                                  | C    | Adopted, and tightened after the second Copilot review: every change type keeps paths and change classifications, and values need a template or parameters-file literal or a grant                                                         |
| Framework reflection for .NET, Spring and Django is brittle                             | C    | Adopted: [running applications](#running-applications) uses an empty home, verbatim provenance and selection instead                                                                                                                       |
| A stage could drop marks by replacing `Redaction`; no value-pattern hook                | C    | Adopted: shared `Marks` read by the boundary; `with_text`                                                                                                                                                                                  |
| Name rules must not override marks or credentials                                       | P    | Adopted: `Some(false)` answers only the name heuristic                                                                                                                                                                                     |
| Borrowed results' lifetimes                                                             | P    | Adopted: tied to the input                                                                                                                                                                                                                 |
| "Wherever it appears" contradicts the short-mark rule                                   | P    | Adopted: the exception is stated, and a short canary tests it                                                                                                                                                                              |
| Secrets in IDs; replacing them could merge IDs                                          | C    | Adopted: IDs built from stripped values; a mark in an ID fails the extraction                                                                                                                                                              |
| `command-output`'s implicit consent contradicts explicit opt-in                         | P    | Adopted: `stdout` is a field group needing a grant                                                                                                                                                                                         |
| Assert permitted output and decisions, not only absence                                 | P    | Adopted: [what a test asserts](#what-a-test-asserts)                                                                                                                                                                                       |
| Prove tests ran; keep the scanner modest                                                | P    | Adopted: recorded results; the encoding search is a backstop                                                                                                                                                                               |
| More canaries: short, special characters, SAS, ADO.NET, DSN, ID-bearing                 | C    | Adopted                                                                                                                                                                                                                                    |
| `projections check` misses `DATABASE_URL`                                               | C    | Adopted: URL credentials of every declared variable                                                                                                                                                                                        |
| The guide must not promise unshipped protections                                        | P    | Adopted: it grows phase by phase                                                                                                                                                                                                           |
| Version policy changes and their effect on reuse                                        | P    | Adopted: [caching and reuse](#caching-and-reuse) and the migration's last paragraph                                                                                                                                                        |
| Don't cache disclosed extractions; label exports                                        | C    | Adopted                                                                                                                                                                                                                                    |
| Phase order: failure text first, credentials next, `nestjs-di` after the TypeScript SDK | P, C | Adopted: [migration](#migration)                                                                                                                                                                                                           |
| Four-language parity early is over-engineered                                           | P, C | Adopted: Rust first, then by need; parity is behavioral, by shared cases                                                                                                                                                                   |
| Default `HOME` grants open credential stores                                            | C    | Adopted: empty home for running applications; the guide notes the defaults                                                                                                                                                                 |
| Starters don't mention redaction; `extract.go` bypasses the Go SDK                      | C    | Adopted: phase 6                                                                                                                                                                                                                           |
| Reconcile the two name lists exactly                                                    | C    | Adopted: [the name rule](#the-name-rule)                                                                                                                                                                                                   |
| Credential grammar: query tokens, connection strings, DSNs, delimiters                  | C    | Adopted: [the text grammar](#the-text-grammar)                                                                                                                                                                                             |
| Severity changes                                                                        | C    | Adopted where the code shows a default-off path or a false positive: [corrections](#corrections-from-the-second-reading)                                                                                                                   |
| Upgrade `cargo-dependencies` to between Medium and High                                 | C    | Kept Medium: Cargo keeps registry tokens in its credentials file, which `cargo metadata` doesn't print; a URL with credentials in the user's Cargo configuration is possible but unusual, and the same `without_credentials` fix covers it |
| No implementation finding should be dropped on a design review alone                    | P    | Agreed: every severity change above rests on the code reading, not the policy review                                                                                                                                                       |
| Don't make a hosted deployment a prerequisite                                           | P    | Adopted: the manifest records grants; consumers apply the cap                                                                                                                                                                              |
| Distinguish executing, selecting and publishing                                         | P    | Adopted: trust governs execution, selection is each built-in's, grants and the consumers' cap govern publication                                                                                                                           |

A balanced Copilot review of the second revision then raised six more, all
adopted: quoted and brace-delimited credential values are consumed whole
([the text grammar](#the-text-grammar)); the publication cap compares each
grant's scope, not only its name; the Java helper sets `user.home`, and the .NET
helper removes the user-secrets source on Windows; canary execution is checked
against the pull request's own CI evidence, with `check:built-ins` kept offline;
a Terraform value must equal its configured literal; and what-if values need a
template or parameters-file literal in every change type.
