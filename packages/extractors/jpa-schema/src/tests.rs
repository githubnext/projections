use super::*;
use projections_extractor_sdk::{Summaries, repository_files, testing};
use std::path::Path;

/// An untrusted run over `root` with `inputs`, which never starts Java.
fn context(root: &Path, inputs: Value) -> Context {
    let definition = json!({"id": "schema", "extractor": ID, "inputs": inputs});
    testing::context(root, definition)
        .with_files(repository_files(root).unwrap())
        .with_tools(|call| unreachable!("{:?} runs", call.argv))
}

/// A schema with one table and one column, as a team exports it.
fn schema() -> Value {
    json!({"protocolVersion": 0, "schema": "database/v0",
        "entities": [
            {"id": "table:/rooms", "kind": "table", "label": "rooms", "data": {"name": "rooms"}},
            {"id": "column:table%3A%2Frooms/id", "kind": "column", "label": "id",
                "data": {"table": "table:/rooms", "type": "Long", "default": {"exactNumber": "9223372036854775807"},
                    "note": {"~exactNumber": "12"}}}
        ],
        "relationships": [],
        "metadata": {"authority": "pre-exported database schema"}})
}

/// A pre-exported snapshot is read as it is, exact numbers and all, without Java; one the revision lacks is a missing
/// input.
#[test]
fn a_snapshot_is_read_without_java() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    std::fs::write(root.join("schema.json"), serde_json::to_vec(&schema()).unwrap()).unwrap();
    let extraction = testing::extract(&context(&root, json!({"snapshot": "schema.json"})), collect).unwrap();
    assert_eq!(extraction["metadata"]["authority"], "pre-exported database schema");
    let column = &extraction["entities"][1]["data"];
    assert_eq!(column["default"], json!({"exactNumber": "9223372036854775807"}));
    assert_eq!(column["note"], json!({"~exactNumber": "12"}));
    let missing = testing::extract(&context(&root, json!({"snapshot": "exports/gone.json"})), collect).unwrap();
    assert_eq!(missing["presence"], "absent");
    assert_eq!(missing["missingInputs"], json!(["exports/gone.json"]));
    std::fs::write(root.join("broken.json"), "{").unwrap();
    let failed = Failed::summarized(
        &testing::extract(&context(&root, json!({"snapshot": "broken.json"})), collect).unwrap_err(),
        Summaries::Sdk,
    );
    assert_eq!(failed.summary, UNREADABLE);
    assert_eq!(failed.first.unwrap().path.as_deref(), Some("broken.json"));
}

/// An invalid input fails as the library fails on it, in its order and words, without Java: a snapshot alone when it's
/// given, then the naming, the excluded globs, then the sources.
#[test]
fn invalid_inputs_fail_without_java() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    for (inputs, summary, first) in [
        (json!({"snapshot": 42}), SNAPSHOT, "inputs.snapshot"),
        (
            json!({"naming": "snake", "sources": 42}),
            "inputs.naming isn't a naming strategy: set it to jpa or spring-boot",
            "inputs.naming must be \"jpa\" or \"spring-boot\"",
        ),
        (json!({"exclude": [""], "sources": 42}), INVALID_EXCLUDE, "JPA exclude"),
        (json!({"exclude": "**/*.kt", "sources": []}), INVALID_EXCLUDE, "JPA exclude"),
        (json!({"sources": [1]}), INVALID_SOURCES, "JPA sources"),
        (json!({"sources": ["src", " "]}), INVALID_SOURCES, "JPA sources"),
        (
            json!({"sources": []}),
            INVALID_SOURCES,
            "inputs.sources must name at least one file, folder or glob",
        ),
        // A selection with `..` is refused, whether it comes back into the project (a folder, which once selected
        // nothing; a file, which was once read under a path with `..` in it; a glob, which matched nothing) or leaves it.
        (
            json!({"sources": ["src/../src/main/java"]}),
            INVALID_SOURCES,
            "The anchor \"src/../src/main/java\" isn't within the project",
        ),
        (
            json!({"sources": "./src/main/../main/java/Order.java"}),
            INVALID_SOURCES,
            "The anchor \"src/main/../main/java/Order.java\" isn't within the project",
        ),
        (
            json!({"sources": ["src/main/java", "src/../src/**/*.java"]}),
            INVALID_SOURCES,
            "The anchor \"src/../src/**/*.java\" isn't within the project",
        ),
        (
            json!({"sources": ["../elsewhere/"]}),
            INVALID_SOURCES,
            "The anchor \"../elsewhere\" isn't within the project",
        ),
        (json!({"sources": "/srv/app"}), INVALID_SOURCES, "The anchor \"/srv/app\" isn't within the project"),
    ] {
        let error = testing::extract(&context(&root, inputs.clone()), collect).unwrap_err();
        let failed = Failed::summarized(&error, Summaries::Sdk);
        assert_eq!(failed.summary, summary, "{inputs}");
        let message = failed.first.unwrap().message;
        assert!(message.contains(first), "{inputs}: {message}");
    }
}

