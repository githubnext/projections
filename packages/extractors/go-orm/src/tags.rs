//! A field's struct tag, as each ORM reads its own key: `xorm:"pk autoincr VARCHAR(255) NOT NULL UNIQUE(s)"`, or
//! `gorm:"column:name;type:varchar(100);primaryKey;uniqueIndex:idx"`.

use crate::read::Orm;

/// What a field's tag says about its column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    /// `-`: not stored.
    pub skip: bool,
    /// xorm's `extends`, GORM's `embedded`: an embedded struct whose fields are this table's.
    pub embed: bool,
    /// GORM's `embeddedPrefix`.
    pub prefix: Option<String>,
    /// The column's name, when the tag sets it.
    pub name: Option<String>,
    /// The column's database type, when the tag sets it (`VARCHAR(255)`).
    pub sql_type: Option<String>,
    pub primary_key: bool,
    pub auto_increment: bool,
    /// `NOT NULL` is `Some(false)`, `NULL` `Some(true)`.
    pub nullable: Option<bool>,
    pub default: Option<String>,
    /// The indexes it is in: a name when the tag names one (columns sharing a name are one index), and whether
    /// each is unique.
    pub indexes: Vec<(Option<String>, bool)>,
    /// What the ORM writes into it itself: `created`, `updated`, `deleted` or `version`.
    pub role: Option<&'static str>,
    /// GORM's `foreignKey`, `references` and `many2many`.
    pub foreign_key: Option<String>,
    pub references: Option<String>,
    pub many_to_many: Option<String>,
    /// GORM's `serializer:name` (or `json`): the field's value is stored encoded in its one column.
    pub serializer: Option<String>,
}

impl Spec {
    /// Whether the tag gives the column its own data type (GORM's `type:` or a serializer): GORM then stores the
    /// field in that column, never reading it as an association.
    pub fn typed(&self) -> bool {
        self.sql_type.is_some() || self.serializer.is_some()
    }
}

/// The value of `key` in a struct tag, as Go's `reflect.StructTag.Get` reads it: its quoted text, unquoted.
pub fn value(tag: &str, key: &str) -> Option<String> {
    let mut rest = tag.trim_start();
    while !rest.is_empty() {
        let colon = rest.find(':')?;
        let name = &rest[..colon];
        let quoted = rest[colon + 1..].strip_prefix('"')?;
        let mut end = 0;
        let bytes = quoted.as_bytes();
        while end < bytes.len() && bytes[end] != b'"' {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        let found = &quoted[..end.min(quoted.len())];
        if name == key {
            return Some(crate::lex::unquote(found));
        }
        rest = quoted.get(end + 1..).unwrap_or("").trim_start();
    }
    None
}

/// The ORM a tag is written for: the first of `xorm` and `gorm` it has a key for.
pub fn orm_of(tag: &str) -> Option<Orm> {
    if value(tag, "gorm").is_some() {
        Some(Orm::Gorm)
    } else if value(tag, "xorm").is_some() {
        Some(Orm::Xorm)
    } else {
        None
    }
}

/// What a field's struct `tag` declares to `orm`: its column name, type, keys, indexes and association settings.
pub fn spec(tag: Option<&str>, orm: Orm) -> Spec {
    let Some(tag) = tag else {
        return Spec::default();
    };
    match orm {
        Orm::Xorm => value(tag, "xorm").map_or_else(Spec::default, |text| xorm(&text)),
        Orm::Gorm => value(tag, "gorm").map_or_else(Spec::default, |text| gorm(&text)),
    }
}

/// xorm's words: a quoted `'name'`, keywords (case-insensitive), `NAME(argument)` forms, and anything else a SQL type.
fn xorm(tag: &str) -> Spec {
    let mut spec = Spec::default();
    let words = xorm_words(tag);
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        let (head, argument) = match word.split_once('(') {
            Some((head, rest)) => (
                head.to_ascii_lowercase(),
                Some(rest.trim_end_matches(')').trim_matches('\'').to_owned()),
            ),
            None => (word.to_ascii_lowercase(), None),
        };
        match head.as_str() {
            "-" => spec.skip = true,
            "<-" | "->" => {}
            "pk" => spec.primary_key = true,
            "autoincr" => spec.auto_increment = true,
            "notnull" => spec.nullable = Some(false),
            "null" => spec.nullable = Some(true),
            "not" if words.get(index + 1).is_some_and(|next| next.eq_ignore_ascii_case("null")) => {
                spec.nullable = Some(false);
                index += 1;
            }
            "unique" => spec.indexes.push((argument.filter(|name| !name.is_empty()), true)),
            "index" => spec.indexes.push((argument.filter(|name| !name.is_empty()), false)),
            "default" => {
                spec.default = words.get(index + 1).map(|value| value.trim_matches('\'').to_owned());
                index += 1;
            }
            "created" => spec.role = Some("created"),
            "updated" => spec.role = Some("updated"),
            "deleted" => spec.role = Some("deleted"),
            "version" => spec.role = Some("version"),
            "extends" => spec.embed = true,
            "json" | "comment" | "cache" | "nocache" | "utc" | "local" | "unsigned" => {}
            _ if word.starts_with('\'') => spec.name = Some(word.trim_matches('\'').to_owned()),
            _ => spec.sql_type = Some(spec.sql_type.map_or_else(|| word.clone(), |sql| format!("{sql} {word}"))),
        }
        index += 1;
    }
    spec
}

