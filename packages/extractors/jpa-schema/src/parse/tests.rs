use super::parse;
use crate::syntax::{Arg, Expr, Kind, TypeDecl, Unit};

fn java(source: &str) -> Unit {
    parse(source, "Source.java", false).unwrap()
}

fn kotlin(source: &str) -> Unit {
    parse(source, "Source.kt", true).unwrap()
}

fn fields(decl: &TypeDecl) -> Vec<(&str, String)> {
    decl.fields
        .iter()
        .map(|field| (field.name.as_str(), field.ty.as_ref().map(|ty| ty.display()).unwrap_or_default()))
        .collect()
}

#[test]
fn java_fields_are_read_and_members_with_bodies_skipped() {
    let unit = java(
        r#"package a.b;
        import static java.util.Map.entry;
        import jakarta.persistence.*;
        @Entity public class Owner<T extends Comparable<T>> extends Base<T> implements Named, Serializable {
            private static final String TABLE = "own" + "ers";
            @Column(name = TABLE) private Map<String, List<Integer>> scores = new HashMap<String, List<Integer>>(), other;
            int counts[], total = compute(1, 2);
            Runnable task = () -> { int ignored = 1; };
            List<String> names = new ArrayList<>() {{ add("x"); }};
            static { int notAField; }
            public Owner(String name) { this.name = name; }
            @Override public <R> R visit(Visitor<R> visitor) throws IOException { return null; }
            record Point(@Column(name = "x") int x, int y) implements Shape {}
            enum Level { LOW, HIGH { int weight() { return 2; } }; int weight() { return 1; } }
            @interface Marker { String value() default "{"; }
        }"#,
    );
    assert_eq!(unit.package, "a.b");
    assert_eq!(unit.imports.len(), 2);
    assert!(unit.imports[1].wildcard);
    let owner = &unit.types[0];
    assert_eq!(owner.supertypes[0].0.display(), "Base<T>");
    assert!(owner.supertypes[0].1);
    assert_eq!(
        fields(owner),
        [
            ("TABLE", "String".to_owned()),
            ("scores", "Map<String, List<Integer>>".to_owned()),
            ("other", "Map<String, List<Integer>>".to_owned()),
            ("counts", "int[]".to_owned()),
            ("total", "int".to_owned()),
            ("task", "Runnable".to_owned()),
            ("names", "List<String>".to_owned()),
        ]
    );
    assert_eq!(
        owner.fields[0].value,
        Some(Expr::Concat(vec![Expr::Str("own".into()), Expr::Str("ers".into())]))
    );
    assert_eq!(owner.fields[1].annotations[0].args[0].value, Expr::Path(vec!["TABLE".into()]));
    let nested: Vec<(&str, Kind)> = owner.nested.iter().map(|n| (n.name.as_str(), n.kind)).collect();
    assert_eq!(
        nested,
        [("Point", Kind::Record), ("Level", Kind::Enum), ("Marker", Kind::AnnotationType)]
    );
    assert_eq!(fields(&owner.nested[0]), [("x", "int".to_owned()), ("y", "int".to_owned())]);
    assert_eq!(owner.nested[1].constants, ["LOW", "HIGH"]);
}

#[test]
fn annotation_arguments_hold_constants_arrays_classes_and_nested_annotations() {
    let unit = java(
        r#"@Table(name = "t", indexes = { @Index(columnList = "a, b DESC"), @jakarta.persistence.Index(columnList = "c") },
                 uniqueConstraints = @UniqueConstraint(columnNames = {"a", "b"}))
           @Other(Owner.class) @Size(min = -1, max = 0x10) @Flags({true, false})
           class T {}"#,
    );
    let annotations = &unit.types[0].annotations;
    let Expr::Array(indexes) = &annotations[0].args[1].value else {
        panic!()
    };
    assert_eq!(indexes.len(), 2);
    let Expr::Annotation(index) = &indexes[1] else { panic!() };
    assert_eq!(index.name, "jakarta.persistence.Index");
    assert_eq!(
        annotations[1].args,
        [Arg {
            name: None,
            value: Expr::Class(vec!["Owner".into()])
        }]
    );
    assert_eq!(annotations[2].args[0].value, Expr::Num("-1".into()));
    assert_eq!(annotations[3].args[0].value, Expr::Array(vec![Expr::Bool(true), Expr::Bool(false)]));
}