/// It never needs trust, and needs Java only to read sources.
#[test]
fn it_needs_java_only_for_sources() {
    assert!(!requires_trust(&json!({})));
    assert_eq!(programs(&json!({"naming": "spring-boot"}))[0].program, JAVA);
    assert!(programs(&json!({"snapshot": "schema.json"})).is_empty());
}

/// Discovery scans Java and Kotlin sources outside test source sets.
#[test]
fn discovery_leaves_out_test_sources() {
    for path in ["src/main/java/shop/Order.java", "app/src/main/kotlin/Order.kt", "Order.java"] {
        assert!(discovers(path), "{path}");
    }
    for path in [
        "src/test/java/shop/OrderTest.java",
        "src/testFixtures/kotlin/Order.kt",
        "src/integrationTest/java/Order.java",
        "tests/Order.java",
        "src/main/resources/orders.sql",
    ] {
        assert!(!discovers(path), "{path}");
    }
}

/// Explore's check reads JPA's `@Entity` as the library does in the common cases: written qualified, imported by name,
/// under a Kotlin alias or by a wildcard, never another package's, one in a comment or a literal, or a name a type of
/// the file declares.
#[test]
fn only_persistence_annotations_declare_entities() {
    let declaring = [
        ("Note.java", "@jakarta.persistence.Entity class Note { @jakarta.persistence.Id Long id; }"),
        ("Note.java", "import javax.persistence.*;\n@Entity class Note { @Id Long id; }"),
        ("Note.java", "import jakarta.persistence.Entity;\n@Entity\npublic class Note {}"),
        (
            "Note.kt",
            "import jakarta.persistence.Entity as Persisted\nimport jakarta.persistence.Id\n@Persisted class Note(@Id var id: Long? = null)",
        ),
        ("Note.kt", "package shop\nimport javax.persistence.Entity\n@Entity class Line(val id: Long)\n"),
        (
            "Order.java",
            "import jakarta.persistence.*;\n// a comment with a \" quote\n@Entity class Order { String s = \"@Id\"; char c = '\"'; }",
        ),
    ];
    for (path, source) in declaring {
        assert!(declares_entity(path, source), "{source}");
    }
    let not_declaring = [
        ("Note.java", "import com.example.store.Entity;\n@Entity class Note { @Id Long id; }"),
        ("Note.java", "// @Entity jakarta.persistence\nclass Note {}"),
        ("Note.java", "import jakarta.persistence.*;\n/* @Entity */ class Note {}"),
        ("Note.java", "class Note { String s = \"@Entity jakarta.persistence\"; }"),
        (
            "Note.java",
            "import jakarta.persistence.*;\nimport org.example.store.Entity;\n@Entity class Doc {}",
        ),
        ("Note.java", "package shop;\nimport jakarta.persistence.*;\n@interface Entity {}\n@Entity class Note { @Id Long id; }"),
        ("Note.kt", "import jakarta.persistence.*\n/* outer /* @Entity */ still */ class Note"),
        ("Note.java", "String s = \"\"\"\n  @Entity jakarta.persistence\n\"\"\";"),
    ];
    for (path, source) in not_declaring {
        assert!(!declares_entity(path, source), "{source}");
    }
}
