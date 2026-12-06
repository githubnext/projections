//! `phoenix-routes` and `ecto-schema` proposals need the framework itself:
//! `phoenix-routes` detects every `router.ex` in a `*_web` folder, so a
//! candidate keeps only routers that use Phoenix's; `ecto-schema` detects every
//! Elixir source in a `lib` folder, so a candidate keeps only those that
//! declare a schema.

use std::path::Path;

/// The files of `matched` that hold what `extractor` reads, when it is `phoenix-routes` or `ecto-schema`; else
/// `matched` unchanged.
pub(super) fn sources<'a>(extractor: &str, root: &Path, matched: Vec<(&'a str, &'a String)>) -> Vec<(&'a str, &'a String)> {
    let holds: fn(&str) -> bool = match extractor {
        "phoenix-routes" => phoenix_router,
        "ecto-schema" => ecto_schema,
        _ => return matched,
    };
    let project = crate::project::directory(root);
    matched
        .into_iter()
        .filter(|(_, file)| super::tetragon::read(&project.join(file)).is_some_and(|text| holds(&text)))
        .collect()
}

/// Whether Elixir `text` defines a Phoenix router: `use Phoenix.Router`, or the `use MyAppWeb, :router` Phoenix
/// generates.
fn phoenix_router(text: &str) -> bool {
    text.lines()
        .map(str::trim_start)
        .any(|line| line.starts_with("use Phoenix.Router") || (line.starts_with("use ") && line.trim_end().ends_with(", :router")))
}

/// Whether Elixir `text` declares an Ecto schema: a `schema "table" do` or an `embedded_schema do`.
fn ecto_schema(text: &str) -> bool {
    text.lines()
        .map(str::trim_start)
        .any(|line| line.starts_with("schema \"") || line.starts_with("schema(\"") || line.starts_with("embedded_schema"))
}

#[cfg(test)]
mod tests {
    use super::{ecto_schema, phoenix_router, sources};
    use std::fs;

    #[test]
    fn proposals_keep_phoenix_routers_and_ecto_schemas() {
        assert!(phoenix_router("defmodule ShopWeb.Router do\n  use ShopWeb, :router\n"));
        assert!(phoenix_router("defmodule Api.Router do\n  use Phoenix.Router\n"));
        assert!(!phoenix_router("defmodule ShopWeb.Router do\n  use Plug.Router\n"));
        assert!(ecto_schema("  schema \"customers\" do\n"));
        assert!(ecto_schema("  embedded_schema do\n"));
        assert!(!ecto_schema("  @moduledoc \"Builds a schema for the API\"\n"));

        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("lib/shop")).unwrap();
        fs::write(
            root.path().join("lib/shop/customer.ex"),
            "defmodule Shop.Customer do\n  use Ecto.Schema\n  schema \"customers\" do\n  end\nend\n",
        )
        .unwrap();
        fs::write(root.path().join("lib/shop/application.ex"), "defmodule Shop.Application do\nend\n").unwrap();
        let (customer, application) = ("lib/shop/customer.ex".to_owned(), "lib/shop/application.ex".to_owned());
        let matched = vec![("lib/**/*.ex", &application), ("lib/**/*.ex", &customer)];
        let kept: Vec<&String> = sources("ecto-schema", root.path(), matched.clone())
            .into_iter()
            .map(|(_, f)| f)
            .collect();
        assert_eq!(kept, [&customer]);
        assert_eq!(sources("rails-schema", root.path(), matched.clone()).len(), 2);
        assert!(sources("phoenix-routes", root.path(), matched).is_empty());
    }
}
