use super::*;

#[test]
fn names_are_normalized_as_pypi_normalizes_them() {
    assert_eq!(requirements("psycopg2__binary>=2.9.9\n"), ["postgresql"]);
    assert_eq!(
        requirements("Psycopg2._-Binary==2.9\nMySQL_Connector.Python\n"),
        ["postgresql", "mysql"]
    );
    assert_eq!(normalized("a.-_b--c"), "a-b-c");
}

#[test]
fn only_a_name_a_requirement_starts_with_names_a_distribution() {
    let named = "psycopg\npsycopg [binary]\npsycopg[binary]>=3\npsycopg~=3.1\npsycopg!=3.0\npsycopg<4\npsycopg; python_version>'3'\n\
                 psycopg @ https://example.com/psycopg.whl\npsycopg (>=3)\n";
    assert_eq!(requirements(named), vec!["postgresql"; 9]);
    let unnamed = "Django==5.0\npsycopg/\n./psycopg\n-e psycopg\n-r psycopg.txt\n--find-links psycopg\n\
                   https://example.com/psycopg.whl\ngit+https://example.com/psycopg\npsycopg.whl/x\n";
    assert_eq!(requirements(unnamed), Vec::<&str>::new());
}

#[test]
fn optional_poetry_dependencies_dont_count() {
    let optional = "[tool.poetry.dependencies]\npsycopg = { version = \"^3.1\", optional = true }\n";
    assert_eq!(pyproject(optional), Vec::<&str>::new());
    let several = "[tool.poetry.dependencies]\npsycopg = [{ version = \"^3\", python = \"^3.12\", optional = true }, { version = \"^2\", optional = true }]\nmysqlclient = { version = \"^2\", optional = false }\n";
    assert_eq!(pyproject(several), ["mysql"]);
}
