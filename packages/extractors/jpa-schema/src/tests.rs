use super::{declares_entity, extract};
use crate::naming::snake_case;
use serde_json::{Value, json};

fn schema(files: &[(&str, &str)], naming: &str) -> Value {
    let sources: Vec<(String, String)> = files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    extract(&sources, naming).unwrap()
}

fn jpa(files: &[(&str, &str)]) -> Value {
    schema(files, "jpa")
}

fn of_kind<'a>(extraction: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    extraction["entities"].as_array().unwrap().iter().filter(move |e| e["kind"] == kind)
}

fn tables(extraction: &Value) -> Vec<String> {
    of_kind(extraction, "table").map(|t| t["id"].as_str().unwrap().to_owned()).collect()
}

/// A table's columns as `name type` with `?` when nullable and `*` in the primary key.
fn columns(extraction: &Value, table: &str) -> Vec<String> {
    of_kind(extraction, "column")
        .filter(|c| c["data"]["table"] == table)
        .map(|c| {
            let data = &c["data"];
            let nullable = if data["nullable"] == true { "?" } else { "" };
            let primary = if data["primaryKey"] == true { "*" } else { "" };
            format!(
                "{}{primary} {}{nullable}",
                c["label"].as_str().unwrap(),
                data["type"].as_str().unwrap()
            )
        })
        .collect()
}

/// A table's constraints as `type columns [-> target references]`.
fn constraints(extraction: &Value, table: &str) -> Vec<String> {
    of_kind(extraction, "constraint")
        .filter(|c| c["data"]["table"] == table)
        .map(|c| {
            let data = &c["data"];
            let mut text = format!("{} {}", data["type"].as_str().unwrap(), data["columns"]);
            if data["type"] == "foreign-key" {
                text.push_str(&format!(" -> {} {}", data["target"].as_str().unwrap(), data["references"]));
            }
            text
        })
        .collect()
}

#[test]
fn only_persistence_annotations_declare_entities() {
    let other = "import com.example.store.Entity;\n@Entity class Note { @Id Long id; }";
    let qualified = "@jakarta.persistence.Entity class Note { @jakarta.persistence.Id Long id; }";
    let wildcard = "import javax.persistence.*;\n@Entity class Note { @Id Long id; }";
    let alias =
        "import jakarta.persistence.Entity as Persisted\nimport jakarta.persistence.Id\n@Persisted class Note(@Id var id: Long? = null)";
    assert!(tables(&jpa(&[("Note.java", other)])).is_empty());
    for (path, source) in [("Note.java", qualified), ("Note.java", wildcard), ("Note.kt", alias)] {
        assert_eq!(tables(&jpa(&[(path, source)])), ["table:/Note"], "{source}");
        assert!(declares_entity(path, source), "{source}");
    }
    assert!(!declares_entity("Note.java", other));
    assert!(!declares_entity("Note.java", "// @Entity jakarta.persistence\nclass Note {}"));
}

#[test]
fn kotlin_nullability_follows_the_jvm_fields_hibernate_reads() {
    let source = r#"
        import jakarta.persistence.*
        import jakarta.validation.constraints.NotNull
        @Entity class Visit(
            @Id var id: Long = 0,
            var weight: Double? = null,
            var count: Int = 0,
            var note: String = "",
            @NotNull var ignored: String? = null,
            @field:NotNull var checked: String? = null,
        ) {
            @NotNull var body: String? = null
        }"#;
    assert_eq!(
        columns(&jpa(&[("Visit.kt", source)]), "table:/Visit"),
        [
            "id* Long",
            "weight Double?",
            "count Int",
            "note String?",
            "ignored String?",
            "checked String",
            "body String"
        ]
    );
}

