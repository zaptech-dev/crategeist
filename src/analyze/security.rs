use anyhow::{Context, Result};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct VulnerabilityInfo {
    pub id: String,
    pub package: String,
    pub version: String,
    pub severity: Option<String>,
    pub title: String,
    pub patched_versions: Vec<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WarningInfo {
    pub kind: String,
    pub package: String,
    pub version: String,
    pub title: Option<String>,
}

#[derive(Debug)]
pub struct SecurityReport {
    pub vulnerabilities: Vec<VulnerabilityInfo>,
    pub warnings: Vec<WarningInfo>,
}

pub fn audit_dependencies(workspace_root: &Path) -> Result<SecurityReport> {
    let lock_path = workspace_root.join("Cargo.lock");

    let db = match rustsec::Database::fetch() {
        Ok(db) => db,
        Err(e) => {
            eprintln!(
                "warning: could not fetch RustSec advisory database ({}), skipping security audit",
                e
            );
            return Ok(SecurityReport {
                vulnerabilities: vec![],
                warnings: vec![],
            });
        }
    };

    let lockfile = rustsec::Lockfile::load(&lock_path)
        .context("failed to parse Cargo.lock for security audit")?;

    let settings = rustsec::report::Settings::default();
    let report = rustsec::Report::generate(&db, &lockfile, &settings);

    let mut vulnerabilities = Vec::new();
    for vuln in &report.vulnerabilities.list {
        let severity = vuln.advisory.cvss.as_ref().map(|c| {
            let score = c.score();
            format!("{:.1} ({})", score, severity_label(score))
        });

        let patched: Vec<String> = vuln
            .versions
            .patched()
            .iter()
            .map(|v| v.to_string())
            .collect();

        let url = vuln
            .advisory
            .id
            .url()
            .or_else(|| vuln.advisory.related.first().and_then(|id| id.url()));

        vulnerabilities.push(VulnerabilityInfo {
            id: vuln.advisory.id.to_string(),
            package: vuln.package.name.to_string(),
            version: vuln.package.version.to_string(),
            severity,
            title: vuln.advisory.title.clone(),
            patched_versions: patched,
            url,
        });
    }

    let mut warnings = Vec::new();
    for (kind, warning_list) in &report.warnings {
        for warning in warning_list {
            warnings.push(WarningInfo {
                kind: format!("{:?}", kind),
                package: warning.package.name.to_string(),
                version: warning.package.version.to_string(),
                title: warning.advisory.as_ref().map(|a| a.title.clone()),
            });
        }
    }

    Ok(SecurityReport {
        vulnerabilities,
        warnings,
    })
}

fn severity_label(score: f64) -> &'static str {
    if score >= 9.0 {
        "critical"
    } else if score >= 7.0 {
        "high"
    } else if score >= 4.0 {
        "medium"
    } else {
        "low"
    }
}
