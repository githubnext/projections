//! How the ORMs name tables and columns from Go names, as their own code does: xorm's name mappers
//! (`names.SnakeMapper`, its default, `names.GonicMapper` and `names.SameMapper`), and GORM's default
//! `NamingStrategy` (snake case with common initialisms, tables pluralized unless `SingularTable`).

/// An xorm name mapper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mapper {
    /// `names.SnakeMapper`, xorm's default: an underscore before every capital (`UserID` is `user_i_d`).
    Snake,
    /// `names.GonicMapper`: initialisms stay together (`UserID` is `user_id`, `HTTPServer` is `http_server`).
    Gonic,
    /// `names.SameMapper`: the Go name as it is.
    Same,
}

impl Mapper {
    /// The mapper an xorm mapper type's name (`GonicMapper`) selects; `None` for one this doesn't know.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "SnakeMapper" => Some(Mapper::Snake),
            "GonicMapper" | "LintGonicMapper" => Some(Mapper::Gonic),
            "SameMapper" => Some(Mapper::Same),
            _ => None,
        }
    }

    pub fn map(self, name: &str) -> String {
        match self {
            Mapper::Snake => snake(name),
            Mapper::Gonic => gonic(name),
            Mapper::Same => name.to_owned(),
        }
    }
}

/// xorm's `snakeCasedName`: an underscore before each capital but the first, then lower case.
fn snake(name: &str) -> String {
    let mut text = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 {
            text.push('_');
        }
        text.push(character.to_ascii_lowercase());
    }
    text
}

/// xorm's `gonicCasedName`: an underscore where a word starts, keeping a run of capitals (an initialism) together.
fn gonic(name: &str) -> String {
    let mut text: Vec<char> = Vec::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 && !text.last().is_some_and(char::is_ascii_uppercase) {
            text.push('_');
        }
        if !character.is_ascii_uppercase() && index > 1 {
            let length = text.len();
            if text[length - 1].is_ascii_uppercase() && text[length - 2].is_ascii_uppercase() {
                let last = text[length - 1];
                text[length - 1] = '_';
                text.push(last);
            }
        }
        text.push(character);
    }
    text.into_iter().collect::<String>().to_ascii_lowercase()
}

/// GORM's common initialisms, which its naming writes as one word (`ID` as `Id`), in the order it tries them.
const INITIALISMS: [&str; 33] = [
    "API", "ASCII", "CPU", "CSS", "DNS", "EOF", "GUID", "HTML", "HTTP", "HTTPS", "ID", "IP", "JSON", "LHS", "QPS", "RAM", "RHS", "RPC",
    "SLA", "SMTP", "SSH", "TLS", "TTL", "UID", "UI", "UUID", "URI", "URL", "UTF8", "VM", "XML", "XSRF", "XSS",
];

/// GORM's `toDBName`: initialisms as words, then snake case.
pub fn gorm(name: &str) -> String {
    let value: Vec<u8> = initialisms(name).into_bytes();
    let Some((&last, rest)) = value.split_last() else {
        return String::new();
    };
    let upper = |byte: u8| byte.is_ascii_uppercase();
    let mut text = String::new();
    let mut last_case = false;
    let mut current_case = upper(value[0]);
    for (index, &byte) in rest.iter().enumerate() {
        let next = value[index + 1];
        let (next_case, next_number) = (upper(next), next.is_ascii_digit());
        if current_case {
            if !(last_case && (next_case || next_number)) && index > 0 && value[index - 1] != b'_' && next != b'_' {
                text.push('_');
            }
            text.push(byte.to_ascii_lowercase() as char);
        } else {
            text.push(byte as char);
        }
        last_case = current_case;
        current_case = next_case;
    }
    if current_case {
        if !last_case && value.len() > 1 {
            text.push('_');
        }
        text.push(last.to_ascii_lowercase() as char);
    } else {
        text.push(last as char);
    }
    text
}

