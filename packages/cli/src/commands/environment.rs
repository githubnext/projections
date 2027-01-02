//! `doctor`, `prepare`, `workspace` and `cache`: what a checkout needs to run its
//! projections, and the workspaces and caches Projections keeps.

use std::{
    io::{self, Write},
    path::Path,
};

use anyhow::Result;
use clap::{Args, Subcommand};
use serde_json::json;

use super::{Execution, install_cancellation, output, reported};
use crate::{doctor, help_text, runtime::Runner};

#[derive(Args)]
#[command(
    long_about = help_text::from_markdown(include_str!("help/prepare.long-about.md")),
    after_help = help_text::from_markdown(include_str!("help/prepare.after-help.md"))
)]
pub struct Prepare {
    /// Prepare the workspace for this commit instead of the working tree
    #[arg(long, value_name = "REVISION")]
    pub revision: Option<String>,
    /// Only this step (repeatable)
    #[arg(long = "step", value_name = "ID")]
    pub steps: Vec<String>,
    /// Run the steps even when their key files are unchanged
    #[arg(long)]
    pub force: bool,
    /// Print the projections.prepare document
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub execution: Execution,
}

#[derive(Subcommand)]
pub enum Workspace {
    /// The workspaces: strategy, commit, prepared steps and whether one is in use
    List {
        #[arg(long)]
        json: bool,
    },
    /// Remove every workspace no run is using (and its Git worktree registration)
    Clean {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum Cache {
    /// Trim the caches Projections keeps for extractors (Go's and Cargo's builds, extractors' own) to their budgets, least recently used first, and remove older versions' builds of the Swift built-ins
    Prune {
        /// Print the projections.cache-prune document
        #[arg(long)]
        json: bool,
    },
}

#[derive(Args)]
#[command(
    long_about = help_text::from_markdown(include_str!("help/doctor.long-about.md"))
)]
pub struct Doctor {
    /// The projections to look at [default: all]
    #[arg(short = 'p', long = "projection", value_name = "ID")]
    pub projections: Vec<String>,
    /// Print the projections.doctor document
    #[arg(long)]
    pub json: bool,
}

/// `doctor`: what this checkout needs to run its projections.
pub fn doctor(directory: &Path, args: Doctor) -> Result<()> {
    let runner = Runner::at_checkout(directory.to_path_buf(), false);
    let report = doctor::doctor(&runner, &args.projections);
    if args.json {
        output(&report, None, 32 * 1024 * 1024)?;
    } else {
        io::stdout().lock().write_all(doctor::text(&report).as_bytes())?;
    }
    reported(report["ok"] == true, String::new)?;
    Ok(())
}

/// `prepare`: runs the environment's prepare steps.
pub fn prepare(directory: &Path, args: Prepare) -> Result<()> {
    let runner = args.execution.runner(directory)?;
    install_cancellation(&runner)?;
    let report = runner.prepare_environment(
        args.revision.as_deref(),
        &crate::environment::Options {
            force: args.force,
            steps: args.steps,
        },
    )?;
    if args.json {
        return output(&report, None, 1024 * 1024);
    }
    let mut text = format!(
        "Prepared {} ({}):\n",
        if report["target"] == "working-tree" {
            "the working tree".to_owned()
        } else {
            format!(
                "the {} workspace for {}",
                report["strategy"].as_str().unwrap_or_default(),
                crate::runtime::short(report["target"].as_str().unwrap_or_default())
            )
        },
        report["root"].as_str().unwrap_or_default()
    );
    for step in report["steps"].as_array().into_iter().flatten() {
        text.push_str(&format!(
            "  {}: {}\n",
            step["id"].as_str().unwrap_or_default(),
            if step["status"] == "current" {
                "up to date (its key files are unchanged)".to_owned()
            } else {
                format!("ran in {:.1} s", step["durationMs"].as_u64().unwrap_or(0) as f64 / 1000.0)
            }
        ));
    }
    for note in report["notes"].as_array().into_iter().flatten() {
        text.push_str(&format!("note: {}\n", note.as_str().unwrap_or_default()));
    }
    io::stdout().lock().write_all(text.as_bytes())?;
    Ok(())
}

