//! `aspire-app-model` proposals need an Aspire AppHost: its detection patterns
//! match the files an AppHost's entry point is in (`AppHost.cs`, `apphost.cs`,
//! `Program.cs`), so a candidate keeps those that call
//! `DistributedApplication.CreateBuilder`, as the extractor reads them. A web
//! application's `Program.cs` calls `WebApplication.CreateBuilder` instead.

use std::path::Path;

const EXTRACTOR: &str = "aspire-app-model";

/// The files of `matched` that declare an AppHost when `extractor` is
/// `aspire-app-model`, else `matched` unchanged.
pub(super) fn app_hosts<'a>(extractor: &str, root: &Path, matched: Vec<(&'a str, &'a String)>) -> Vec<(&'a str, &'a String)> {
    if extractor != EXTRACTOR {
        return matched;
    }
    let project = crate::project::directory(root);
    matched
        .into_iter()
        .filter(|(_, file)| {
            super::tetragon::read(&project.join(file)).is_some_and(|text| projections_extractor_catalog::declares_aspire_app_host(&text))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::app_hosts;
    use std::fs;

    #[test]
    fn only_files_that_create_a_distributed_application_are_app_hosts() {
        let root = tempfile::tempdir().unwrap();
        let write = |file: &str, text: &str| {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "src/Shop.AppHost/AppHost.cs",
            "var builder = DistributedApplication.CreateBuilder(args);\nbuilder.AddRedis(\"cache\");\nbuilder.Build().Run();\n",
        );
        write(
            "src/Shop.Api/Program.cs",
            "var builder = WebApplication.CreateBuilder(args);\nbuilder.AddRedisClient(\"cache\");\n",
        );
        write(
            "src/Old/Program.cs",
            "// DistributedApplication.CreateBuilder(args) used to be here\n",
        );
        let files = ["src/Old/Program.cs", "src/Shop.Api/Program.cs", "src/Shop.AppHost/AppHost.cs"].map(str::to_owned);
        let matched: Vec<(&str, &String)> = files.iter().map(|file| ("**/*.cs", file)).collect();
        let kept: Vec<&str> = app_hosts("aspire-app-model", root.path(), matched.clone())
            .into_iter()
            .map(|(_, file)| file.as_str())
            .collect();
        assert_eq!(kept, ["src/Shop.AppHost/AppHost.cs"]);
        assert_eq!(app_hosts("code-statistics", root.path(), matched.clone()), matched);
    }
}
