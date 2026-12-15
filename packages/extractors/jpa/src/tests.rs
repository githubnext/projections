use super::{Naming, declares_entity, extract_sources};
use crate::naming::snake_case;
use serde_json::{Value, json};

fn schema(files: &[(&str, &str)], naming: &str) -> Value {
    let sources: Vec<(String, String)> = files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    let naming = Naming::from_input(Some(&json!(naming))).unwrap();
    extract_sources(&sources, &naming).unwrap()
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
            "Item.java:2: the value of name isn't a constant this reader evaluates from the scanned sources",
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

/// A column's data by table and name.
fn column(extraction: &Value, table: &str, name: &str) -> Value {
    of_kind(extraction, "column")
        .find(|c| c["data"]["table"] == table && c["label"] == name)
        .unwrap_or_else(|| panic!("no {table} {name}: {:?}", columns(extraction, table)))["data"]
        .clone()
}

#[test]
fn an_explicit_import_decides_a_name_the_sources_dont_declare() {
    let order = "package shop;\nimport jakarta.persistence.*;\nimport external.Vendor;\n@Entity class Order { @Id Long id; @ManyToOne Vendor vendor; }";
    let vendor = "package shop;\nimport jakarta.persistence.*;\n@Entity class Vendor { @Id Long id; }";
    let extraction = jpa(&[("shop/Order.java", order), ("shop/Vendor.java", vendor)]);
    assert_eq!(columns(&extraction, "table:/Order"), ["id* Long"]);
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!(["shop/Order.java:4: vendor's target Vendor isn't an entity in the scanned sources"])
    );
}

#[test]
fn constants_resolve_across_files_and_evaluate_as_the_languages_do() {
    let names = "package shop\nconst val TABLE = \"orders\"\nconst val NEGATIVE = -0x1F\nconst val UPPER = 0X1E\ntypealias WideId = Long\nconst val WIDE: WideId = 2147483647\n";
    let order = "package shop\nimport jakarta.persistence.*\n@Entity @Table(name = TABLE) class Order(@Id val id: Long = 0)\n";
    // An inferred hexadecimal `Int`, whatever its sign or prefix's case, is an integer.
    let line = "package shop\nimport jakarta.persistence.*\n@Entity @Table(name = \"l\" + NEGATIVE + \"_\" + UPPER) class Line(@Id val id: Long = 0)\n";
    // A `Long` through a `typealias`, which isn't resolved, doesn't wrap at 32 bits.
    let item = "package shop\nimport jakarta.persistence.*\n@Entity @Table(name = \"i\" + (WIDE + 1)) class Item(@Id val id: Long = 0)\n";
    let files = [
        ("shop/Names.kt", names),
        ("shop/Order.kt", order),
        ("shop/Line.kt", line),
        ("shop/Item.kt", item),
    ];
    assert_eq!(tables(&jpa(&files)), ["table:/orders", "table:/l-31_30", "table:/i2147483648"]);
    let tables_java = "package billing;\npublic final class Tables { public static final String PAYMENTS = \"payments\"; static final int WIDTH = 0x10; static final long WIDE = 2147483647; }";
    let payment = r#"package billing;
        import static billing.Tables.*;
        import jakarta.persistence.*;
        @Entity @Table(name = PAYMENTS) class Payment {
            @Id Long id;
            @Column(name = "code_" + (1 + 2), length = WIDTH + 4) String code;
            @Column(name = "v" + 1 + 2) String version;
            @Column(name = "ratio_" + 1.5) String ratio;
            @Column(name = "w" + (0x80000000 + -1)) String wrapped;
            @Column(name = "l" + (WIDE + 1)) String widened;
        }"#;
    let extraction = jpa(&[("billing/Tables.java", tables_java), ("billing/Payment.java", payment)]);
    assert_eq!(tables(&extraction), ["table:/payments"]);
    assert_eq!(column(&extraction, "table:/payments", "code_3")["length"], 20);
    column(&extraction, "table:/payments", "v12");
    // An `int` sum wraps at 32 bits, as Java's does.
    column(&extraction, "table:/payments", "w2147483647");
    // A `long` field widens the `int` it holds.
    column(&extraction, "table:/payments", "l2147483648");
    // A floating-point operand isn't evaluated: the default name stays, and the argument is reported.
    column(&extraction, "table:/payments", "ratio");
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!(["billing/Payment.java:8: the value of name isn't a constant this reader evaluates from the scanned sources"])
    );
}

