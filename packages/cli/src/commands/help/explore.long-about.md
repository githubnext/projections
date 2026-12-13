Finds the projections that apply to this repository from the files it holds
(package manifests, database models, infrastructure, workflows, API surfaces and
more) and offers them as trial definitions, writing nothing. Run with --sweep to
try each candidate on recent changes, keep the useful ones with projections
adopt (which reuses the sweep's results while they still match), show them in
the viewer (projections view show), and add them to CI (projections help agents
ci). In VS Code, the Projections extension's Explore view (Projections: Explore
Repository) offers an alternate grid view.

An extractor that can show several projects in one picture is proposed once for
all of them: a monorepo's TypeScript packages are one typescript-public-api
candidate. One that reads a single project at a time (a .NET project, a Rust
crate, a Spring Boot application, a workflow) is proposed once per project, and
--sweep tries only the 5 of them whose files the window's changes touched most,
counted with Git alone. It lists the rest as not swept, with those counts; --all
sweeps every candidate, and -p sweeps the ones you name.

Each projection sweeps its own sample of the changes: those that touch the files
it reads (the paths its execution.scope names; else its relevance hints, the
globs its definition's relevance names or, without them, its built-in
extractor's defaults for its inputs, such as a workflow, a lockfile or a Rails
application's schema; else, for one that may read any file, the whole
repository), up to --last of them spread across the window, people's changes
first and bots' only in the slots left. It reports how many it sampled of those
touching it, and its signal weighs how often it changed on them by how often
changes touch it. One that no change touched is quiet. Hints never limit what an
extractor reads, so a projection sampled by them is also swept on one change in
ten (at least one) that touches none of them; those don't count toward its
signal, and the sweep says when one changed it: its hints miss files it reads.
Explore writes each candidate's hints into its definition.

A few extractors are offered only when asked for, because another reads the same
thing with less setup: where a Django project has migrations, django-migrations
reads them without Python, and django-schema, which imports the project, is
swept with -p django-schema or kept with projections adopt django-schema.
