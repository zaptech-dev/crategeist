mod analyze;
mod metadata;
mod report;

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Parser;

use analyze::critical_path;
use analyze::security;
use analyze::timing;
use analyze::unused;
use metadata::ProjectMetadata;
use report::{GeistReport, MemberReport};

#[derive(Parser, Debug)]
#[command(
    name = "cargo-crategeist",
    bin_name = "cargo",
    version,
    about = "Expose the hidden cost of your dependencies"
)]
enum Cargo {
    #[command(name = "crategeist")]
    Crategeist(Args),
}

#[derive(Parser, Debug)]
#[command(version, about = "Expose the hidden cost of your dependencies")]
struct Args {
    /// Skip compile time measurement (no build triggered)
    #[arg(long)]
    skip_timing: bool,

    /// Skip security check (no network needed)
    #[arg(long)]
    skip_security: bool,

    /// HTML report path
    #[arg(long, default_value = "crategeist-report.html")]
    html: PathBuf,

    /// Path to Cargo.toml
    #[arg(long)]
    manifest_path: Option<PathBuf>,

    /// Analyze specific package(s) in a workspace
    #[arg(short, long)]
    package: Vec<String>,
}

fn main() -> Result<()> {
    let Cargo::Crategeist(args) = Cargo::parse();

    let meta = ProjectMetadata::load(args.manifest_path.as_deref())?;
    let project_name = meta.project_name();

    let targets = meta.target_packages(&args.package);
    if targets.is_empty() {
        if args.package.is_empty() {
            bail!("no packages found in workspace");
        } else {
            bail!("no packages matched: {}", args.package.join(", "));
        }
    }

    if meta.is_workspace() {
        let names: Vec<_> = targets.iter().map(|p| p.name.as_str()).collect();
        eprintln!(
            "workspace detected, analyzing {} member(s): {}",
            names.len(),
            names.join(", ")
        );
    }

    // Security audit (workspace-wide, single lockfile)
    let security_report = if args.skip_security {
        None
    } else {
        eprintln!("fetching RustSec advisory database...");
        Some(security::audit_dependencies(&meta.workspace_root)?)
    };

    // Compile time measurement (workspace-wide build)
    let timing_report = if args.skip_timing {
        None
    } else {
        eprintln!("measuring build times (this will run cargo clean + build)...");
        Some(timing::measure_build_times(&meta.workspace_root)?)
    };

    // Per-member analysis
    let packages = meta.package_by_id();
    let resolve = meta.resolve().expect("no resolve graph in metadata");

    let mut members = Vec::new();
    for target in &targets {
        let member_name = target.name.clone();
        let package_dir = meta.package_dir(target);

        // Unused deps for this member
        let direct_deps: Vec<(String, String)> = meta
            .direct_deps_of(target)
            .iter()
            .map(|p| (p.name.clone(), p.version.to_string()))
            .collect();

        eprintln!("scanning {} for unused dependencies...", member_name);
        let unused_report = unused::detect_unused(&package_dir, &direct_deps)?;

        // Critical path for this member
        eprintln!("analyzing dependency graph for {}...", member_name);
        let critical_path_report = critical_path::analyze_critical_path(
            resolve,
            &target.id,
            &packages,
            timing_report.as_ref().map(|t| t.crate_timings.as_slice()),
        );

        members.push(MemberReport {
            name: member_name,
            unused: unused_report,
            critical_path: critical_path_report,
        });
    }

    let geist_report = GeistReport {
        security: security_report,
        timing: timing_report,
        members,
        project_name,
    };

    report::terminal::render(&geist_report);

    report::html::write_report(&geist_report, &args.html)?;
    eprintln!("HTML report written to {}", args.html.display());

    Ok(())
}
