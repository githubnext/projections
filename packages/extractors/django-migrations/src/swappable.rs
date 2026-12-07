//! Swappable models: a reference a setting names (`settings.AUTH_USER_MODEL`)
//! and [swapper](https://pypi.org/project/swapper/)'s calls, which name a
//! model by its app label and name and read the setting `APP_MODEL_MODEL`.

use crate::migrations::{Dependency, path, setting};
use crate::python::{Call, Expr};

/// The model label a resolved reference names: a `"app.Model"` string, a
/// swappable setting (`settings.AUTH_USER_MODEL`) an input names, or
/// `swapper.get_model_name("app", "Model")`, which is its setting's model
/// when an input names one, else `app.Model` (as swapper's default).
pub fn model_label(expr: &Expr, swappable: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    match expr {
        Expr::Str(label) => Some(label.clone()),
        Expr::Call(call) if path(&call.function) == Some("swapper.get_model_name") => swapper_label(call, swappable),
        other => swappable(setting(other)?),
    }
}

/// The swappable setting a resolved reference reads, if it reads one:
/// `settings.AUTH_USER_MODEL`'s, or `APP_MODEL_MODEL` for
/// `swapper.get_model_name("app", "Model")` or `swapper.swappable_setting("app", "Model")`.
pub fn swappable_setting(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Call(call) if matches!(path(&call.function), Some("swapper.get_model_name" | "swapper.swappable_setting")) => {
            let (app, model) = swapper_model(call)?;
            Some(swapper_setting(&app, &model))
        }
        other => setting(other).map(str::to_owned),
    }
}

/// The app label and model name a `swapper` call names.
fn swapper_model(call: &Call) -> Option<(String, String)> {
    let app = call.arg(0, "app_label")?.as_str()?;
    let model = call.arg(1, "model")?.as_str()?;
    Some((app.to_owned(), model.to_owned()))
}

/// The model a `swapper` call's app label and model name resolve to: its
/// setting's model when an input names one, else `app.Model`.
fn swapper_label(call: &Call, swappable: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let (app, model) = swapper_model(call)?;
    Some(swappable(&swapper_setting(&app, &model)).unwrap_or_else(|| format!("{app}.{model}")))
}

/// The setting swapper reads for a model: `<APP>_<MODEL>_MODEL`.
fn swapper_setting(app: &str, model: &str) -> String {
    format!("{}_{}_MODEL", app.to_uppercase(), model.to_uppercase())
}

/// The migration `swapper.dependency("app", "Model", version)` names: the
/// first (or, with a version, that) migration of the app of the model it resolves to.
pub fn dependency(call: &Call, swappable: &dyn Fn(&str) -> Option<String>) -> Option<Dependency> {
    let label = swapper_label(call, swappable)?;
    let (app, _) = label.split_once('.')?;
    // A version that isn't a string literal names a migration that can't be known statically.
    let version = match call.arg(2, "version") {
        None | Some(Expr::None) => None,
        Some(Expr::Str(version)) => Some(version.as_str()),
        Some(_) => return None,
    };
    Some(match version {
        Some("__latest__") => Dependency::Latest(app.to_owned()),
        Some(version) if !version.is_empty() && version != "__first__" => Dependency::Migration(app.to_owned(), version.to_owned()),
        _ => Dependency::First(app.to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrations::App;

    #[test]
    fn swapper_dependencies_name_the_model_s_app_and_its_version() {
        let source = concat!(
            "import swapper\nfrom django.db import migrations\n\nclass Migration(migrations.Migration):\n    dependencies = [\n",
            "        swapper.dependency('pages', 'Page'),\n",
            "        swapper.dependency('pages', 'Page', version='__latest__'),\n",
            "        swapper.dependency('pages', 'Page', '__first__'),\n",
            "        swapper.dependency('pages', 'Page', ''),\n",
            "        swapper.dependency('pages', 'Page', '0002_slug'),\n",
            "        swapper.dependency('blog', 'Post'),\n",
            "        swapper.dependency('pages', 'Page', version=TARGET),\n",
            "    ]\n",
        );
        let app = App {
            label: "links".into(),
            directory: "links".into(),
        };
        let swappable = |setting: &str| (setting == "BLOG_POST_MODEL").then(|| "news.Story".to_owned());
        let mut notes = vec![];
        let migration = crate::migrations::read(
            &app,
            "0001_initial",
            "links/migrations/0001_initial.py",
            source,
            &swappable,
            &mut notes,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            migration.dependencies,
            [
                Dependency::First("pages".into()),
                Dependency::Latest("pages".into()),
                Dependency::First("pages".into()),
                Dependency::First("pages".into()),
                Dependency::Migration("pages".into(), "0002_slug".into()),
                Dependency::First("news".into()),
            ]
        );
        // A version that isn't a literal is passed over, never guessed.
        assert_eq!(
            notes,
            [
                "links/migrations/0001_initial.py:4: dependencies lists swapper.dependency(\"pages\", \"Page\", version=TARGET), not an (app, migration) pair; it is passed over"
            ]
        );
    }
}
