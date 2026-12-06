//! `jpa-schema` proposals need entities: its detection patterns match every Java
//! and Kotlin file, so a candidate keeps only the files declaring a JPA `@Entity`
//! class (of `javax.persistence` or `jakarta.persistence`), as the extractor reads
//! them. A Spring Boot project is proposed with Spring Boot's physical names
//! (`inputs.naming: "spring-boot"`) unless its configuration sets a physical naming
//! strategy of its own.

use serde_json::{Value, json};
use std::path::Path;

const EXTRACTOR: &str = "jpa-schema";

/// The files of `matched` that declare a JPA entity when `extractor` is
/// `jpa-schema`, else `matched` unchanged.
pub(super) fn entities<'a>(extractor: &str, root: &Path, matched: Vec<(&'a str, &'a String)>) -> Vec<(&'a str, &'a String)> {
    if extractor != EXTRACTOR {
        return matched;
    }
    let project = crate::project::directory(root);
    matched
        .into_iter()
        .filter(|(_, file)| {
            super::tetragon::read(&project.join(file)).is_some_and(|text| projections_extractor_catalog::declares_jpa_entity(file, &text))
        })
        .collect()
}

/// Whether a Spring configuration file (`application.properties`, `application-dev.yml`) sets a physical naming strategy.
fn names_physically(project: &Path, files: &[String]) -> bool {
    files
        .iter()
        .filter(|file| {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.starts_with("application") && [".properties", ".yml", ".yaml"].iter().any(|extension| name.ends_with(extension))
        })
        .any(|file| {
            super::tetragon::read(&project.join(file))
                .is_some_and(|text| text.contains("physical-strategy") || text.contains("physical_strategy"))
        })
}

/// Prepares a `jpa-schema` proposal: Spring Boot's physical names for a Spring Boot project.
pub(super) fn prepare(definition: &mut Value, extractor: &str, root: &Path, files: &[String]) -> Vec<Value> {
    if extractor == EXTRACTOR
        && super::spring::uses_spring_boot(root, files, &[])
        && !names_physically(&crate::project::directory(root), files)
    {
        definition["inputs"]["naming"] = json!("spring-boot");
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::{entities, prepare};
    use serde_json::json;
    use std::fs;

    #[test]
    fn only_sources_declaring_entities_propose_it_with_spring_boot_naming_where_it_applies() {
        let root = tempfile::tempdir().unwrap();
        let write = |file: &str, text: &str| {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "src/main/java/shop/Order.java",
            "package shop;\nimport jakarta.persistence.*;\n@Entity class Order { @Id Long id; }\n",
        );
        write(
            "src/main/kotlin/shop/Line.kt",
            "package shop\nimport javax.persistence.Entity\n@Entity class Line(val id: Long)\n",
        );
        write(
            "src/main/java/shop/Service.java",
            "package shop;\n// mentions @Entity and jakarta.persistence\nclass Service {}\n",
        );
        write(
            "src/main/java/shop/Doc.java",
            "package shop;\nimport org.example.store.Entity;\n@Entity class Doc {}\n",
        );
        let files: Vec<String> = [
            "src/main/java/shop/Order.java",
            "src/main/kotlin/shop/Line.kt",
            "src/main/java/shop/Service.java",
            "src/main/java/shop/Doc.java",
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

        let mut definition = json!({"id": "jpa-schema", "extractor": "jpa-schema"});
        assert!(prepare(&mut definition, "jpa-schema", root.path(), &files).is_empty());
        assert!(definition.get("inputs").is_none(), "{definition}");
        write(
            "build.gradle.kts",
            "plugins { id(\"org.springframework.boot\") version \"3.4.0\" }\n",
        );
        let mut files = files;
        files.push("build.gradle.kts".to_owned());
        prepare(&mut definition, "jpa-schema", root.path(), &files);
        assert_eq!(definition["inputs"], json!({"naming": "spring-boot"}));
        // An application that sets its own physical naming strategy keeps JPA's names.
        write(
            "src/main/resources/application.yml",
            "spring:\n  jpa:\n    hibernate:\n      naming:\n        physical-strategy: com.example.Naming\n",
        );
        files.push("src/main/resources/application.yml".to_owned());
        let mut definition = json!({"id": "jpa-schema", "extractor": "jpa-schema"});
        prepare(&mut definition, "jpa-schema", root.path(), &files);
        assert!(definition.get("inputs").is_none(), "{definition}");
    }
}
