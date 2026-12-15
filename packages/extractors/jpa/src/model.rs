//! The physical schema a mapping produces: tables with their columns, keys and
//! foreign keys, and the enums columns store.

use std::collections::BTreeMap;

/// Where something is declared: a source file (by index) and line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub file: usize,
    pub line: usize,
}

/// A table's identity: its namespace (schema, qualified by catalog) and name.
pub type TableKey = (Option<String>, String);

#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    /// The Java or Kotlin type, as written.
    pub ty: String,
    /// `@Column(columnDefinition)`, verbatim.
    pub definition: Option<String>,
    pub nullable: bool,
    pub length: Option<i64>,
    pub precision: Option<i64>,
    pub scale: Option<i64>,
    /// `@GeneratedValue`'s strategy.
    pub generated: Option<String>,
    /// `@Enumerated`'s storage, `ORDINAL` or `STRING`, for an enum.
    pub enumerated: Option<String>,
    /// The qualified name of the scanned enum the column stores.
    pub enumeration: Option<String>,
    /// Hibernate's `@ColumnDefault`, verbatim.
    pub default: Option<String>,
    pub version: bool,
    pub lob: bool,
    pub discriminator: bool,
    pub span: Span,
}

impl Column {
    pub fn new(name: String, ty: String, span: Span) -> Self {
        Column {
            name,
            ty,
            definition: None,
            nullable: true,
            length: None,
            precision: None,
            scale: None,
            generated: None,
            enumerated: None,
            enumeration: None,
            default: None,
            version: false,
            lob: false,
            discriminator: false,
            span,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Primary,
    Unique,
    Index,
}

impl KeyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyKind::Primary => "primary-key",
            KeyKind::Unique => "unique",
            KeyKind::Index => "index",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Key {
    pub kind: KeyKind,
    pub name: Option<String>,
    pub columns: Vec<String>,
    /// Each column's declared order, `asc` or `desc`, when any declares one.
    pub orders: Option<Vec<String>>,
    /// Whether it was declared as a unique `@Index` rather than a unique constraint.
    pub index: bool,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Foreign {
    pub columns: Vec<String>,
    pub target: TableKey,
    pub references: Vec<String>,
    pub name: Option<String>,
    pub on_delete: Option<String>,
    pub span: Span,
}

/// Why a table exists: an entity's, a join table or an element collection's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Entity,
    JoinTable,
    CollectionTable,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub key: TableKey,
    pub origin: Origin,
    pub columns: Vec<Column>,
    pub keys: Vec<Key>,
    pub foreign: Vec<Foreign>,
    pub span: Span,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|column| column.name == name)
    }

    /// Adds a column, unless one of that name is there already: two attributes may
    /// map one column (a foreign key's, read-only beside its relationship).
    pub fn add(&mut self, column: Column) {
        if self.column(&column.name).is_none() {
            self.columns.push(column);
        }
    }

    /// Adds a key, unless an equal one is there already.
    pub fn add_key(&mut self, key: Key) {
        let same = |other: &Key| other.kind == key.kind && other.columns == key.columns && other.name == key.name;
        if !self.keys.iter().any(same) {
            self.keys.push(key);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enumeration {
    pub name: String,
    pub values: Vec<String>,
    pub span: Span,
}

#[derive(Default)]
pub struct Schema {
    pub tables: Vec<Table>,
    pub enums: BTreeMap<String, Enumeration>,
    /// What the mapping names but the scanned sources don't resolve, in words.
    pub unresolved: Vec<String>,
}

impl Schema {
    pub fn table(&self, key: &TableKey) -> Option<&Table> {
        self.tables.iter().find(|table| &table.key == key)
    }

    pub fn table_mut(&mut self, key: &TableKey) -> Option<&mut Table> {
        self.tables.iter_mut().find(|table| &table.key == key)
    }

    /// The table `key`, created when it doesn't exist yet.
    pub fn ensure(&mut self, key: &TableKey, origin: Origin, span: Span) -> &mut Table {
        let position = match self.tables.iter().position(|table| &table.key == key) {
            Some(position) => position,
            None => {
                self.tables.push(Table {
                    key: key.clone(),
                    origin,
                    columns: Vec::new(),
                    keys: Vec::new(),
                    foreign: Vec::new(),
                    span,
                });
                self.tables.len() - 1
            }
        };
        &mut self.tables[position]
    }
}