#[test]
fn entity_names_and_namespaces_name_tables_and_their_join_tables() {
    let source = r#"
        import jakarta.persistence.*;
        import java.util.*;
        @Entity(name = "Author") @Table(schema = "library", catalog = "main") class Writer {
            @Id Long id;
            @ManyToMany Set<Book> books;
            @OneToMany List<Prize> prizes;
        }
        @Entity class Book { @Id @Column(name = "isbn") String code; @ManyToMany(mappedBy = "books") Set<Writer> authors; }
        @Entity class Prize { @Id Long id; }"#;
    let extraction = jpa(&[("Writer.java", source)]);
    assert_eq!(
        tables(&extraction),
        [
            "table:main.library/Author",
            "table:/Book",
            "table:/Prize",
            "table:/Author_Book",
            "table:/Author_Prize"
        ]
    );
    // The owner's join column is named for the inverse side's attribute when there is one.
    assert_eq!(
        columns(&extraction, "table:/Author_Book"),
        ["authors_id* Long", "books_isbn* String"]
    );
    assert_eq!(
        constraints(&extraction, "table:/Author_Book"),
        [
            "primary-key [\"authors_id\",\"books_isbn\"]",
            "foreign-key [\"authors_id\"] -> table:main.library/Author [\"id\"]",
            "foreign-key [\"books_isbn\"] -> table:/Book [\"isbn\"]",
        ]
    );
    // A unidirectional one-to-many's join table: a list has no key, and each target appears once.
    assert_eq!(columns(&extraction, "table:/Author_Prize"), ["Author_id Long", "prizes_id Long"]);
    assert!(constraints(&extraction, "table:/Author_Prize").contains(&"unique [\"prizes_id\"]".to_owned()));
    // Spring Boot names a join table for the owning attribute; a join table is in the default schema unless it names one.
    let spring = schema(&[("Writer.java", source)], "spring-boot");
    assert!(tables(&spring).contains(&"table:/author_books".to_owned()), "{:?}", tables(&spring));
}

#[test]
fn composite_and_derived_identifiers_key_their_tables() {
    let source = r#"
        import jakarta.persistence.*;
        @Embeddable class LineId { Long orderId; @Column(name = "line_no") int number; }
        @Entity class Purchase { @Id Long id; }
        @Entity class Line {
            @EmbeddedId @AttributeOverride(name = "orderId", column = @Column(name = "purchase_id")) LineId key;
            String sku;
        }
        @Entity @IdClass(SlotKey.class) class Slot { @Id String room; @Id int hour; }
        @Entity class Receipt { @Id @OneToOne @JoinColumn(name = "purchase_id") Purchase purchase; String total; }
        @Entity class Note { @Id Long id; @ManyToOne Line<?> line; @ManyToOne @JoinColumn(name = "receipt", referencedColumnName = "purchase_id") Receipt receipt; }"#;
    let extraction = jpa(&[("Model.java", source)]);
    assert_eq!(
        columns(&extraction, "table:/Line"),
        ["purchase_id* Long", "line_no* int", "sku String?"]
    );
    assert_eq!(columns(&extraction, "table:/Slot"), ["room* String", "hour* int"]);
    assert_eq!(columns(&extraction, "table:/Receipt"), ["total String?", "purchase_id* Long"]);
    assert_eq!(
        constraints(&extraction, "table:/Receipt"),
        [
            "primary-key [\"purchase_id\"]",
            "foreign-key [\"purchase_id\"] -> table:/Purchase [\"id\"]"
        ]
    );
    // A foreign key to a composite key has a column for each of its columns.
    assert_eq!(
        columns(&extraction, "table:/Note"),
        ["id* Long", "line_purchase_id Long?", "line_line_no int?", "receipt Long?"]
    );
}

#[test]
fn inheritance_strategies_shape_tables() {
    let source = r#"
        import jakarta.persistence.*;
        @Entity @Inheritance(strategy = InheritanceType.TABLE_PER_CLASS) abstract class Account { @Id Long id; String owner; }
        @Entity class Savings extends Account { double rate; }
        @Entity class Checking extends Account { }
        @Entity class Vehicle { @Id Long id; }
        @Entity class Car extends Vehicle { int seats; }"#;
    let extraction = jpa(&[("Model.java", source)]);
    assert_eq!(tables(&extraction), ["table:/Savings", "table:/Checking", "table:/Vehicle"]);
    assert_eq!(columns(&extraction, "table:/Savings"), ["id* Long", "owner String?", "rate double"]);
    assert_eq!(columns(&extraction, "table:/Vehicle"), ["id* Long", "DTYPE String", "seats int?"]);
}

