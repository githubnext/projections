use super::*;

/// A dependency on `group`:`artifact`.
fn dependency(group: &str, artifact: &str) -> String {
    format!("<dependency><groupId>{group}</groupId><artifactId>{artifact}</artifactId><version>1</version></dependency>")
}

/// A POM whose project holds `inside`.
fn pom(inside: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n<modelVersion>4.0.0</modelVersion>\n{inside}\n</project>"
    )
}

#[test]
fn direct_dependencies_count() {
    let postgres = dependency("org.postgresql", "postgresql");
    assert_eq!(maven(&pom(&format!("<dependencies>{postgres}</dependencies>"))), ["postgresql"]);
    let spaced = format!(
        "<dependencies xmlns:x=\"y\" >\n  {}\n</dependencies >",
        dependency(" com.mysql ", "mysql-connector-j")
    );
    assert_eq!(maven(&pom(&spaced)), ["mysql"]);
}

#[test]
fn managed_plugin_and_profile_dependencies_dont_count() {
    let postgres = dependency("org.postgresql", "postgresql");
    let h2 = dependency("com.h2database", "h2");
    let managed = format!("<dependencyManagement><dependencies>{postgres}</dependencies></dependencyManagement>");
    assert_eq!(maven(&pom(&managed)), Vec::<&str>::new());
    let plugin = format!(
        "<dependencies>{postgres}</dependencies><build><plugins><plugin><artifactId>flyway-maven-plugin</artifactId>\
         <dependencies>{h2}</dependencies></plugin></plugins>\
         <pluginManagement><plugins><plugin><dependencies>{h2}</dependencies></plugin></plugins></pluginManagement></build>"
    );
    assert_eq!(maven(&pom(&plugin)), ["postgresql"]);
    let profile = format!(
        "<dependencies>{postgres}</dependencies><profiles><profile><id>h2</id><dependencies>{h2}</dependencies></profile></profiles>"
    );
    assert_eq!(maven(&pom(&profile)), ["postgresql"]);
}

#[test]
fn cdata_comments_and_exclusions_declare_nothing() {
    let postgres = dependency("org.postgresql", "postgresql");
    let mysql = "<dependency><groupId>com.mysql</groupId><artifactId>mysql-connector-j</artifactId>\
                 <exclusions ><exclusion><groupId>org.postgresql</groupId><artifactId>postgresql</artifactId></exclusion></exclusions></dependency>";
    let inside = format!(
        "<description><![CDATA[<dependencies>{postgres}</dependencies>]]></description>\
         <dependencies><!-- {postgres} --><![CDATA[{postgres}]]>{mysql}</dependencies>"
    );
    assert_eq!(maven(&pom(&inside)), ["mysql"]);
}

#[test]
fn coordinates_match_exactly() {
    let dependencies: String = [
        ("org.postgresql", "postgresql-bom"),
        ("org.postgresql", "r2dbc-postgresql"),
        ("com.oracle.database.jdbc", "ojdbc-bom"),
        ("org.apache.derby", "derbytools"),
        ("com.h2database", "h2-mvstore"),
    ]
    .iter()
    .map(|(group, artifact)| dependency(group, artifact))
    .collect();
    assert_eq!(
        maven(&pom(&format!("<dependencies>{dependencies}</dependencies>"))),
        Vec::<&str>::new()
    );
    let oracle = dependency("com.oracle.database.jdbc", "ojdbc11");
    assert_eq!(maven(&pom(&format!("<dependencies>{oracle}</dependencies>"))), ["oracle"]);
}

#[test]
fn a_coordinate_is_its_elements_whole_text() {
    let split = "<dependencies><dependency><groupId>org.<!-- the driver -->postgresql</groupId>\
                 <artifactId>postgresql<!-- driver -->\n</artifactId></dependency></dependencies>";
    assert_eq!(maven(&pom(split)), ["postgresql"]);
    let not = "<dependencies><dependency><groupId>org.postgresql</groupId><artifactId>not-<!-- note -->postgresql</artifactId></dependency></dependencies>";
    assert_eq!(maven(&pom(not)), Vec::<&str>::new());
}
