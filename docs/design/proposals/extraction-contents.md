# Proposal: what extractions may contain

Status: **proposed**. The five rules under [the policy](#the-policy) are agreed;
this proposal designs the details: the shared redaction utility, the opt-in for
values from outside the repository, the canary check, the documentation and the
migration. It also audits every built-in extractor against the policy.

An extraction copies values from a repository, and sometimes from the tools an
extractor runs, into JSON. That JSON then travels further than the repository
does: into CI artifacts, pull request comment images, viewers, HTML exports and
screenshots that get pasted into chats. A password or token that reaches an
extraction is copied to every one of them.

## The problem

[The security architecture](../../guides/security.md) covers what attacker code
can do: trust, sandboxed comparators and renderers, verified artifacts. It says
nothing about what an extraction may contain. Each extractor decides for itself,
and five different rules have grown up:

| Rule                      | Where                                                                                                                                                                                                                                           |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tool-marked sensitivity   | `terraform-plan` (`src/sensitive.rs`) replaces values Terraform marks sensitive, and any other string that contains one, because sensitivity is lost when a value is copied through some attributes.                                            |
| Allowlist                 | `github-actions-jobs` copies no `env` values, secrets, `with:` inputs or shell commands. `workspace-dependencies` keeps only the scheme and host of a registry URL, and a fingerprint instead of the integrity hash.                            |
| Name heuristic            | `terraform-configuration` (`sensitive_name`, public and replaceable by a pass) and `azure-what-if` (its own private `sensitive_name`, with a different list of exceptions) replace values under secret-sounding names with `(sensitive value)`. |
| URL credentials           | `dotnet-support` strips the user information from URLs in a failed tool's output (`without_credentials`).                                                                                                                                       |
| The user's responsibility | `command-output` documents "never print secrets".                                                                                                                                                                                               |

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
  refreshes it from the cloud.
- `azure-what-if` calls Azure Resource Manager (ARM), which returns the live
  state of each resource.
- `dotnet-di` and `efcore-schema` start the application's host in the
  `Development` environment, where its user secrets are readable.
- `django-schema` imports the project's settings module, which usually reads
  `SECRET_KEY` and database settings from the environment.
- `spring-di` and `nestjs-di` start the application.
- `command-output` copies a command's output.

These values can reach the extraction directly (a column default the running
model computed), or indirectly: a tool's failure text is copied into the
extraction's diagnostics, and diagnostics are saved in the CI artifact's
manifest ([saved documents](../../contracts/saved-documents.md#ci-artifacts)).

## The policy

1. **An extraction contains only the values it needs to draw and compare.**
   Allowlists, which copy only fields known to be safe, are preferred to masking
   or filtering, which copy everything they don't recognize.
2. **Values from outside the repository are never emitted unless the tool marks
   them safe or the definition opts in explicitly.** Outside means state, the
   environment, user secrets, cloud APIs and process output.
3. **One shared, composable redaction utility** in the SDKs holds the name rule,
   URL credential stripping, the placeholder and the values a tool marks
   sensitive. Built-ins and custom extractors share it, and a team extends it
   with a pass, as for every built-in
   ([decomposable built-ins](../decomposable-built-ins.md)). Masking is the
   fallback where an allowlist isn't feasible.
4. **It's enforced.** Each built-in's tests seed canary values (a committed
   literal, an environment variable, a tool's output, a state value, as they
   apply) and fail if a canary appears anywhere in the extraction, its
   diagnostics or its error text.
5. **It's documented** in a "What extractions may contain" section of the
   security guide, with author and operator responsibilities.

### Terms

- **Repository values** are read from the revision's files: source, manifests,
  lockfiles, committed plans and build outputs the definition declares.
- **Outside values** are anything else: values a tool or a running application
  reads from state, the environment, user secrets, a credential store, a cloud
  API or the network, and free text a process prints.
- **A tool marks a value** when its own model classifies it. Markings come in
  two directions, and only one of them clears a value:
  - A **sensitivity marking** says a value is secret: Terraform's `sensitive`
    and `*_sensitive` trees, .NET's configuration provider for each key,
    Spring's property source for each property. It withholds what it marks, and
    says nothing about the rest: an unmarked outside value is still
    unclassified. Terraform's providers leave a Lambda function's environment
    variables unmarked, for one.
  - A **provenance marking** says where a value came from, and a value the tool
    traces to the repository is a repository value: Terraform's `configuration`
    block names the attributes the configuration sets, and what-if's `delta`
    names the properties a deployment sets.

  An outside value that neither traces to the repository nor is a typed field is
  unclassified, and rule 2 withholds it unless the definition discloses it. A
  tool with no model at all (a process's output) marks nothing.

- **A typed field** is one whose meaning the tool documents and that can't hold
  a secret by construction: a package version, a resource type, a CLR type name.
  Copying typed fields is an allowlist, so a resolved version from a registry is
  fine to emit.

A committed secret is still a leak when it is copied. The repository already
exposes it, but an extraction copies it somewhere with different readers and a
longer life. So committed literals under secret-sounding names, in URL
credentials and in objects that hold secrets by type (a Kubernetes Secret) are
withheld too. A committed secret under an innocent name is shown: no rule can
tell it from any other string, and the [documentation](#documentation) says so.

## The shared utility

### Rust

A `redaction` module in `projections-extractor-sdk`, public like the rest of the
crate:

```rust
/// What a withheld value reads.
pub const SENSITIVE: &str = "(sensitive value)";

/// Whether a name says what it holds is a secret: `Some(true)` it does, `Some(false)` it doesn't (`token_bucket_size`),
/// `None` when this rule has no opinion and the next one decides.
pub type NameRule = dyn Fn(&str) -> Option<bool>;

/// The rule for withholding values. Cheap to clone; a pass replaces it with an extended clone.
#[derive(Clone)]
pub struct Redaction { /* name rules, marked values */ }

impl Redaction {
    /// The shared rule: `sensitive_name`, URL credentials and no marked values.
    pub fn new() -> Self;
    /// This rule with `rule` asked first about every name.
    pub fn with_names(self, rule: impl Fn(&str) -> Option<bool> + 'static) -> Self;
    /// Marks `value` sensitive: it is withheld wherever it appears, whole or inside a longer text.
    pub fn mark(&mut self, value: &str);
    /// Marks the scalars of `value` that a parallel tree of booleans (Terraform's `*_sensitive`) marks.
    pub fn mark_tree(&mut self, value: &Value, sensitive: &Value);
    /// Whether `name` holds a secret, by the name rules.
    pub fn sensitive_name(&self, name: &str) -> bool;
    /// A literal written under `name`: `SENSITIVE` when the name says it holds a secret or it contains a marked value,
    /// else the literal with URL credentials removed. A reference (`$(DB_PASSWORD)`, `${{ secrets.TOKEN }}`) is kept.
    pub fn value(&self, name: &str, value: &str) -> Cow<'_, str>;
    /// Free text, such as a command line or a tool's message: URL credentials, settings with secret-sounding names
    /// (`--token=…`, `--token …`, `PASSWORD=…`, `Password=…;`) and marked values are replaced.
    pub fn text(&self, text: &str) -> Cow<'_, str>;
    /// A JSON value, each string by the key it is under (an array's items by the array's).
    pub fn json(&self, name: &str, value: &Value) -> Value;
}

/// The default name rule, public so a rule can wrap it: `password`, `secret`, `token`, `credential`, `connectionstring`,
/// `apikey`, `privatekey` and the like, but not names that only identify or describe one (`secret_name`, `token_url`,
/// `kms_key_id`).
pub fn sensitive_name(name: &str) -> bool;
/// `url` without its user information.
pub fn without_credentials(url: &str) -> Cow<'_, str>;
/// Whether a text only refers to a value held elsewhere (`$(NAME)`, `${NAME}`, `${{ secrets.NAME }}`).
pub fn reference(text: &str) -> bool;
```

The default name list merges the existing ones, so `terraform-configuration`'s
and `azure-what-if`'s goldens change only where their lists differ today. Those
differences are listed in the change that merges them.

Marked values follow `terraform-plan`'s existing rule: a short value (under six
characters) is withheld only where it is the whole string, and a longer one
wherever it appears, so a marked `1` never blanks every port.

### The context

`Context::redaction()` returns the run's `Redaction`, already marked with the
**environment's secrets**: the value of each environment variable the runner
passed whose name `sensitive_name` matches (`GITHUB_TOKEN`, `DB_PASSWORD`), and
the user information of any URL in one (`DATABASE_URL`). Variables that only
name places (`PATH`, `HOME`, `JAVA_HOME`, `TF_DATA_DIR`) aren't secret and
aren't marked. Since the runner passes only the variables a definition declares,
that's a short list.

### The boundary

Everything an extractor process writes passes one boundary in the SDK's `main`
and `serve`, so no built-in has to remember, and it uses every mark the run
learned by the time it writes, not only those known when the text was made:

- **The extraction.** Every marked value in the finished extraction is replaced:
  a last line for values that got through a field nobody thought of. It applies
  marks only, never the name rule, because which keys are names is the
  built-in's to say.
- **The failure report and the error.** These are what a runner turns into the
  diagnostics a CI artifact's manifest keeps, so they hold only what the
  extractor wrote itself (`fail`, `warn`, `Failed`) and structured fields it
  parsed from a tool's output (a file, a line, an error code, one compiler
  message), each through `text()`. A tool's raw text isn't one of them:
  `Failure::said()`, which copies up to 3 KiB of a failed tool's stderr into the
  error today, stops being part of the error unless the definition discloses
  `diagnostics`. An unlabeled credential can match no mark and no pattern, so
  masking alone can't clear free text a process printed.
- **Stderr.** The diagnostics buffer (`Context::diagnose`, which `run` fills
  with every tool's stderr and `serve` writes out) still carries the raw text,
  because the run's log is where someone debugging a failure reads it. It passes
  through `text()` with all marks on the way out. The log stays on the machine
  or in the CI job's log, where GitHub Actions also masks the job's registered
  secrets, and never goes into an artifact: the runner takes an artifact's
  diagnostics from the failure report, which an SDK extractor always writes.

Outside values a definition [discloses](#opting-in) aren't marked, and their
kinds' text isn't withheld.

### Extending it with a pass

Each built-in keeps its `Redaction` in the state its passes share
(`terraform-configuration`'s `Database`, a schema's `Schema`), where
`terraform-configuration` has `Database::secret` today. A team's pass before the
reading pass replaces it with an extended clone:

```rust
use projections_extractor_sdk::redaction::sensitive_name;
use projections_extractor_terraform_configuration::{PASS_CONFIGURATION, Pass, defaults};

fn main() -> std::process::ExitCode {
    // At Example Freight, `*_dsn` holds a password and `token_bucket_*` sizes a rate limiter.
    let house = Pass::new("house secrets", |database| {
        database.redaction = database.redaction.clone().with_names(|name| {
            if name.ends_with("_dsn") {
                Some(true)
            } else if name.starts_with("token_bucket_") {
                Some(false)
            } else {
                None
            }
        });
        Ok(())
    });
    projections_extractor_terraform_configuration::main(defaults().before(PASS_CONFIGURATION, [house]))
}
```

A pass can also mark values it knows are secret (a vault reference it resolved
for drawing, say) with `mark`. It can't unmark the environment's or a tool's
marks: those are withheld unless the definition discloses them.

`Database::secret` stays as a deprecated alias for one release: a rule set there
is wrapped into the `Redaction` as a name rule.

### TypeScript, Python and Go

The same names in each SDK, added to the
[concept table](../../contracts/extractors.md) so `extractor-sdks.test.mjs`
requires them:

| Concept         | TypeScript             | Python                  | Rust                             | Go                   |
| --------------- | ---------------------- | ----------------------- | -------------------------------- | -------------------- |
| The placeholder | `SENSITIVE`            | `SENSITIVE`             | `redaction::SENSITIVE`           | `Sensitive`          |
| The rule        | `Redaction`            | `Redaction`             | `redaction::Redaction`           | `Redaction`          |
| The run's rule  | `Request.redaction`    | `Request.redaction`     | `Context::redaction`             | `Request.Redaction`  |
| The name rule   | `sensitiveName()`      | `sensitive_name()`      | `redaction::sensitive_name`      | `SensitiveName`      |
| URL credentials | `withoutCredentials()` | `without_credentials()` | `redaction::without_credentials` | `WithoutCredentials` |

TypeScript comes first after Rust, for `nestjs-di`, `effect-di` and
`typescript-public-api`; Go for `go-public-api` and `go-request-flows`; Python
for custom extractors. A shared file of cases,
`packages/schemas/fixtures/redaction.json` (names, literals, texts, URLs and
marks, each with its expected output), is run by every SDK's tests, the way
`extractor-helpers.json` is today, so the four can't drift.

Helpers in other languages (the .NET, Java, Python and Node helpers that run an
application) don't redact. They report marks, and the Rust side applies them:
see [the audit](#the-audit) for which marks each reports.

## Opting in

A definition opts in to outside values with `disclose`, which names each kind of
outside value it wants and why:

```json
{
  "id": "staging-infrastructure",
  "extractor": "terraform-infrastructure",
  "inputs": {"directory": "infra/staging"},
  "disclose": {
    "state": "Staging uses throwaway credentials, and reviewers need to see the endpoints the plan changes."
  }
}
```

- **Kinds are one shared vocabulary**, the same names the [canaries](#canaries)
  use:

  | Kind          | Covers                                                                                                               |
  | ------------- | -------------------------------------------------------------------------------------------------------------------- |
  | `environment` | The values of the environment variables the runner passes.                                                           |
  | `tool`        | What a process prints on stdout as its result.                                                                       |
  | `diagnostics` | What a process prints on stderr or in a failure, copied into the extraction's failure report.                        |
  | `state`       | State and live APIs: Terraform state and refresh, ARM's live resources, a registry's or a cloud's answers.           |
  | `application` | What a running application reads: its configuration providers, user secrets, settings computed from the environment. |

  A built-in's descriptor lists the kinds it can emit, each with a sentence
  saying what that means for it (`terraform-infrastructure`: `state`,
  `diagnostics`; `azure-what-if`: `state`, `diagnostics`; `efcore-schema`:
  `application`, `diagnostics`). `projections extractor view <id>` lists them. A
  built-in that emits no outside values declares none, and a `disclose` for it,
  or for a kind it doesn't declare, is an invalid definition. A custom extractor
  reads any kind from `Context::discloses(kind)`, since the CLI can't know what
  it emits.

- **The reason is required** and non-empty. `projections check` prints each
  disclosure, and the CI artifact manifest records the projection's disclosed
  kinds, so a hosted view can say "this projection shows values from outside the
  repository: state".
- **It's part of the definition digest**, because it changes what an extraction
  contains.
- **It's reviewed like any definition change.** A comparison uses the base
  revision's definition by default, so a pull request that adds a disclosure
  doesn't change how its own changes are drawn. Its own CI job does extract with
  it, as it does with any head definition; that job only discloses with trust
  for built-ins that run tools, and outside values only come from those.

Per-extractor inputs were the alternative (`inputs.showState`). One field means
one place to look, one check, one line in the manifest, and the same switch for
custom extractors.

`command-output` is the one built-in whose subject is outside values by
definition: the command's output is what the definition asks for. Naming the
command is the opt-in for its stdout (`tool`), not for anything else. Its output
still passes through `text()`, so the environment's secrets and URL credentials
are withheld unless the definition also discloses `environment`.

## The canary check

### Canaries

A canary is a fixed, distinctive string a test plants where a secret could be,
such as `pj-canary-environment-7f3a9c`. A check fails if it finds one where it
mustn't be. The SDKs' testing modules
(`projections_extractor_sdk::testing::canaries`, and the equivalents in the
TypeScript and Go testing entries) give each kind a canary and look for each in
every encoding an extractor could plausibly produce: as written, JSON-escaped,
percent-encoded, base64 (standard and URL-safe), hex of its bytes (as
`django-schema` serializes a binary default), and its SHA-256 in hex, whole and
as any 12-character prefix, since an unsalted digest of a short secret can be
reversed by guessing.

The kinds are `committed` plus the [disclosure kinds](#opting-in), so a
built-in's canaries and its declared kinds use the same names:

| Kind          | Planted                                                                                                                      |
| ------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `committed`   | In a fixture file, under a secret-sounding name, in a URL's user information, and in any object that holds secrets by type.  |
| `environment` | In a declared environment variable with a secret-sounding name, through the test context's environment.                      |
| `tool`        | In a stub tool's stdout, in a field the extractor reads.                                                                     |
| `diagnostics` | On a stub tool's stderr, in a run that succeeds and in one that fails.                                                       |
| `state`       | In state or a live API's response: marked sensitive, unmarked, and copied into an unmarked attribute.                        |
| `application` | Where the running application reads it: user secrets, environment configuration. Native suites only, since the app must run. |

Every scenario also plants a **control** canary under an innocent name, in a
field the built-in does draw. It must appear. Otherwise a test that fails to
read its fixture, or fails before it reads it, passes without checking anything.

### Where it looks

A canary test runs the built-in through the SDK test context and fails if a
canary (other than the control) appears in the extraction, its warnings, its
failure report or its error text. The CLI's built-in suite then runs each canary
fixture end to end, through the runner, and scans everything the CLI writes: the
saved extraction, a comparison of two canary revisions, the CI artifact
directory and its manifest, the HTML export and the renderer harness's rendered
DOM text.

### Enforcement

Each `.built-ins/extractors/<name>.yaml` gains a `canaries` entry naming its
test and the kinds it covers:

```yaml
canaries:
  test: packages/extractors/terraform-plan/tests/canaries.rs
  kinds: [committed, environment, tool, diagnostics, state]
```

`npm run check:built-ins` requires one for every built-in extractor, and that
its kinds include `committed`, every kind the built-in's descriptor declares,
and `tool` and `diagnostics` for any built-in that runs a program. Built-ins
without one are listed under a new `canaries-pending`, a ratchet like `pending`:
it only shrinks, and a new built-in has canaries from the start.

Tests that need a toolchain (`application`, and real Terraform or `dotnet`) run
in the opt-in native suites that already pin those toolchains. Every built-in
also has a stub-tool variant that runs everywhere.

### Custom extractors

A custom extractor is repository code, so nothing can force canaries on it.
`projections check` does the part it can without changing the run: after
extracting, it looks for the actual values of the declared environment variables
with secret-sounding names in the extraction and its diagnostics, and reports a
finding naming the variable, never the value. The custom extractor guide
recommends the SDK's canary helpers for the extractor's own tests.

## Documentation

This is the section the security guide ends up with, after Layer 6, and the rows
its responsibilities table gains. It's the target, not phase 1's text: each
phase adds the sentences and rows it makes true, so the guide never promises a
protection before it exists. Phase 1 adds the shared rule for committed secrets
and the environment's values; phase 2 the testing claim; phase 3 outside values,
failure text and `disclose`; phase 5 the custom extractor check.

> ## What extractions may contain
>
> An extraction travels further than your repository: into CI artifacts, pull
> request comments, images, HTML exports and screenshots. So it contains only
> the values it needs to draw and compare.
>
> - **Built-ins copy fields they know are safe**, rather than copying everything
>   and masking what they recognize.
> - **Values from outside the repository are withheld** unless the tool marks
>   them safe or the definition discloses them: state, the environment, user
>   secrets, cloud APIs and what a process prints. The values of declared
>   environment variables with secret-sounding names are withheld everywhere,
>   failure messages included.
> - **Secrets written in the repository are withheld** where a rule can tell:
>   under secret-sounding names (`password`, `client_secret`, `api_key`), in a
>   URL's user information, and in objects that hold secrets by type, such as a
>   Kubernetes Secret. They read `(sensitive value)`. A secret under a name that
>   doesn't sound like one is shown as written.
> - **Every built-in is tested** with canary values planted in its fixtures,
>   environment and tool output.
>
> | Surface              | Author and operator responsibility                                                                                                           |
> | -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
> | Disclosures          | Add `disclose` only where the projection's readers may see those values, and review a disclosure in a pull request like a permission change. |
> | Names of secrets     | If your secrets go by names the shared rule doesn't recognize, extend it with a pass rather than relying on it.                              |
> | Custom extractors    | Use the SDK's `Redaction` for any value that isn't a typed field, never print outside values, and test with the SDK's canaries.              |
> | Declared environment | Declare only the variables an extractor needs. `projections check` reports one whose value appears in an extraction.                         |
> | Commands             | `command-output` shows what the command prints: make it print what reviewers may read.                                                       |
> | Artifacts and logs   | Artifacts and CI logs of a public repository are public. Set retention to what the extractions warrant.                                      |

## The audit

Every built-in extractor in `.built-ins/extractors/`, read from its code. The
library a decomposed built-in composes is named where it differs. Severity:

- **High**: can emit outside values that may be live secrets, in its extraction
  or diagnostics, with no allowlist or marking that excludes them.
- **Medium**: emits committed literals that commonly hold secrets (URLs with
  credentials, configuration literals, unrecognized configuration), with no
  handling or an ad hoc rule.
- **Low**: emits committed literals that rarely hold secrets (column defaults,
  public API constants, source text of declarations it couldn't read), or is
  already handled but not by the shared rule.
- **None**: emits only names, types, paths, counts and versions.

### Across built-ins

- **Tool failure text.** `Failure::said()` copies the last 3 KiB of a failed
  tool's stderr (or stdout) into the error, which becomes the artifact
  manifest's diagnostics, and `run` copies every tool's stderr into the
  diagnostics buffer `serve` writes. Every built-in that runs a program inherits
  both. Package managers and compilers print feed URLs, and a running
  application prints whatever it likes. Medium on its own, and part of each High
  below. Fix: [the boundary](#the-boundary), in the SDK, once: `text()` over
  everything in phase 1, raw tool text out of failure reports in phase 3.
- **Five rules, soon six.** Replace each with `Redaction` (phase 1).

### High

| Built-in                                      | Values it can emit                                                                                               | From outside                                                                                                                     | Current handling                                                        | Gap                                                                                                                                | Fix                                                                                                                                                                                                                                                                                                                                                                 |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `terraform-infrastructure` (`terraform-plan`) | Every attribute value of every planned resource, before and after                                                | Yes: `terraform plan` reads remote state and refreshes it; a committed plan or state JSON carries it too                         | Terraform's sensitive markings, and unmarked copies of marked values    | Attributes providers don't mark (a Lambda function's environment variables, rendered user data) are copied as they are             | Use Terraform's provenance: values of attributes the plan's `configuration` sets are repository values; values only state or refresh supply (provider-computed attributes, `prior_state`) are withheld unless `disclose: state`. Keep the sensitivity marking (`mark_tree`) over both, add the name rule over attribute paths and URL credentials; `state` canaries |
| `azure-what-if`                               | Resource properties, tags, SKU, location, IDs                                                                    | Yes: ARM returns each resource's live state; what-if runs `az`                                                                   | Its own name rule; template expressions read `(known after deployment)` | ARM marks no property sensitive, so live values under innocent names are copied                                                    | Use what-if's own signals: a property's value is shown where `delta` lists it (the deployment sets it) or the compiled template sets it; values only in `before`, properties marked `NoEffect` (read-only, set by the service) and resources marked `Ignore` (in scope, not in the template) show no values unless `disclose: state`; shared name rule for the rest |
| `command-output`                              | The command's whole stdout                                                                                       | Yes: by definition                                                                                                               | Size and control-character checks                                       | Environment secrets and URL credentials are copied                                                                                 | Naming the command is the opt-in; `text()` over stdout; environment marks; `tool` canaries                                                                                                                                                                                                                                                                          |
| `django-schema`                               | Column `default` and `dbDefault` as the imported model evaluates them, field options, `backend`, limitation text | Yes: it imports the settings module, which reads the environment; a default can be `os.environ[...]`                             | None                                                                    | Evaluated defaults and exception text (`type: message`) can hold environment values                                                | Helper marks the values of settings with secret-sounding names (`SECRET_KEY`, each database's `PASSWORD`) and the environment's; `backend` stays (a dotted module name); `application` canaries                                                                                                                                                                     |
| `efcore-schema`                               | Column `defaultValue`, `defaultValueSql`, computed SQL, comments, index filters, check SQL                       | Yes: it runs the app host or a design-time factory in `Development`, with user secrets readable                                  | Failure text loses URL credentials                                      | Model values computed from configuration, and exception text, are copied                                                           | Helper marks every configuration value whose provider isn't a file in the repository (user secrets, environment, command line, key vaults); `disclose: application`; the runtime convention facts stay structural (see below)                                                                                                                                       |
| `dotnet-di`                                   | Type names, lifetimes, factory names, keyed-service keys                                                         | Yes: same host, same environment                                                                                                 | A typed allowlist; failure text loses URL credentials                   | A keyed-service key is serialized from the runtime object, which can come from configuration; exception messages reach diagnostics | The same configuration marks; keys pass through `value()`; `text()` over failures                                                                                                                                                                                                                                                                                   |
| `spring-di`                                   | Bean names and types, annotation attributes, condition report messages                                           | Yes: it builds and starts the application context                                                                                | None                                                                    | Condition messages are free text the running framework writes from its environment; exception messages reach diagnostics           | Helper marks properties from property sources that aren't repository resources (system environment, system properties, config trees, vaults); `text()` over condition messages and failures                                                                                                                                                                         |
| `nestjs-di`                                   | Modules, provider tokens, injection links                                                                        | Yes: it loads the application, running its decorators and module factories                                                       | A typed allowlist                                                       | The application's errors reach diagnostics; string tokens are copied                                                               | Environment marks; `text()` over failures (TypeScript SDK)                                                                                                                                                                                                                                                                                                          |
| `swift-package-dependencies`                  | Package URLs, requirements, pins                                                                                 | Yes, with `dump-package`: SwiftPM evaluates `Package.swift`, which can read the environment (a token in a private package's URL) | None                                                                    | Package URLs are copied with their credentials                                                                                     | `without_credentials` on every package URL; environment marks                                                                                                                                                                                                                                                                                                       |

### Medium

| Built-in                                        | Values it can emit                                                                                                       | Current handling                                                                | Gap                                                                                                         | Fix                                                                            |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `terraform-modules` (`terraform-configuration`) | Arguments as written, variable defaults, module `source`                                                                 | Public name rule, replaceable by a pass; sensitive variables' defaults withheld | A module `source` (`git::https://user:token@…`) and URLs in other arguments keep their credentials          | `Redaction`, keeping the pass; URL rule; `committed` canaries                  |
| `cargo-dependencies`                            | Names, versions, `source` strings                                                                                        | None                                                                            | Git sources keep their credentials; `cargo metadata` reports registries from the user's Cargo configuration | `without_credentials` on sources; versions and registry names are typed fields |
| `bundler-dependencies`                          | Versions, `source` remotes, Git options                                                                                  | None                                                                            | Remotes keep their credentials                                                                              | `without_credentials`                                                          |
| `composer-dependencies`                         | Requirements, versions, source and dist references                                                                       | None                                                                            | Source URLs keep their credentials                                                                          | `without_credentials`                                                          |
| `go-dependencies`                               | Module paths, versions, `replace` targets                                                                                | None                                                                            | A replacement URL keeps its credentials                                                                     | `without_credentials`                                                          |
| `mix-dependencies`                              | Requirements, versions, Git URLs                                                                                         | Unreadable code-written options are left out                                    | Git URLs keep their credentials                                                                             | `without_credentials`                                                          |
| `python-dependencies`                           | Specifiers, markers, locked sources, skipped requirement lines                                                           | None                                                                            | A lockfile's source and a skipped line (`--extra-index-url https://user:token@…`) keep their credentials    | `without_credentials` on sources; `text()` on skipped lines                    |
| `workspace-dependencies`                        | Dependency specifiers as written (`data.version` and the relationship's label), registry origins, integrity fingerprints | Registries reduced to scheme and host; integrity hashes to a fingerprint        | A specifier (`git+https://user:token@example.test/repo.git`) keeps its credentials                          | `without_credentials` on specifiers; `committed` canaries                      |
| `github-agentic-workflows`                      | Recognized settings, secret names, and every unrecognized front matter value (`unrecognizedValues`)                      | Secret names, never values, for references                                      | An unrecognized field's value is copied whole, whatever it holds                                            | Allowlist: keep unrecognized field names, pass values through `json()`         |
| `go-request-flows` (`sdk-go`)                   | Route paths, hosts and services from string constants, flag keys                                                         | Function bodies are digested, not copied                                        | A URL constant keeps its credentials                                                                        | `WithoutCredentials` in the Go SDK                                             |

### Low

| Built-in                                 | Values it can emit                                                        | Current handling                                                                                     | Fix                                                                                      |
| ---------------------------------------- | ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `aspire-app-model` (`aspire`)            | Resource names, images, commands, arguments, unresolved call text         | Reads source statically; parameter and connection string values are never read (`secret: true` only) | `value()` on arguments; `committed` canaries                                             |
| `tetragon-policies`                      | Policy selectors and values, unmodelled selector fields                   | Reads manifests, or `helm template`/`kustomize build` of committed charts and values files           | `json()` on unmodelled fields; `tool` canaries for the rendered path                     |
| `openrewrite-data-tables`                | Paths, types, method names, dependency coordinates from build output CSVs | Column allowlist                                                                                     | None beyond the canaries; the columns are typed                                          |
| `renderer-scenarios`                     | Scenario titles, descriptions and the synthetic extractions they hold     | None                                                                                                 | `committed` canaries; the content is renderer test data an author wrote                  |
| `django-migrations` (`django`)           | Field defaults and options from migrations, read statically               | None                                                                                                 | `value()` on defaults under the field's name                                             |
| `ecto-schema` (`ecto`)                   | Defaults, options, unread and skipped statement text                      | None                                                                                                 | `value()` on defaults; `text()` on unread text                                           |
| `go-orm-schema` (`go-orm`)               | Tag defaults and settings                                                 | Only recognized tag keys                                                                             | `value()` on defaults                                                                    |
| `jpa-schema` (`jpa`)                     | Column definitions and defaults, enum values                              | Literal arguments only                                                                               | `value()` on defaults                                                                    |
| `prisma-schema` (`prisma`)               | Defaults, enum values, native types                                       | The datasource `url` is never copied                                                                 | `value()` on defaults                                                                    |
| `rails-schema` (`active-record`)         | Defaults, check and index expressions, skipped declaration text           | None                                                                                                 | `value()` on defaults; `text()` on skipped text                                          |
| `rails-routes` (`rails-routing`)         | Paths, constraints, defaults, unresolved declaration text                 | Labels capped at 80 characters                                                                       | `text()` on unresolved text                                                              |
| `phoenix-routes` (`phoenix-routing`)     | Paths, hosts, options, unresolved declaration text                        | Labels capped at 80 characters                                                                       | `text()` on unresolved text                                                              |
| `github-actions-jobs` (`github-actions`) | Triggers, runners, conditions, images, action references, matrix values   | Allowlist: no `env` values, secrets, `with:` inputs, credentials or `run:` text                      | URL rule on images; the model allowlist for others                                       |
| `openapi-spec` (`openapi`)               | Defaults, enums, `const`, security scheme names, selected extensions      | Examples, descriptions and servers are left out                                                      | `json()` on extensions; `value()` on defaults                                            |
| `python-public-api` (`python-api`)       | Signatures, default arguments, constant values                            | Parses in isolated Python; imports nothing                                                           | `value()` on constants and defaults                                                      |
| `typescript-public-api`                  | Signatures, constant initializers, defaults                               | Compiler analysis; runs no project code                                                              | `value()` on constants (TypeScript SDK)                                                  |
| `go-public-api` (`sdk-go`)               | Signatures, constant values                                               | Type-checks; runs no project code                                                                    | `Value()` on constants                                                                   |
| `rust-public-api`                        | Signatures, constants, discriminants, attributes                          | None                                                                                                 | `value()` on constants                                                                   |
| `swift-public-api` (`swift-api`)         | Declarations, default arguments                                           | None                                                                                                 | `value()` on defaults                                                                    |
| `dotnet-public-api`                      | Signatures, attributes and their constant arguments                       | Failure text loses URL credentials                                                                   | `value()` on attribute arguments                                                         |
| `effect-di`                              | Tags, layers, unresolved expression text                                  | Static analysis                                                                                      | `text()` on unresolved text                                                              |
| `scip-file-references`                   | Paths, symbols, positions, the indexer's name and version                 | Only references to definitions in the repository                                                     | None beyond the canaries                                                                 |
| `nuget-dependencies`                     | Package identities, versions, frameworks                                  | Restore failures are summarized; URL credentials stripped                                            | Versions resolved from a feed are typed fields; `text()` replaces the URL-only stripping |
| `xcode-modules`                          | Module names, SDKs, imports, package pins                                 | Only selected build settings                                                                         | URL rule on pins                                                                         |

### None

`repository-map` emits paths, sizes and counts, and `code-statistics` counts by
language.

`workspace-dependencies` is the model for registries, though its specifiers are
a Medium row above: a registry is reduced to its scheme and host, an integrity
hash to its algorithm and a fingerprint, and registry configuration is read for
its registries, never its credentials.

## Kubernetes resources (#1157)

[#1157](https://github.com/githubnext/projections/pull/1157) reads committed
manifests only, so its values are all repository values, and it already does the
most important thing right: a Secret's `data` and `stringData` show their keys,
never their values, and the `last-applied-configuration` annotation, which
repeats the whole object, is dropped. That's an allowlist by type, the policy's
preferred form.

**Now, before it merges:**

1. Make the rule replaceable by a pass. `sensitive_name` is private and
   `values()` calls it directly, so a team can't add "our `*_dsn` variables hold
   passwords" without forking, which the decomposable built-ins rule forbids.
   Keep it on the state the passes share, as `terraform-configuration`'s
   `Database::secret` does, so the switch to `Redaction` later is internal.
2. Keep `SENSITIVE` reading `(sensitive value)`, as it does.
3. Grow the existing test (`no_secret_in_a_manifest_is_in_its_extraction`) into
   a canary test: plant values in a container's `args` after `--token`, in an
   annotation, in a URL in a ConfigMap and in `renderedManifestsPath`, and
   assert none is in the extraction, its limitations, its skipped list or a
   comparison of two revisions. Add a control value under an innocent name that
   must appear.
4. Don't widen the name, URL or setting rules further in this pull request.
   Their differences from `terraform-configuration`'s list should be resolved
   once, in the shared utility.

**Later, from the shared utility:** the name rule, URL and setting patterns and
`refers` move into `Redaction` (its `reference` is `refers`, generalized), and
the built-in's own copies go. Its digest of long and multi-line texts stays: a
digest of text the rule didn't withhold reveals nothing new, and it keeps a
multi-line configuration file out of the extraction. If Helm or Kustomize
rendering comes later, behind `--trust`, the rendered output is still repository
values as long as it's rendered from committed charts and values files, and it
gets `tool` canaries.

## The runtime helpers' convention facts

The planned decomposition of `django-schema` and `efcore-schema` moves their
helpers to writing **convention facts** (a model's bases, its `Meta` options, a
property's value converter) for passes to draw from. The helpers run the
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
defaults and SQL) are covered by the marks in the audit above.

## Migration

- **Phase 1: the utility.** `redaction` in the Rust SDK, the shared cases file,
  `Context::redaction()` with the environment's marks, and the boundary's
  `text()` over failure text, warnings and the diagnostics buffer, and its marks
  over the extraction. `terraform-plan`, `terraform-configuration`,
  `azure-what-if` and `dotnet-support` switch to it; their goldens change where
  the merged name list differs, listed in the pull request. The security guide
  gains the parts of its section that phase 1 makes true.
- **Phase 2: the canaries.** The SDK's canary helpers, the `canaries` entry in
  `.built-ins/` with `canaries-pending` listing every built-in, and
  `check:built-ins` enforcing the ratchet. New built-ins have canaries from then
  on.
- **Phase 3: the High rows.** Tool marks from the .NET, Spring and Django
  helpers, ARM's change types, URL stripping in `swift-package-dependencies`,
  and `disclose` with descriptor-declared kinds, its check, its manifest field
  and the hosted view's notice. With `disclose` in place, the boundary stops
  copying a tool's raw text into failure reports unless a definition discloses
  `diagnostics`. Each fix lands with its built-in's canaries and removes it from
  `canaries-pending`.
- **Phase 4: TypeScript, Python and Go.** The SDK equivalents and the concept
  table rows, then `nestjs-di`, `effect-di`, `typescript-public-api`,
  `go-public-api` and `go-request-flows`.
- **Phase 5: the rest.** The Medium and Low rows, one family at a time
  (dependencies, schemas, routes, public APIs), until `canaries-pending` is
  empty, and `projections check`'s environment finding for custom extractors.

Each phase is its own pull request series. Extraction digests change for the
built-ins whose output changes, once, in the phase that changes them.

## Alternatives considered

- **Mask everything with a name rule and stop there.** Cheap, but a rule only
  catches names it knows. It's the fallback in this design, not the design.
- **Scan extractions in the runner** for things that look like secrets (entropy,
  known token formats). It would catch some committed secrets under innocent
  names, but it's a heuristic about values, which flags hashes and IDs, and it
  can't know what a tool marked. It also hides the problem from the extractor
  that caused it. The SDK's write-time pass applies marks only, which are exact.
- **Never run applications.** It would close the High rows at once and lose the
  built-ins that exist because static reading can't answer the question (what
  the container actually registers, what the model actually maps).
- **A per-extractor input for opt-in.** Discussed [above](#opting-in).

## Open questions

- Should a disclosure also need trust when the CI job runs for a pull request
  from a fork? Built-ins that can emit outside values already need trust, so
  this only matters if a future one doesn't.
- Should hosted views withhold disclosed projections from readers without push
  access? This proposal only labels them.
- Should `committed` canaries extend to a renderer's own text, such as tooltip
  copy built from several fields? Renderers only see the extraction, so this
  proposal checks the extraction and the surfaces built from it.