#[test]
fn kotlin_properties_with_backing_fields_are_read() {
    let unit = kotlin(
        r#"@file:JvmName("Model")
        package a.b
        import jakarta.persistence.Entity as JpaEntity
        const val PREFIX = "app_"
        @JpaEntity
        data class Owner @Inject constructor(
            @Id @GeneratedValue var id: Long? = null,
            @field:[Column(name = "n") NotNull] val name: String = "",
            label: String = listOf("a", "b").joinToString(),
            private vararg val tags: String,
        ) : Base(), Named by Delegate {
            var score = 0L
            lateinit var owner: Owner
            val computed: Int
                get() = 1
            val lazyValue by lazy { 1 }
            val String.extension: Int get() = length
            private var hidden: MutableList<Pet?> = mutableListOf()
                private set
            fun visit() { val local = 1 }
            init { var notAField = 2 }
            val handler = object : Runnable { override fun run() {} }
            companion object { const val TABLE = PREFIX + "owners" }
        }
        class Bare(val x: Int)
        enum class Level(val weight: Int) { LOW(1), HIGH(2); fun next() = HIGH }
        fun interface Visitor { fun visit() }"#,
    );
    assert_eq!(unit.package, "a.b");
    assert_eq!(unit.imports[0].alias.as_deref(), Some("JpaEntity"));
    assert_eq!(unit.properties[0].value, Some(Expr::Str("app_".into())));
    let owner = &unit.types[0];
    assert_eq!(
        owner
            .supertypes
            .iter()
            .map(|(ty, constructed)| (ty.display(), *constructed))
            .collect::<Vec<_>>(),
        [("Base".to_owned(), true), ("Named".to_owned(), false)]
    );
    assert_eq!(
        fields(owner),
        [
            ("id", "Long".to_owned()),
            ("name", "String".to_owned()),
            ("tags", "String".to_owned()),
            ("score", "Long".to_owned()),
            ("owner", "Owner".to_owned()),
            ("hidden", "MutableList<Pet>".to_owned()),
            ("handler", String::new()),
        ]
    );
    assert!(owner.fields[0].ty.as_ref().unwrap().nullable && owner.fields[0].parameter);
    let targets: Vec<(Option<&str>, &str)> = owner.fields[1]
        .annotations
        .iter()
        .map(|a| (a.target.as_deref(), a.name.as_str()))
        .collect();
    assert_eq!(targets, [(Some("field"), "Column"), (Some("field"), "NotNull")]);
    let companion = &owner.nested[0];
    assert_eq!((companion.name.as_str(), companion.kind), ("Companion", Kind::Object));
    assert_eq!(fields(&unit.types[1]), [("x", "Int".to_owned())]);
    assert_eq!(unit.types[2].constants, ["LOW", "HIGH"]);
    assert_eq!(unit.types[3].kind, Kind::Interface);
}

#[test]
fn malformed_declarations_fail_with_their_line() {
    let error = parse("class A {\n  int x = (1;\n}", "A.java", false).unwrap_err().to_string();
    assert!(error.contains("A.java at line"), "{error}");
    let error = parse("class A {\n  int x;\n", "A.java", false).unwrap_err().to_string();
    assert!(error.contains("unclosed declaration of A"), "{error}");
}

#[test]
fn explicit_type_arguments_in_initializers_and_defaults_are_one_unit() {
    let unit =
        java("class A { Map<String, String> cache = Collections.<String, String>emptyMap(), other; boolean less = 1 < 2, more = 3 > 2; }");
    assert_eq!(
        unit.types[0].fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["cache", "other", "less", "more"]
    );
    let unit =
        kotlin("class B(var labels: MutableMap<String, String> = mutableMapOf<String, String>(), val ok: Boolean = 1 < 2, val n: Int = 3)");
    assert_eq!(
        unit.types[0].fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["labels", "ok", "n"]
    );
    let unit = kotlin("@Tag(names = listOf<String>(\"a\", \"b\"), size = 2) class C");
    assert_eq!(unit.types[0].annotations[0].args.len(), 2);
}

#[test]
fn compact_record_constructors_are_skipped() {
    let unit = java(
        "@Embeddable record Coordinates(double lat, double lon) { Coordinates { if (lat > 90) throw new IllegalArgumentException(); } static int count; }",
    );
    assert_eq!(
        fields(&unit.types[0]),
        [
            ("lat", "double".to_owned()),
            ("lon", "double".to_owned()),
            ("count", "int".to_owned())
        ]
    );
}