/// `workspace list` and `workspace clean`.
pub fn workspace(directory: &Path, command: Workspace) -> Result<()> {
    let runner = Runner::at_checkout(directory.to_path_buf(), false);
    match command {
        Workspace::List { json } => {
            let workspaces = crate::workspaces::list(&runner)?;
            if json {
                return output(
                    &json!({"format": "projections.workspaces", "version": 0,
                    "directory": crate::workspaces::directory(&runner)?, "workspaces": workspaces}),
                    None,
                    1024 * 1024,
                );
            }
            let mut text = String::new();
            if workspaces.is_empty() {
                text.push_str("No workspaces yet: one is made when a toolchain extractor examines a commit that isn't checked out.\n");
            }
            for workspace in &workspaces {
                let prepared: Vec<String> = workspace["prepared"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|step| {
                        format!(
                            "{} {}",
                            step["id"].as_str().unwrap_or_default(),
                            step["status"].as_str().unwrap_or_default()
                        )
                    })
                    .collect();
                text.push_str(&format!(
                    "{}  {}  {}{}{}\n    {}\n",
                    workspace["name"].as_str().unwrap_or_default(),
                    workspace["strategy"].as_str().unwrap_or("?"),
                    workspace["commit"].as_str().map(crate::runtime::short).unwrap_or_default(),
                    if prepared.is_empty() {
                        String::new()
                    } else {
                        format!("  prepared: {}", prepared.join(", "))
                    },
                    if workspace["busy"] == true { "  (in use)" } else { "" },
                    workspace["path"].as_str().unwrap_or_default()
                ));
            }
            io::stdout().lock().write_all(text.as_bytes())?;
            Ok(())
        }
        Workspace::Clean { json } => {
            let crate::workspaces::Cleaned { removed, kept } = crate::workspaces::clean(&runner)?;
            if json {
                return output(
                    &json!({"format": "projections.workspace-clean", "version": 0, "removed": removed, "kept": kept}),
                    None,
                    1024 * 1024,
                );
            }
            println!(
                "Removed {} workspace{}{}",
                removed.len(),
                if removed.len() == 1 { "" } else { "s" },
                if removed.is_empty() {
                    String::new()
                } else {
                    format!(": {}", removed.join(", "))
                }
            );
            for kept in &kept {
                println!("Kept {}: {}", kept.name, kept.reason);
            }
            Ok(())
        }
    }
}

/// `cache prune`: trims the toolchain caches to their budgets and removes older versions' Swift built-in builds.
pub fn cache(command: Cache) -> Result<()> {
    let Cache::Prune { json } = command;
    let base = crate::cache::base()?;
    let trimmed = crate::toolchain_caches::prune(&base)?;
    // Only a distribution builds Swift built-ins into the per-user cache; a source build uses its checkout's `target`.
    let swift = match crate::assets::helpers_identity() {
        Some(identity) => Some(projections_extractor_catalog::prune_swift_builds(&base, &identity)?),
        None => None,
    }
    .filter(|pruned| pruned.path.is_dir());
    if json {
        let caches: Vec<_> = trimmed.iter().map(crate::toolchain_caches::Trimmed::to_json).collect();
        let mut document = json!({"format": "projections.cache-prune", "version": 0, "caches": caches});
        if let Some(pruned) = &swift {
            document["swiftBuilds"] = json!({"path": pruned.path, "before": pruned.before, "after": pruned.after,
                "removed": pruned.removed, "busy": pruned.busy});
        }
        return output(&document, None, 1024 * 1024);
    }
    let gib = crate::workspaces::gib;
    let mut text = String::new();
    for cache in &trimmed {
        text.push_str(&if cache.busy {
            format!(
                "{}: {}, left alone while another Projections process extracts with it; run this again once it's done\n",
                cache.title,
                gib(cache.before)
            )
        } else if cache.removed == 0 {
            format!("{}: {}, within its {} budget\n", cache.title, gib(cache.before), gib(cache.budget))
        } else {
            format!(
                "{}: {} to {} (its budget is {}), {} {} removed\n",
                cache.title,
                gib(cache.before),
                gib(cache.after),
                gib(cache.budget),
                cache.removed,
                cache.entries()
            )
        });
    }
    if let Some(pruned) = &swift {
        text.push_str(&swift_builds_line(pruned, gib));
    }
    io::stdout().lock().write_all(text.as_bytes())?;
    Ok(())
}

/// What `cache prune` did to the Swift built-ins' build directories, in words.
fn swift_builds_line(pruned: &projections_extractor_catalog::SwiftBuildsPruned, gib: fn(u64) -> String) -> String {
    if pruned.busy {
        format!(
            "Swift built-ins' builds: {}, left alone while another Projections process builds or runs one; run this again once it's done\n",
            gib(pruned.before)
        )
    } else if pruned.removed == 0 {
        format!("Swift built-ins' builds: {}, none from an older Projections\n", gib(pruned.before))
    } else {
        format!(
            "Swift built-ins' builds: {} to {}, {} from an older Projections removed\n",
            gib(pruned.before),
            gib(pruned.after),
            pruned.removed
        )
    }
}
