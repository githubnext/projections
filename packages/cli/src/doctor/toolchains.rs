//! Whether an extractor's toolchain can find itself in the environment the
//! extractor gets.

use super::item;
use serde_json::Value;

/// A toolchain's programs, the built-in extractors that run it, and the
/// variables that locate it, its caches or its configuration.
struct Toolchain {
    name: &'static str,
    programs: &'static [&'static str],
    builtins: &'static [&'static str],
    variables: &'static [&'static str],
}

const TOOLCHAINS: [Toolchain; 4] = [
    Toolchain {
        name: "Cargo",
        programs: &["cargo", "rustc", "rustdoc", "rustup"],
        builtins: &["cargo-dependencies", "rust-public-api"],
        variables: &["RUSTUP_HOME", "CARGO_HOME"],
    },
    Toolchain {
        name: "Go",
        programs: &["go"],
        builtins: &["go-public-api"],
        variables: &["GOPATH", "GOCACHE", "GOMODCACHE"],
    },
    Toolchain {
        name: "The JDK",
        programs: &["java", "javac", "mvn", "mvnw", "gradle", "gradlew"],
        builtins: &["spring-di"],
        variables: &["JAVA_HOME", "GRADLE_USER_HOME"],
    },
    Toolchain {
        name: "dotnet",
        programs: &["dotnet"],
        builtins: &["dotnet-di", "dotnet-public-api", "efcore-schema", "nuget-dependencies"],
        variables: &["DOTNET_ROOT", "NUGET_PACKAGES"],
    },
];

/// Whether the extractor's toolchain can find itself in the environment the
/// extractor gets, which holds only the variables the definition grants:
/// a variable set here that locates the toolchain but isn't granted means it
/// works in this shell and fails, or uses other caches, in the extractor.
/// `variable` reads this process's environment.
pub(super) fn environment(definition: &Value, variable: impl Fn(&str) -> Option<String>) -> Option<Value> {
    let program = match &definition["extractor"] {
        Value::String(builtin) => Some(builtin.as_str()),
        extractor => extractor["command"][0].as_str().map(|program| {
            let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
            name.split_once('.').map_or(name, |(stem, _)| stem)
        }),
    }?;
    let toolchain = TOOLCHAINS
        .iter()
        .find(|toolchain| toolchain.builtins.contains(&program) || toolchain.programs.contains(&program))?;
    let granted: Vec<&str> = definition["execution"]["environment"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    // Go keeps its build cache under the home directory unless told where, and
    // fails without one (the go-public-api built-in gives it a private one).
    if program == "go"
        && !["HOME", "USERPROFILE", "LOCALAPPDATA", "XDG_CACHE_HOME", "GOCACHE"]
            .iter()
            .any(|name| granted.contains(name))
    {
        return Some(item(
            "fail",
            "Extractor environment",
            "Go needs a build cache, which it keeps under the home directory unless GOCACHE says where, and the extractor receives neither: add \"HOME\", \"USERPROFILE\", \"LOCALAPPDATA\" and \"GOCACHE\" to execution.environment",
        ));
    }
    let missing: Vec<&str> = toolchain
        .variables
        .iter()
        .copied()
        .filter(|name| !granted.contains(name) && variable(name).is_some())
        .collect();
    (!missing.is_empty()).then(|| {
        let (names, verb, them) = match missing.as_slice() {
            [name] => ((*name).to_owned(), "is", "it"),
            [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "are", "them"),
            [] => unreachable!(),
        };
        item(
            "warn",
            "Extractor environment",
            format!(
                "{names} {verb} set here, but the extractor receives only the variables its definition grants, so {} may not find its toolchain or caches there: add {them} to execution.environment",
                toolchain.name
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{TOOLCHAINS, environment as toolchain_environment};
    use serde_json::json;

    fn rustup(name: &str) -> Option<String> {
        ["RUSTUP_HOME", "CARGO_HOME", "HOME"]
            .contains(&name)
            .then(|| format!("/opt/{name}"))
    }

    #[test]
    fn a_toolchain_located_by_a_variable_the_extractor_lacks_is_reported() {
        let ungranted = json!({"id": "deps", "extractor": "cargo-dependencies"});
        let found = toolchain_environment(&ungranted, rustup).unwrap();
        assert_eq!(found["status"], "warn");
        assert!(
            found["message"]
                .as_str()
                .unwrap()
                .starts_with("RUSTUP_HOME and CARGO_HOME are set here"),
            "{found}"
        );
        let custom = json!({"id": "x", "extractor": {"command": ["/usr/bin/cargo", "run"]}, "execution": {"environment": ["CARGO_HOME"]}});
        let found = toolchain_environment(&custom, rustup).unwrap();
        assert!(found["message"].as_str().unwrap().starts_with("RUSTUP_HOME is set here"), "{found}");

        let granted = json!({"extractor": "rust-public-api", "execution": {"environment": ["RUSTUP_HOME", "CARGO_HOME"]}});
        assert_eq!(toolchain_environment(&granted, rustup), None);
        // Unset variables, and programs of no known toolchain, need nothing.
        assert_eq!(toolchain_environment(&ungranted, |_| None), None);
        assert_eq!(
            toolchain_environment(&json!({"extractor": {"command": ["node", "x.mjs"]}}), rustup),
            None
        );
    }

    #[test]
    fn go_without_a_build_cache_fails() {
        let bare = json!({"extractor": {"command": ["go", "run", "extract.go"]}});
        assert_eq!(toolchain_environment(&bare, |_| None).unwrap()["status"], "fail");
        let home = json!({"extractor": {"command": ["go", "run", "extract.go"]}, "execution": {"environment": ["HOME"]}});
        assert_eq!(toolchain_environment(&home, |_| None), None);
        // The built-in gives Go a private cache.
        assert_eq!(toolchain_environment(&json!({"extractor": "go-public-api"}), |_| None), None);
    }

    #[test]
    fn the_definitions_adopt_writes_grant_what_their_toolchain_needs() {
        let catalog = crate::collectors::catalog();
        for builtin in TOOLCHAINS.iter().flat_map(|toolchain| toolchain.builtins) {
            let descriptor = catalog["extractors"]
                .as_array()
                .unwrap()
                .iter()
                .find(|descriptor| descriptor["id"] == *builtin)
                .unwrap();
            let mut definition = descriptor["template"].clone();
            definition["extractor"] = json!(builtin);
            assert_eq!(toolchain_environment(&definition, |_| Some("/set".into())), None, "{builtin}");
        }
    }
}
