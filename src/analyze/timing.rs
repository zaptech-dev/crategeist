use anyhow::{Context, Result};
use cargo_metadata::Message;
use std::collections::HashMap;
use std::io::BufReader;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::metadata::parse_package_id_repr;

#[derive(Debug, Clone)]
pub struct CrateTiming {
    pub name: String,
    pub version: String,
    pub duration_secs: f64,
    pub fresh: bool,
}

#[derive(Debug)]
pub struct TimingReport {
    pub crate_timings: Vec<CrateTiming>,
    pub total_wall_clock_secs: f64,
}

impl TimingReport {
    pub fn compiled_timings(&self) -> Vec<&CrateTiming> {
        self.crate_timings.iter().filter(|t| !t.fresh).collect()
    }

    pub fn total_compiled_secs(&self) -> f64 {
        self.compiled_timings()
            .iter()
            .map(|t| t.duration_secs)
            .sum()
    }
}

pub fn measure_build_times(workspace_root: &Path) -> Result<TimingReport> {
    // Clean first so we get real timings, not cached
    Command::new("cargo")
        .arg("clean")
        .current_dir(workspace_root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("failed to run cargo clean")?;

    let overall_start = Instant::now();

    let mut child = Command::new("cargo")
        .args(["build", "--message-format=json-render-diagnostics"])
        .current_dir(workspace_root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to spawn cargo build")?;

    let stdout = child.stdout.take().expect("stdout was piped");
    let reader = BufReader::new(stdout);

    let mut pending: HashMap<String, Instant> = HashMap::new();
    let mut timings: Vec<CrateTiming> = Vec::new();

    // Track when we first see compilation start via compiler messages
    // and when artifacts are produced
    for message in Message::parse_stream(reader) {
        match message {
            Ok(Message::CompilerArtifact(artifact)) => {
                let key = artifact.package_id.repr.clone();
                let (name, version) = parse_package_id_repr(&artifact.package_id.repr);

                let fresh = artifact.fresh;

                let duration = if let Some(start) = pending.remove(&key) {
                    start.elapsed().as_secs_f64()
                } else {
                    0.0
                };

                timings.push(CrateTiming {
                    name,
                    version,
                    duration_secs: duration,
                    fresh,
                });
            }
            Ok(Message::CompilerMessage(msg)) => {
                let key = msg.package_id.repr.clone();
                pending.entry(key).or_insert_with(Instant::now);
            }
            Ok(Message::BuildScriptExecuted(script)) => {
                let key = script.package_id.repr.clone();
                pending.entry(key).or_insert_with(Instant::now);
            }
            _ => {}
        }
    }

    let status = child.wait().context("cargo build failed to complete")?;
    let total_wall_clock = overall_start.elapsed().as_secs_f64();

    if !status.success() {
        anyhow::bail!("cargo build failed with exit code {}", status);
    }

    Ok(TimingReport {
        crate_timings: timings,
        total_wall_clock_secs: total_wall_clock,
    })
}