#[test]
fn integer_arguments_read_every_radix_and_flags_read_constants() {
    let source = r#"
        import jakarta.persistence.*;
        @Entity class Part {
            static final boolean REQUIRED = false;
            static final boolean UNIQUE = true;
            @Id Long id;
            @Column(length = 0x100) String hex;
            @Column(length = 010) String octal;
            @Column(length = 0b11) String binary;
            @Column(length = 1_000, nullable = REQUIRED, unique = UNIQUE) String decimal;
            @ManyToOne(optional = REQUIRED) Part parent;
        }"#;
    let extraction = jpa(&[("Part.java", source)]);
    let lengths: Vec<Value> = ["hex", "octal", "binary", "decimal"]
        .iter()
        .map(|name| column(&extraction, "table:/Part", name)["length"].clone())
        .collect();
    assert_eq!(lengths, [json!(256), json!(8), json!(3), json!(1000)]);
    assert_eq!(column(&extraction, "table:/Part", "decimal")["nullable"], false);
    assert!(constraints(&extraction, "table:/Part").contains(&"unique [\"decimal\"]".to_owned()));
    assert_eq!(column(&extraction, "table:/Part", "parent_id")["nullable"], false);
}

#[test]
fn wildcard_imports_resolve_each_annotation_to_the_package_declaring_it() {
    let source = r#"
        import org.hibernate.annotations.*;
        import jakarta.validation.constraints.*;
        import jakarta.persistence.*;
        @Entity class Item {
            @Id Long id;
            @NotNull String name;
            @Formula("price * 2") Long doubled;
            @ColumnDefault("1") Integer quantity;
            @NotNull @ManyToOne Item parent;
        }"#;
    let extraction = jpa(&[("Item.java", source)]);
    assert_eq!(
        columns(&extraction, "table:/Item"),
        ["id* Long", "name String", "quantity Integer?", "parent_id Long"]
    );
    assert_eq!(column(&extraction, "table:/Item", "quantity")["default"], "1");
}

#[test]
fn enums_stored_by_name_keep_a_declared_length() {
    let source = r#"
        import jakarta.persistence.*;
        enum Status { OPEN, CLOSED }
        @Entity class Ticket {
            @Id Long id;
            @Enumerated(EnumType.STRING) @Column(length = 12) Status status;
            @Enumerated(EnumType.STRING) Status previous;
            @Column(length = 12) Status ordinal;
        }"#;
    let extraction = jpa(&[("Ticket.java", source)]);
    let lengths: Vec<Value> = ["status", "previous", "ordinal"]
        .iter()
        .map(|name| column(&extraction, "table:/Ticket", name)["length"].clone())
        .collect();
    assert_eq!(lengths, [json!(12), json!(null), json!(null)]);
}

#[test]
fn only_transient_annotations_that_reach_the_field_drop_it() {
    let source = r#"
        import jakarta.persistence.Entity
        import jakarta.persistence.Id
        import jakarta.persistence.Transient as NotStored
        @Entity class Draft(@Id val id: Long = 0) {
            @NotStored var cache: String? = null
            @Transient var scratch: String? = null
            @get:NotStored var shown: String? = null
            var count = 1 + 2
            var label = "a" + 1
            var ratio = 1 + 2.5
        }"#;
    assert_eq!(
        columns(&jpa(&[("Draft.kt", source)]), "table:/Draft"),
        ["id* Long", "shown String?", "count Int", "label String?", "ratio Double"]
    );
}

#[test]
fn superclasses_the_sources_dont_declare_are_reported() {
    let java =
        "import jakarta.persistence.*;\n@Entity class Order extends AbstractAudited implements java.io.Serializable { @Id Long id; }";
    let kotlin = "import jakarta.persistence.*\n@Entity class Line : Base(), Comparable<Line> { @Id var id: Long = 0 }";
    let extraction = jpa(&[("Order.java", java), ("Line.kt", kotlin)]);
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!([
            "Order.java:2: Order extends AbstractAudited, which the scanned sources don't declare; what it maps isn't read",
            "Line.kt:2: Line extends Base, which the scanned sources don't declare; what it maps isn't read",
        ])
    );
}