/// An xorm tag's words: split at spaces, outside parentheses and quotes.
fn xorm_words(tag: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let (mut depth, mut quoted) = (0usize, false);
    for character in tag.chars() {
        match character {
            '\'' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth = depth.saturating_sub(1),
            _ => {}
        }
        if character.is_whitespace() && depth == 0 && !quoted {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
        } else {
            current.push(character);
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// GORM's settings: `;`-separated, each `key` or `key:value`, keys case-insensitive.
fn gorm(tag: &str) -> Spec {
    let mut spec = Spec::default();
    for setting in tag.split(';').map(str::trim).filter(|setting| !setting.is_empty()) {
        let (key, value) = setting
            .split_once(':')
            .map_or((setting, None), |(key, value)| (key, Some(value.trim())));
        let value = value.filter(|value| !value.is_empty()).map(str::to_owned);
        match key.trim().to_ascii_lowercase().replace(['_', ' '], "").as_str() {
            "-" => spec.skip = true,
            "column" => spec.name = value,
            "type" => spec.sql_type = value,
            "primarykey" => spec.primary_key = true,
            "autoincrement" => spec.auto_increment = value.as_deref() != Some("false"),
            "notnull" => spec.nullable = Some(false),
            "default" => spec.default = value,
            "unique" => spec.indexes.push((None, true)),
            "index" | "uniqueindex" => {
                let unique_index = key.trim().eq_ignore_ascii_case("uniqueIndex");
                let (name, options) = value.as_deref().map_or((None, ""), |value| {
                    value
                        .split_once(',')
                        .map_or((Some(value), ""), |(name, options)| (Some(name), options))
                });
                let unique = unique_index || options.split(',').any(|option| option.trim().eq_ignore_ascii_case("unique"));
                spec.indexes.push((name.filter(|name| !name.is_empty()).map(str::to_owned), unique));
            }
            "embedded" => spec.embed = true,
            "embeddedprefix" => spec.prefix = value,
            "autocreatetime" => spec.role = Some("created"),
            "autoupdatetime" => spec.role = Some("updated"),
            "foreignkey" => spec.foreign_key = value,
            "references" => spec.references = value,
            "many2many" => spec.many_to_many = value,
            "serializer" => spec.serializer = value,
            "json" => spec.serializer = Some(value.unwrap_or_else(|| "json".to_owned())),
            _ => {}
        }
    }
    spec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xorm_tags() {
        let spec = spec(
            Some("xorm:\"VARCHAR(255) UNIQUE(owner_name) NOT NULL DEFAULT 0\" json:\"x\""),
            Orm::Xorm,
        );
        assert_eq!(spec.sql_type.as_deref(), Some("VARCHAR(255)"));
        assert_eq!(spec.indexes, [(Some("owner_name".to_owned()), true)]);
        assert_eq!((spec.nullable, spec.default.as_deref()), (Some(false), Some("0")));
        let key = super::spec(Some("xorm:\"pk autoincr\""), Orm::Xorm);
        assert!(key.primary_key && key.auto_increment);
        assert!(super::spec(Some("xorm:\"-\""), Orm::Xorm).skip);
        let named = super::spec(Some("xorm:\"'lower_name' INDEX created\""), Orm::Xorm);
        assert_eq!((named.name.as_deref(), named.role), (Some("lower_name"), Some("created")));
        assert_eq!(named.indexes, [(None, false)]);
        assert!(super::spec(Some("xorm:\"extends\""), Orm::Xorm).embed);
    }

    #[test]
    fn gorm_tags() {
        let spec = spec(
            Some("gorm:\"column:sku;type:varchar(64);not null;uniqueIndex:idx_sku\" json:\"sku\""),
            Orm::Gorm,
        );
        assert_eq!((spec.name.as_deref(), spec.sql_type.as_deref()), (Some("sku"), Some("varchar(64)")));
        assert_eq!(
            (spec.nullable, spec.indexes.clone()),
            (Some(false), vec![(Some("idx_sku".to_owned()), true)])
        );
        let index = super::spec(Some("gorm:\"index:idx_owner,unique\""), Orm::Gorm);
        assert_eq!(index.indexes, [(Some("idx_owner".to_owned()), true)]);
        let association = super::spec(Some("gorm:\"foreignKey:OwnerID;references:ID\""), Orm::Gorm);
        assert_eq!(
            (association.foreign_key.as_deref(), association.references.as_deref()),
            (Some("OwnerID"), Some("ID"))
        );
        // A type or a serializer stores the field in one column.
        assert!(super::spec(Some("gorm:\"serializer:json\""), Orm::Gorm).typed());
        assert!(super::spec(Some("gorm:\"json\""), Orm::Gorm).typed());
        assert!(super::spec(Some("gorm:\"type:jsonb\""), Orm::Gorm).typed());
        assert!(!association.typed());
        assert_eq!(orm_of("gorm:\"primaryKey\""), Some(Orm::Gorm));
        assert_eq!(orm_of("json:\"x\""), None);
        // A quoted value's escapes are decoded, as Go's StructTag.Get does.
        assert_eq!(
            super::spec(Some(r#"gorm:"column:user\u005fid""#), Orm::Gorm).name.as_deref(),
            Some("user_id")
        );
    }
}
