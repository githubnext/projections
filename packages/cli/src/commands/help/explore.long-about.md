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
--sweep tries only the 5 of them whose files the swept changes touched most,
counted with Git alone. It lists the rest as not swept, with those counts; --all
sweeps every candidate, and -p sweeps the ones you name.

A few extractors are offered only when asked for, because another reads the same
thing with less setup: where a Django project has migrations, django-migrations
reads them without Python, and django-schema, which imports the project, is
swept with -p django-schema or kept with projections adopt django-schema.
