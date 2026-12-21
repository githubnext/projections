use super::*;

#[test]
fn go_requirements_count_and_other_directives_dont() {
    let module = "module x\n\nrequire github.com/lib/pq v1.10.9\n\nrequire (\n\tgithub.com/jackc/pgx/v5 v5.5.0 // indirect\n)\n\nexclude github.com/go-sql-driver/mysql v1.0.0\n\nreplace (\n\tgithub.com/mattn/go-sqlite3 => ../sqlite\n)\n";
    assert_eq!(go_mod(module), ["postgresql", "postgresql"]);
}
