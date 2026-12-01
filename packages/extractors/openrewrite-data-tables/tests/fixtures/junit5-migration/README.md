# JUnit 4 to JUnit 5 migration tables

These tables are synthetic. They describe an invented project, Larkspur (a
weather-station service, package `com.example.larkspur`, module
`larkspur-core`), whose tests move from JUnit 4 to JUnit 5. Every path,
package, class and build project name is made up, and no project's source or
recipe output was copied. The only real names are public libraries' Maven
coordinates and types (`junit:junit`, `org.junit.jupiter`, `org.mockito`,
`org.hamcrest`).

`before/rewrite/` and `after/rewrite/` hold the three data tables in the format
that rewrite-maven-plugin's `dryRun -Drewrite.exportDatatables=true` exports:
- `# @name` comment lines, then a header of the tables' field names;
- `TypeUses` and `MethodCalls`, as `FindTypes` and `FindMethods` would report;
- `DependenciesInUse`, as `DependencyInsight` would report.

The migration covers:
- `Assert` replaced by `Assertions`;
- `@Before` replaced by `@BeforeEach`;
- a `TemporaryFolder` rule, built with its nested `Builder`, replaced by `@TempDir`;
- a Parameterized runner replaced by `@ParameterizedTest`;
- a Mockito upgrade;
- Hamcrest and Mockito uses that don't change.

`before.expected.json` and `after.expected.json` are the extractor's golden
output for each side.
