use super::*;

fn read(file: &str, text: &str) -> Vec<&'static str> {
    reader(file).map(|read| read(text)).unwrap_or_default()
}

#[test]
fn dotnet_references_are_read_in_either_quote_and_outside_comments() {
    let project = "<Project>\n  <!-- <PackageReference Include=\"Npgsql\" /> -->\n  <PackageReference Include='MySqlConnector' Version='2' />\n</Project>";
    assert_eq!(read("Api/Api.csproj", project), ["mysql"]);
    assert_eq!(
        read("Directory.Packages.props", "<PackageVersion Include=\"Npgsql\" Version=\"8\" />"),
        Vec::<&str>::new()
    );
}

#[test]
fn python_dependencies_are_read_from_their_fields() {
    let project = "[project]\ndescription = \"psycopg integration example\"\ndependencies = []\n";
    assert_eq!(read("pyproject.toml", project), Vec::<&str>::new());
    assert_eq!(
        read("pyproject.toml", "[project]\ndependencies = ['psycopg[binary]>=3']\n"),
        ["postgresql"]
    );
    let poetry =
        "[tool.poetry.dependencies]\npython = \"^3.12\"\nmysqlclient = \"^2\"\n[tool.poetry.group.dev.dependencies]\naiosqlite = \"*\"\n";
    assert_eq!(read("pyproject.toml", poetry), ["mysql"]);
    assert_eq!(
        read("Pipfile", "[packages]\nasyncpg = \"*\"\n[dev-packages]\naiosqlite = \"*\"\n"),
        ["postgresql"]
    );
    assert_eq!(read("requirements.txt", "# psycopg2\nmysqlclient==2.2  # the driver\n"), ["mysql"]);
}

#[test]
fn comments_name_no_dependency() {
    assert_eq!(
        read(
            "go.mod",
            "require (\n\t// github.com/lib/pq v1\n\tgithub.com/go-sql-driver/mysql v1.8.0\n)\n"
        ),
        ["mysql"]
    );
    assert_eq!(
        read(
            "pom.xml",
            "<project><dependencies><!-- <dependency><groupId>org.postgresql</groupId><artifactId>postgresql</artifactId></dependency> --><dependency><groupId>org.mariadb.jdbc</groupId><artifactId>mariadb-java-client</artifactId></dependency></dependencies></project>"
        ),
        ["mysql"]
    );
    let gradle = "repositories { maven { url \"https://repo.example\" } }\n// implementation 'org.postgresql:postgresql'\n/* runtimeOnly 'com.h2database:h2' */\nruntimeOnly 'com.mysql:mysql-connector-j'\n";
    assert_eq!(read("build.gradle", gradle), ["mysql"]);
    assert_eq!(read("Gemfile", "# gem 'pg'\ngem 'mysql2'\n"), ["mysql"]);
}

#[test]
fn prisma_providers_are_read_past_comments() {
    let schema = "// datasource old { }\ngenerator client {\n  provider = \"prisma-client-js\"\n}\ndatasource db {\n  provider = \"mysql\" // production\n  url = env(\"URL\")\n}\n";
    assert_eq!(read("prisma/schema.prisma", schema), ["mysql"]);
}

#[test]
fn a_byte_order_mark_is_read_past_in_every_format() {
    let cases = [
        ("requirements.txt", "psycopg==3.1.18\n", "postgresql"),
        ("Gemfile", "gem 'pg'\n", "postgresql"),
        ("package.json", r#"{"dependencies": {"mysql2": "3"}}"#, "mysql"),
        ("pyproject.toml", "[project]\ndependencies = ['asyncpg']\n", "postgresql"),
        ("go.mod", "module x\nrequire github.com/lib/pq v1.10.9\n", "postgresql"),
        (
            "Api.csproj",
            "<Project><ItemGroup><PackageReference Include=\"Npgsql\" /></ItemGroup></Project>",
            "postgresql",
        ),
    ];
    for (file, text, family) in cases {
        assert_eq!(read(file, &format!("\u{feff}{text}")), [family], "{file}");
    }
}

#[test]
fn requirements_files_are_read_unless_their_names_mark_them_as_not_the_runtimes() {
    for counted in [
        "requirements.txt",
        "requirements-prod.txt",
        "requirements/base.txt",
        "api/requirements/prod.txt",
        "Requirements.txt",
    ] {
        assert_eq!(read(counted, "asyncpg\n"), ["postgresql"], "{counted}");
    }
    let left_out = [
        "requirements-dev.txt",
        "requirements_test.txt",
        "requirements.docs.txt",
        "requirements/test.txt",
        "requirements/dev/base.txt",
        "requirements/CI.txt",
        "constraints.txt",
        "requirements/constraints.txt",
        "requirements-local.txt",
        "notes.txt",
    ];
    for file in left_out {
        assert_eq!(read(file, "asyncpg\n"), Vec::<&str>::new(), "{file}");
    }
}
