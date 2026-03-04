use anyhow::Result;
use ignore::WalkBuilder;
use rayon::prelude::*;
use regex::Regex;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct UnusedDep {
    pub name: String,
    pub version: String,
}

#[derive(Debug)]
pub struct UnusedReport {
    pub unused: Vec<UnusedDep>,
    pub scanned_files: usize,
}

pub fn detect_unused(
    workspace_root: &Path,
    direct_deps: &[(String, String)],
) -> Result<UnusedReport> {
    let source_files = collect_source_files(workspace_root);
    let scanned_files = source_files.len();

    let file_contents: Vec<(String, String)> = source_files
        .into_iter()
        .filter_map(|path| {
            let content = fs::read_to_string(&path).ok()?;
            Some((path, content))
        })
        .collect();

    let unused: Vec<UnusedDep> = direct_deps
        .par_iter()
        .filter_map(|(name, version)| {
            let normalized = name.replace('-', "_");

            // Build patterns that indicate the crate is used
            let patterns = [
                format!(r"\buse\s+{}\b", regex::escape(&normalized)),
                format!(r"\bextern\s+crate\s+{}\b", regex::escape(&normalized)),
                format!(r"\b{}::", regex::escape(&normalized)),
                format!(r"\b{}!", regex::escape(&normalized)),
                // proc macro derive attributes
                format!(r"#\[derive\(.*\b{}\b", regex::escape(&normalized)),
            ];

            let regexes: Vec<Regex> = patterns.iter().filter_map(|p| Regex::new(p).ok()).collect();

            let found = file_contents
                .iter()
                .any(|(_, content)| regexes.iter().any(|re| re.is_match(content)));

            if !found {
                Some(UnusedDep {
                    name: name.clone(),
                    version: version.clone(),
                })
            } else {
                None
            }
        })
        .collect();

    Ok(UnusedReport {
        unused,
        scanned_files,
    })
}

fn collect_source_files(workspace_root: &Path) -> Vec<String> {
    let dirs_to_scan = ["src", "tests", "examples", "benches"];
    let mut files = Vec::new();

    for dir in &dirs_to_scan {
        let dir_path = workspace_root.join(dir);
        if dir_path.exists() {
            let walker = WalkBuilder::new(&dir_path)
                .types(
                    ignore::types::TypesBuilder::new()
                        .add_defaults()
                        .select("rust")
                        .build()
                        .unwrap(),
                )
                .build();

            for entry in walker.flatten() {
                if entry.file_type().is_some_and(|ft| ft.is_file()) {
                    files.push(entry.path().to_string_lossy().to_string());
                }
            }
        }
    }

    // Also check build.rs at root
    let build_rs = workspace_root.join("build.rs");
    if build_rs.exists() {
        files.push(build_rs.to_string_lossy().to_string());
    }

    files
}