/// `name` with each common initialism written as a word (`UserID` is `UserId`), left to right.
fn initialisms(name: &str) -> String {
    let mut text = String::new();
    let mut rest = name;
    'scan: while !rest.is_empty() {
        for initialism in INITIALISMS {
            if let Some(after) = rest.strip_prefix(initialism) {
                text.push_str(&initialism[..1]);
                text.push_str(&initialism[1..].to_ascii_lowercase());
                rest = after;
                continue 'scan;
            }
        }
        let character = rest.chars().next().unwrap_or_default();
        text.push(character);
        rest = &rest[character.len_utf8()..];
    }
    text
}

/// Words GORM's pluralizer (jinzhu/inflection) leaves as they are.
const UNCOUNTABLE: [&str; 12] = [
    "equipment",
    "information",
    "rice",
    "money",
    "species",
    "series",
    "fish",
    "sheep",
    "jeans",
    "police",
    "news",
    "metadata",
];

/// Its irregular plurals.
const IRREGULAR: [(&str, &str); 7] = [
    ("person", "people"),
    ("man", "men"),
    ("child", "children"),
    ("sex", "sexes"),
    ("move", "moves"),
    ("mouse", "mice"),
    ("ox", "oxen"),
];

/// Its suffix rules, most specific first: a singular ending, and what replaces it.
const SUFFIXES: [(&str, &str); 16] = [
    ("quiz", "quizzes"),
    ("matrix", "matrices"),
    ("vertex", "vertices"),
    ("index", "indices"),
    ("alias", "aliases"),
    ("status", "statuses"),
    ("bus", "buses"),
    ("sis", "ses"),
    ("ch", "ches"),
    ("sh", "shes"),
    ("ss", "sses"),
    ("x", "xes"),
    ("ium", "ia"),
    ("tum", "ta"),
    ("fe", "ves"),
    ("lf", "lves"),
];

/// The plural GORM names a table by: the last word of a snake-case name pluralized, as jinzhu/inflection's common
/// rules do.
pub fn plural(name: &str) -> String {
    let (head, word) = name.rsplit_once('_').map_or(("", name), |(head, word)| (head, word));
    let joined = |plural: String| if head.is_empty() { plural } else { format!("{head}_{plural}") };
    if UNCOUNTABLE.contains(&word) {
        return joined(word.to_owned());
    }
    if let Some((_, plural)) = IRREGULAR.iter().find(|(singular, _)| *singular == word) {
        return joined((*plural).to_owned());
    }
    if let Some((singular, plural)) = SUFFIXES.iter().find(|(singular, _)| word.ends_with(singular)) {
        return joined(format!("{}{plural}", &word[..word.len() - singular.len()]));
    }
    let consonant_y = word.ends_with('y') && word.chars().rev().nth(1).is_some_and(|before| !"aeiou".contains(before));
    if consonant_y {
        return joined(format!("{}ies", &word[..word.len() - 1]));
    }
    if word.ends_with('s') {
        return joined(word.to_owned());
    }
    joined(format!("{word}s"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_letters_beyond_ascii_pluralizes() {
        assert_eq!(plural("köy"), "köies");
        assert_eq!(plural("çay"), "çays");
        assert_eq!(plural("y"), "ys");
    }

    #[test]
    fn xorm_mappers() {
        assert_eq!(Mapper::Snake.map("UserID"), "user_i_d");
        assert_eq!(Mapper::Gonic.map("UserID"), "user_id");
        assert_eq!(Mapper::Gonic.map("ActionRunnerGroup"), "action_runner_group");
        assert_eq!(Mapper::Gonic.map("HTTPServer"), "http_server");
        assert_eq!(Mapper::Gonic.map("ID"), "id");
        assert_eq!(Mapper::Same.map("UserID"), "UserID");
    }

    #[test]
    fn gorm_naming() {
        assert_eq!(gorm("UserID"), "user_id");
        assert_eq!(gorm("ID"), "id");
        assert_eq!(gorm("CreatedAt"), "created_at");
        assert_eq!(gorm("APIKey"), "api_key");
        assert_eq!(gorm("OrderItem"), "order_item");
        assert_eq!(plural("order_item"), "order_items");
        assert_eq!(plural("category"), "categories");
        assert_eq!(plural("address"), "addresses");
        assert_eq!(plural("person"), "people");
        assert_eq!(plural("box"), "boxes");
        assert_eq!(plural("key"), "keys");
    }
}
