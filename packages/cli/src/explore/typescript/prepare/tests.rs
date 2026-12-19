use super::*;

fn step(run: &[&str], directory: &str) -> Step {
    Step {
        id: "prepare".to_owned(),
        run: run.iter().map(|word| (*word).to_owned()).collect(),
        key: vec!["package-lock.json".to_owned()],
        directory: directory.to_owned(),
        environment: Vec::new(),
        timeout_ms: 0,
    }
}

#[test]
fn a_step_builds_a_package_by_its_program_and_selection() {
    let core = |run: &[&str], directory: &str| builds(&step(run, directory), "@acme/core", "packages/core");
    // Builds, from the package's directory or above it, or for a selection that names it.
    for (run, directory) in [
        (&["npm", "run", "build"][..], ""),
        (&["npx", "tsc", "-b"], "packages/core"),
        (&["npx", "tsc", "-b", "-v"], "packages/core"),
        (&["tsc", "-b", "packages/core"], ""),
        (&["tsc", "-p", "../core/tsconfig.build.json"], "packages/ui"),
        (&["pnpm", "--filter", "@acme/core", "build"], ""),
        (&["pnpm", "-r", "--filter=./packages/*", "build"], ""),
        (&["pnpm", "-w", "build"], ""),
        (&["pnpm", "--filter", "*", "build"], ""),
        (&["pnpm", "--dir", "packages/core", "build"], ""),
        (&["pnpm", "--filter", "{packages/core}", "run", "build:types"], ""),
        (&["pnpm", "--filter", "@acme/core...", "build"], ""),
        (&["pnpm", "--filter", "!@acme/ui", "build"], ""),
        (&["npm", "run", "build", "-w", "packages/core"], ""),
        (&["npm", "run", "build", "--workspace=@acme/core"], "packages/ui"),
        (&["yarn", "workspace", "@acme/core", "build"], ""),
        (&["yarn", "workspaces", "foreach", "-A", "run", "build"], ""),
        (&["turbo", "run", "build", "--filter", "@acme/*"], ""),
        (&["nx", "run-many", "-t", "build", "-p", "core,ui"], ""),
        (&["nx", "run", "core:build"], ""),
        (&["lerna", "run", "build", "--scope", "@acme/core"], ""),
        (&["node", "--import", "tsx", "scripts/build.mjs"], ""),
    ] {
        assert!(core(run, directory), "{run:?} in {directory:?}");
    }
    // Doesn't: something other than a build, a build that only checks, a build of something else or elsewhere, or a
    // selection explore can't resolve.
    for (run, directory) in [
        (&["npm", "ci"][..], ""),
        (&["echo", "build complete"], ""),
        (&["echo", "&&", "tsc"], ""),
        (&["npx", "tsc", "--noEmit"], ""),
        (&["tsc", "-b", "--dry"], ""),
        (&["tsc", "-b", "--clean"], ""),
        (&["tsc", "-v"], ""),
        (&["tsc", "--project", "../ui"], "packages/core"),
        (&["node", "--check", "scripts/build.mjs"], ""),
        (&["npm", "run", "test", "--workspace", "@acme/build-tools"], ""),
        (&["pnpm", "--filter", "@acme/ui*", "build"], ""),
        (&["pnpm", "--filter", "@acme/ui", "build"], ""),
        (&["pnpm", "--dir", "packages/ui", "build"], ""),
        (&["pnpm", "--filter", "@acme/app...", "build"], ""),
        (&["pnpm", "--filter", "@acme/core^...", "build"], ""),
        (&["pnpm", "--filter", "[origin/main]", "build"], ""),
        (&["pnpm", "--filter", "!@acme/core", "build"], ""),
        (&["npm", "run", "build"], "packages/ui"),
        (&["nx", "affected", "-t", "build"], ""),
        (&["lerna", "run", "build", "--since", "main"], ""),
    ] {
        assert!(!core(run, directory), "{run:?} in {directory:?}");
    }
}

#[test]
fn a_step_that_runs_a_shell_script_is_opaque() {
    let core = |run: &[&str]| builds(&step(run, ""), "@acme/core", "packages/core");
    let typescript_6 = |run: &[&str]| installs(&step(run, ""), "", |spec| spec == "typescript@6");
    // Explore doesn't read a script, so it can't tell that one builds or installs anything.
    for run in [
        &["sh", "-c", "npm ci && npm run build"][..],
        &["sh", "-c", "npm ci && cd packages/core && tsc"],
        &["/bin/bash", "-lc", "tsc -b"],
        &["zsh", "-c", "npm run build"],
        &["cmd", "/c", "npm ci && npm run build"],
        &["C:\\Windows\\System32\\cmd.exe", "/C", "npm run build"],
    ] {
        assert!(!core(run), "{run:?}");
    }
    assert!(!typescript_6(&["sh", "-c", "npm ci && npm install --no-save typescript@6"]));
    assert!(!typescript_6(&["cmd", "/c", "npm install --no-save typescript@6"]));
    // Its argument list is read as before.
    assert!(core(&["npm", "run", "build"]));
    assert!(core(&["tsc", "-b", "packages/core"]));
    // A leading `NAME=value` is the step's program, not an assignment: no shell runs it.
    assert!(!core(&["CI=1", "npm", "run", "build"]));
    assert!(typescript_6(&["npm", "install", "--no-save", "typescript@6"]));
}