#[test]
fn foreign_keys_declared_without_a_constraint_keep_only_their_columns() {
    let source = r#"
        import jakarta.persistence.*;
        import java.util.Set;
        @Entity class Vendor { @Id Long id; }
        @Entity class Order {
            @Id Long id;
            @ManyToOne @JoinColumn(name = "vendor_id", foreignKey = @ForeignKey(ConstraintMode.NO_CONSTRAINT)) Vendor vendor;
            @ManyToOne @JoinColumn(name = "backup_id", foreignKey = @ForeignKey(name = "fk_backup")) Vendor backup;
            @ManyToMany @JoinTable(name = "order_vendors", foreignKey = @ForeignKey(value = ConstraintMode.NO_CONSTRAINT),
                inverseForeignKey = @ForeignKey(name = "fk_vendor")) Set<Vendor> vendors;
        }"#;
    let extraction = jpa(&[("Order.java", source)]);
    assert_eq!(
        columns(&extraction, "table:/Order"),
        ["id* Long", "vendor_id Long?", "backup_id Long?"]
    );
    let foreign: Vec<(String, Value)> = of_kind(&extraction, "constraint")
        .filter(|c| c["data"]["type"] == "foreign-key")
        .map(|c| (c["data"]["columns"].to_string(), c["data"]["databaseName"].clone()))
        .collect();
    assert_eq!(
        foreign,
        [
            ("[\"backup_id\"]".to_owned(), json!("fk_backup")),
            ("[\"vendors_id\"]".to_owned(), json!("fk_vendor"))
        ]
    );
    assert_eq!(columns(&extraction, "table:/order_vendors"), ["Order_id* Long", "vendors_id* Long"]);
}

#[test]
fn embeddable_collection_elements_map_their_relationships_and_declared_keys() {
    let source = r#"
        import jakarta.persistence.*;
        import java.util.List;
        @Embeddable class Line { int quantity; @ManyToOne @JoinColumn(name = "product_ref") Product product; }
        @Entity class Product { @Id Long id; }
        @Entity class Cart {
            @Id Long id;
            @ElementCollection
            @CollectionTable(name = "cart_lines", indexes = @Index(name = "ix_lines_product", columnList = "product_ref"))
            @AssociationOverride(name = "product", joinColumns = @JoinColumn(name = "item_ref"))
            List<Line> lines;
        }"#;
    let extraction = jpa(&[("Cart.java", source)]);
    assert_eq!(
        columns(&extraction, "table:/cart_lines"),
        ["Cart_id Long", "quantity int", "item_ref Long?"]
    );
    assert_eq!(
        constraints(&extraction, "table:/cart_lines"),
        [
            "index [\"product_ref\"]",
            "foreign-key [\"Cart_id\"] -> table:/Cart [\"id\"]",
            "foreign-key [\"item_ref\"] -> table:/Product [\"id\"]",
        ]
    );
}

#[test]
fn named_companions_and_string_templates_hold_constants() {
    let source = r#"
        package shop
        import jakarta.persistence.*
        const val PREFIX = "app_"
        @Entity @Table(name = Order.TABLE) class Order(@Id val id: Long = 0) {
            companion object Names { const val TABLE = "${PREFIX}orders" }
        }
        @Entity @Table(name = "$PREFIX${'$'}lines") class Line(@Id val id: Long = 0, @Column(name = "${PREFIX.lowercase()}x") val x: String = "")
    "#;
    let extraction = jpa(&[("Order.kt", source)]);
    assert_eq!(tables(&extraction), ["table:/app_orders", "table:/app_%24lines"]);
    // A template this reader can't evaluate keeps the default name and is reported.
    column(&extraction, "table:/app_%24lines", "x");
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!(["Order.kt:8: the value of name isn't a constant this reader evaluates from the scanned sources"])
    );
}

#[test]
fn local_annotation_types_take_names_before_wildcard_imports() {
    let local = "package shop;\nimport jakarta.persistence.*;\n@interface Entity {}\n@Entity class Note { @Id Long id; }";
    assert!(tables(&jpa(&[("shop/Note.java", local)])).is_empty());
    assert!(!declares_entity("shop/Note.java", local));
    // An annotation type of the same package, in another scanned file, takes the name too.
    let annotation = "package shop;\npublic @interface Entity {}";
    let note = "package shop;\nimport jakarta.persistence.*;\n@Entity class Note { @Id Long id; }";
    assert!(tables(&jpa(&[("shop/Entity.java", annotation), ("shop/Note.java", note)])).is_empty());
    assert_eq!(tables(&jpa(&[("shop/Note.java", note)])), ["table:/Note"]);
    // A type nested in an unrelated class isn't in scope, and takes nothing; one in an enclosing class is.
    let unrelated = "import jakarta.persistence.*;\n@Entity class Order { @Id Long id; }\nclass Helpers { @interface Entity {} }";
    assert_eq!(tables(&jpa(&[("Order.java", unrelated)])), ["table:/Order"]);
    assert!(declares_entity("Order.java", unrelated));
    let enclosing = "import jakarta.persistence.*;\nclass Outer { @interface Entity {} @Entity static class Inner { @Id Long id; } }";
    assert!(tables(&jpa(&[("Outer.java", enclosing)])).is_empty());
    assert!(!declares_entity("Outer.java", enclosing));
}