#[test]
fn indexes_constants_and_hibernate_extras_are_read() {
    let constants = "package app.db\nobject Names { const val TABLE = \"ledger_\" + SUFFIX }\nconst val SUFFIX = \"entries\"\n";
    let source = r#"
        package app.model
        import app.db.Names
        import jakarta.persistence.*
        import org.hibernate.annotations.ColumnDefault
        import org.hibernate.annotations.OnDelete
        import org.hibernate.annotations.OnDeleteAction
        @Entity
        @Table(name = Names.TABLE, indexes = [Index(name = "ix_recent", columnList = "posted_on DESC, amount", unique = true)])
        class Entry(
            @Id val id: Long = 0,
            @Column(name = "posted_on") @ColumnDefault("now()") val postedOn: java.time.LocalDate? = null,
            val amount: Long = 0,
            @ManyToOne @OnDelete(action = OnDeleteAction.CASCADE)
            @JoinColumn(foreignKey = ForeignKey(name = "fk_entry_book")) val book: Book? = null,
        )
        @Entity class Book(@Id val id: Long = 0)"#;
    let extraction = jpa(&[("db/Names.kt", constants), ("model/Entry.kt", source)]);
    let table = "table:/ledger_entries";
    let index = of_kind(&extraction, "constraint").find(|c| c["label"] == "ix_recent").unwrap();
    assert_eq!(
        index["data"],
        json!({"table": table, "type": "unique", "columns": ["posted_on", "amount"], "databaseName": "ix_recent",
            "orders": ["desc", "asc"], "index": true})
    );
    let foreign = of_kind(&extraction, "constraint")
        .find(|c| c["data"]["type"] == "foreign-key")
        .unwrap();
    assert_eq!(
        (&foreign["data"]["databaseName"], &foreign["data"]["onDelete"]),
        (&json!("fk_entry_book"), &json!("CASCADE"))
    );
    let posted = of_kind(&extraction, "column").find(|c| c["label"] == "posted_on").unwrap();
    assert_eq!(posted["data"]["default"], "now()");
}

#[test]
fn unresolved_constants_and_targets_are_reported_not_guessed() {
    let source = "import jakarta.persistence.*;\n@Entity @Table(name = Missing.NAME) class Item { @Id Long id; @ManyToOne Vendor vendor; }";
    let extraction = jpa(&[("Item.java", source)]);
    assert_eq!(tables(&extraction), ["table:/Item"]);
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!([
            "Item.java:2: the value of name isn't a constant declared in the scanned sources",
            "Item.java:2: vendor's target Vendor isn't an entity in the scanned sources",
        ])
    );
}

#[test]
fn snake_case_follows_hibernate() {
    for (name, expected) in [
        ("orderLine", "order_line"),
        ("OrderLine", "order_line"),
        ("HTTPServer", "httpserver"),
        ("address2Line", "address2_line"),
        ("owner.firstName", "owner_first_name"),
        ("already_snake", "already_snake"),
    ] {
        assert_eq!(snake_case(name), expected, "{name}");
    }
    let quoted = r#"import jakarta.persistence.*; @Entity @Table(name = "\"OrderLine\"") class OrderLine { @Id Long lineId; }"#;
    let extraction = schema(&[("OrderLine.java", quoted)], "spring-boot");
    assert_eq!(tables(&extraction), ["table:/OrderLine"]);
    assert_eq!(columns(&extraction, "table:/OrderLine"), ["line_id* Long"]);
}

#[test]
fn test_source_sets_are_left_out_of_discovery() {
    use crate::sources::test_source;
    assert!(test_source("src/test/java/clinic/OwnerFixture.java"));
    assert!(test_source("app/src/integrationTest/kotlin/Seed.kt"));
    assert!(test_source("tests/Entities.java"));
    assert!(!test_source("src/main/java/clinic/Owner.java"));
    assert!(!test_source("src/main/java/contest/Entry.java"));
    assert!(!test_source("OwnerTest.java"));
}
