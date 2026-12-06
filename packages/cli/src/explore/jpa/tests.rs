use super::settings::{Physical, physical};
use super::{entities, prepare};
use serde_json::json;
use std::fs;
use std::path::Path;

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn naming(root: &Path, files: &[String]) -> serde_json::Value {
    let mut definition = json!({"id": "jpa-schema", "extractor": "jpa-schema"});
    assert!(prepare(&mut definition, "jpa-schema", root, files).is_empty());
    definition["inputs"]["naming"].clone()
}

#[test]
fn only_discovered_sources_declaring_entities_propose_it() {
    let root = tempfile::tempdir().unwrap();
    let entity = "package shop;\nimport jakarta.persistence.*;\n@Entity class Order { @Id Long id; }\n";
    write(root.path(), "src/main/java/shop/Order.java", entity);
    write(
        root.path(),
        "src/main/kotlin/shop/Line.kt",
        "package shop\nimport javax.persistence.Entity\n@Entity class Line(val id: Long)\n",
    );
    write(
        root.path(),
        "src/main/java/shop/Service.java",
        "package shop;\n// mentions @Entity and jakarta.persistence\nclass Service {}\n",
    );
    write(
        root.path(),
        "src/main/java/shop/Doc.java",
        "package shop;\nimport org.example.store.Entity;\n@Entity class Doc {}\n",
    );
    // Test source sets the extractor doesn't discover.
    write(root.path(), "src/integrationTest/java/shop/Seed.java", entity);
    write(root.path(), "src/testFixtures/java/shop/Sample.java", entity);
    let files: Vec<String> = [
        "src/main/java/shop/Order.java",
        "src/main/kotlin/shop/Line.kt",
        "src/main/java/shop/Service.java",
        "src/main/java/shop/Doc.java",
        "src/integrationTest/java/shop/Seed.java",
        "src/testFixtures/java/shop/Sample.java",
    ]
    .map(str::to_owned)
    .to_vec();
    let matched: Vec<(&str, &String)> = files.iter().map(|file| ("**/*.java", file)).collect();
    let kept: Vec<&str> = entities("jpa-schema", root.path(), matched.clone())
        .into_iter()
        .map(|(_, file)| file.as_str())
        .collect();
    assert_eq!(kept, ["src/main/java/shop/Order.java", "src/main/kotlin/shop/Line.kt"]);
    assert_eq!(entities("prisma-schema", root.path(), matched.clone()), matched);
    assert!(entities("jpa-schema", root.path(), matched[4..].to_vec()).is_empty());
}

#[test]
fn spring_boot_projects_are_proposed_with_spring_boot_names() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "src/main/java/shop/Order.java", "package shop;\nclass Order {}\n");
    let mut files = vec!["src/main/java/shop/Order.java".to_owned()];
    assert_eq!(naming(root.path(), &files), json!(null));
    // A @SpringBootApplication class shows Spring Boot without a build file that names it.
    write(
        root.path(),
        "src/main/java/shop/Shop.java",
        "package shop;\nimport org.springframework.boot.autoconfigure.SpringBootApplication;\n@SpringBootApplication class Shop {}\n",
    );
    files.push("src/main/java/shop/Shop.java".to_owned());
    assert_eq!(naming(root.path(), &files), json!("spring-boot"));
    // A commented-out strategy changes nothing; an active one other than snake_case keeps JPA's names.
    write(
        root.path(),
        "src/main/resources/application.properties",
        "# spring.jpa.hibernate.naming.physical-strategy=org.hibernate.boot.model.naming.PhysicalNamingStrategyStandardImpl\n",
    );
    files.push("src/main/resources/application.properties".to_owned());
    assert_eq!(naming(root.path(), &files), json!("spring-boot"));
    write(
        root.path(),
        "src/main/resources/application-dev.yml",
        "spring:\n  jpa:\n    properties:\n      hibernate.physical_naming_strategy: org.hibernate.boot.model.naming.PhysicalNamingStrategyStandardImpl\n",
    );
    files.push("src/main/resources/application-dev.yml".to_owned());
    assert_eq!(naming(root.path(), &files), json!(null));
}

#[test]
fn physical_strategies_are_read_from_active_keys() {
    let standard = "org.hibernate.boot.model.naming.PhysicalNamingStrategyStandardImpl";
    let snake = "org.hibernate.boot.model.naming.CamelCaseToUnderscoresNamingStrategy";
    for (file, text, expected) in [
        (
            "application.properties",
            format!("spring.jpa.hibernate.naming.physical-strategy={standard}"),
            Physical::Other,
        ),
        (
            "application.properties",
            format!("spring.jpa.hibernate.naming.physicalStrategy: {snake}"),
            Physical::SnakeCase,
        ),
        (
            "application.properties",
            format!("spring.jpa.properties.hibernate.physical_naming_strategy={standard}"),
            Physical::Other,
        ),
        (
            "application.properties",
            format!("#spring.jpa.hibernate.naming.physical-strategy={standard}"),
            Physical::Unset,
        ),
        (
            "application.yml",
            format!("spring:\n  jpa:\n    hibernate:\n      naming:\n        physical-strategy: {standard} # keep\n"),
            Physical::Other,
        ),
        (
            "application.yml",
            format!("spring:\n  jpa:\n    hibernate:\n      # naming:\n      #   physical-strategy: {standard}\n      ddl-auto: none\n"),
            Physical::Unset,
        ),
        (
            "application.yaml",
            format!("spring.jpa.hibernate.naming.physical_strategy: \"{snake}\"\n"),
            Physical::SnakeCase,
        ),
        (
            "application.yml",
            format!("other:\n  naming:\n    physical-strategy: {standard}\n"),
            Physical::Unset,
        ),
    ] {
        assert_eq!(physical(file, &text), expected, "{file}: {text}");
    }
}

#[test]
fn an_entity_source_larger_than_a_prefix_is_read_whole() {
    let root = tempfile::tempdir().unwrap();
    let padding = "    // padding\n".repeat(30_000);
    let source = format!("package shop;\nimport jakarta.persistence.*;\n@Entity class Order {{\n    @Id Long id;\n{padding}}}\n");
    assert!(source.len() > 256 * 1024);
    write(root.path(), "src/main/java/shop/Order.java", &source);
    let files = ["src/main/java/shop/Order.java".to_owned()];
    let matched: Vec<(&str, &String)> = files.iter().map(|file| ("**/*.java", file)).collect();
    assert_eq!(entities("jpa-schema", root.path(), matched.clone()), matched);
    #[cfg(unix)]
    {
        // A link to a source isn't followed.
        std::os::unix::fs::symlink(root.path().join("src/main/java/shop/Order.java"), root.path().join("Linked.java")).unwrap();
        let files = ["Linked.java".to_owned()];
        let matched: Vec<(&str, &String)> = files.iter().map(|file| ("**/*.java", file)).collect();
        assert!(entities("jpa-schema", root.path(), matched).is_empty());
    }
}
