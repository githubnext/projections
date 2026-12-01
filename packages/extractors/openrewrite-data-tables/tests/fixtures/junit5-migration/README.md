# JUnit 4 to JUnit 5 migration tables

`before/rewrite/` and `after/rewrite/` hold the three data tables that
rewrite-maven-plugin 6.46.1 exports with `dryRun -Drewrite.exportDatatables=true`,
in its format: `# @name` comment lines, then a header of field names. The
recipe searched for `org.junit`, `junit`, `org.mockito` and `org.hamcrest` with
`FindTypes`, `FindMethods` and `DependencyInsight`.

The tables are modeled on
[apache/maven-wrapper#61](https://github.com/apache/maven-wrapper/pull/61),
which OpenRewrite's `JUnit5BestPractices` recipe generated. They list the
source paths, types, methods, argument types and artifacts that the plugin
reported for that change's base (`8b48a3f`) and head (`76ac258`).

The columns that hold source text are replaced, so no maven-wrapper source is
copied:
- `TypeUses.code` is the type's simple name;
- `MethodCalls.method` is `name(...)`.

Duplicate rows are removed. `before.expected.json` and `after.expected.json`
are the extractor's golden output for each side.
