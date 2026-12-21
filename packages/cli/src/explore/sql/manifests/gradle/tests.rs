use super::*;

#[test]
fn gradle_coordinates_count_and_exclusions_and_prose_dont() {
    let build = "description = 'Talks to org.postgresql someday'\n\
        dependencies {\n\
          runtimeOnly(\"com.mysql:mysql-connector-j:8.4.0\") {\n\
            exclude group: 'org.postgresql', module: 'postgresql'\n\
          }\n\
          implementation group: 'org.mariadb.jdbc', name: 'mariadb-java-client', version: '3'\n\
        }\n";
    assert_eq!(groovy(build), ["mysql", "mysql"]);
    let inline = "runtimeOnly('org.postgresql:postgresql:42.7.3') { exclude group: 'com.h2database', module: 'h2' }\n";
    assert_eq!(groovy(inline), ["postgresql"]);
}

#[test]
fn gradle_coordinates_match_exactly() {
    let build = "dependencies {\n\
          implementation platform('org.postgresql:postgresql-bom:42.7.3')\n\
          implementation 'com.h2database:h2-mvstore:2'\n\
          implementation group: 'org.apache.derby', name: 'derbytools'\n\
          runtimeOnly 'com.oracle.database.jdbc:ojdbc11:23.4'\n\
        }\n";
    assert_eq!(groovy(build), ["oracle"]);
}

#[test]
fn the_builds_own_tooling_isnt_a_dependency() {
    let build = "buildscript {\n\
          repositories { mavenCentral() }\n\
          dependencies {\n\
            classpath 'org.flywaydb:flyway-database-postgresql:10'\n\
            classpath \"com.h2database:h2:2.2.224\" // a } in a comment\n\
            classpath('org.xerial:sqlite-jdbc:3.45.0') { because '}' }\n\
          }\n\
        }\n\
        dependencies {\n\
          runtimeOnly 'org.postgresql:postgresql:42.7.3'\n\
        }\n\
        project.buildscript { dependencies { classpath 'com.h2database:h2:2' } }\n\
        allprojects { dependencies { classpath('org.hsqldb:hsqldb:2.7.2') } }\n\
        dependencies {\n  classpath 'org.apache.derby:derby:10'\n}\n";
    assert_eq!(groovy(build), ["postgresql"]);
}

#[test]
fn tooling_is_found_outside_strings_and_left_out_whole() {
    let prose = "description = 'An example of the buildscript { DSL'\n\
        def note = \"see classpath('com.h2database:h2:2')\"\n\
        dependencies {\n  runtimeOnly 'org.postgresql:postgresql:42.7.3'\n}\n";
    assert_eq!(groovy(prose), ["postgresql"]);
    let tooling = "buildscript.dependencies {\n\
          add(\"classpath\", \"com.h2database:h2:2\")\n\
          dependencies.add('classpath', 'org.hsqldb:hsqldb:2.7.2')\n\
          \"classpath\"(\"org.xerial:sqlite-jdbc:3.45.0\")\n\
          classpath 'org.apache.derby:derby:10', 'com.h2database:h2:2'\n\
          classpath 'org.xerial:sqlite-jdbc:3',\n    'com.h2database:h2:2'\n\
          classpath(\n    \"com.h2database:h2:2\",\n    \"org.hsqldb:hsqldb:2\"\n  )\n\
          classpath group: 'com.h2database', name: 'h2'\n\
        }\n\
        dependencies {\n  runtimeOnly(\"org.postgresql:postgresql:42.7.3\")\n  add(\"runtimeOnly\", \"org.postgresql:postgresql:42.7.3\")\n}\n";
    assert_eq!(groovy(tooling), ["postgresql", "postgresql"]);
}

#[test]
fn comments_are_found_outside_strings_in_either_quote() {
    let build = "buildscript {\n  repositories { maven { url 'https://repo.example' } }\n  dependencies { classpath 'com.h2database:h2:2' }\n}\n\
        /* runtimeOnly 'com.mysql:mysql-connector-j:8' */\n\
        dependencies {\n  // runtimeOnly \"org.xerial:sqlite-jdbc:3\" isn't used\n  runtimeOnly 'org.postgresql:postgresql:42.7.3' // don't drop\n}\n";
    assert_eq!(groovy(build), ["postgresql"]);
    assert_eq!(
        groovy("runtimeOnly \"org.postgresql:postgresql:42 // not a comment\"\n"),
        ["postgresql"]
    );
}

#[test]
fn a_classpath_command_ends_with_its_statement() {
    let cases = [
        "buildscript { dependencies { classpath 'com.h2database:h2:2' } }; dependencies { runtimeOnly 'org.postgresql:postgresql:42' }\n",
        "dependencies { classpath 'com.h2database:h2:2' }; dependencies { runtimeOnly 'org.postgresql:postgresql:42' }\n",
        "classpath 'com.h2database:h2:2'; runtimeOnly 'org.postgresql:postgresql:42'\n",
        "classpath files('a', 'b'), 'com.h2database:h2:2'\nruntimeOnly 'org.postgresql:postgresql:42'\n",
    ];
    for build in cases {
        assert_eq!(groovy(build), ["postgresql"], "{build}");
    }
}

#[test]
fn kotlins_raw_strings_escape_nothing() {
    let build = "buildscript {\n  val tools = \"\"\"C:\\tools\\\"\"\"\n  dependencies { classpath(\"com.h2database:h2:2\") }\n}\n\
        dependencies {\n  runtimeOnly(\"org.postgresql:postgresql:42.7.3\")\n}\n";
    assert_eq!(kotlin(build), ["postgresql"]);
    // Groovy's triple-quoted strings do have escapes.
    let groovy_build = "buildscript {\n  def tools = \"\"\"a \\\"\"\" b\"\"\"\n  dependencies { classpath 'com.h2database:h2:2' }\n}\n\
        dependencies {\n  runtimeOnly 'org.postgresql:postgresql:42.7.3'\n}\n";
    assert_eq!(groovy(groovy_build), ["postgresql"]);
}