#[test]
fn a_join_tables_owner_column_is_named_for_an_inverse_that_maps_back_to_it() {
    let source = r#"
        import jakarta.persistence.*;
        import java.util.Set;
        @Entity class Writer { @Id Long id; @ManyToMany Set<Book> books; }
        @Entity class Reader { @Id Long id; @ManyToMany Set<Book> books; }
        @Entity class Book { @Id Long id; @ManyToMany(mappedBy = "books") Set<Writer> authors; }"#;
    let extraction = jpa(&[("Model.java", source)]);
    assert_eq!(columns(&extraction, "table:/Writer_Book"), ["authors_id* Long", "books_id* Long"]);
    assert_eq!(columns(&extraction, "table:/Reader_Book"), ["Reader_id* Long", "books_id* Long"]);
}

#[test]
fn element_collections_read_target_class_and_key_sets_of_embeddables() {
    let source = r#"
        import jakarta.persistence.*;
        import java.util.*;
        @Embeddable class Address { @Column(nullable = false) String street; int number; }
        @Embeddable class Note { String text; }
        @Entity class Customer {
            @Id Long id;
            @ElementCollection(targetClass = Address.class) List addresses;
            @ElementCollection Set<Address> homes;
            @ElementCollection Set<Note> notes;
        }"#;
    let extraction = jpa(&[("Customer.java", source)]);
    assert_eq!(
        columns(&extraction, "table:/Customer_addresses"),
        ["Customer_id Long", "street String", "number int"]
    );
    assert_eq!(
        columns(&extraction, "table:/Customer_homes"),
        ["Customer_id* Long", "street* String", "number* int"]
    );
    assert_eq!(columns(&extraction, "table:/Customer_notes"), ["Customer_id Long", "text String?"]);
}

#[test]
fn owning_defaults_kotlin_builtins_and_joined_keys_follow_jpa() {
    let source = r#"
        import jakarta.persistence.*;
        @Entity class Badge { @Id Long id; }
        @Entity class Person { @Id Long id; @OneToOne(mappedBy = "") Badge badge; }
        @IdClass(Key.class) @Entity @Inheritance(strategy = InheritanceType.JOINED) class Shape { @Id String a; @Id int b; }
        @Entity
        @PrimaryKeyJoinColumns(value = {
            @PrimaryKeyJoinColumn(name = "b_fk", referencedColumnName = "b"),
            @PrimaryKeyJoinColumn(name = "a_fk", referencedColumnName = "a")
        }, foreignKey = @ForeignKey(name = "fk_circle_shape"))
        class Circle extends Shape { double radius; }
        @Entity @PrimaryKeyJoinColumns(value = {}, foreignKey = @ForeignKey(ConstraintMode.NO_CONSTRAINT))
        class Square extends Shape { }"#;
    let kotlin = "import jakarta.persistence.*\n@Entity class Counter(@Id var id: kotlin.Long = 0, var count: kotlin.Int = 0)";
    let extraction = jpa(&[("Model.java", source), ("Counter.kt", kotlin)]);
    assert_eq!(columns(&extraction, "table:/Person"), ["id* Long", "badge_id Long?"]);
    assert_eq!(columns(&extraction, "table:/Counter"), ["id* kotlin.Long", "count kotlin.Int"]);
    assert_eq!(
        columns(&extraction, "table:/Circle"),
        ["radius double", "a_fk* String", "b_fk* int"]
    );
    let foreign = of_kind(&extraction, "constraint")
        .find(|c| c["data"]["table"] == "table:/Circle" && c["data"]["type"] == "foreign-key")
        .unwrap();
    assert_eq!(
        (
            &foreign["data"]["columns"],
            &foreign["data"]["references"],
            &foreign["data"]["databaseName"]
        ),
        (&json!(["a_fk", "b_fk"]), &json!(["a", "b"]), &json!("fk_circle_shape"))
    );
    assert_eq!(constraints(&extraction, "table:/Square"), ["primary-key [\"a\",\"b\"]"]);
}
