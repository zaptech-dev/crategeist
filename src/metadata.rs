use anyhow::{Context, Result, bail};
use cargo_metadata::{Metadata, MetadataCommand, Package, PackageId, Resolve};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Parse name and version from a PackageId repr string.
/// Handles both formats:
///   - New: `registry+https://...#name@version` or `path+file:///...#name@version`
///   - Old: `name version (source)`
pub fn parse_package_id_repr(repr: &str) -> (String, String) {
    // New format: contains '#' with name@version after it
    if let Some(fragment) = repr.split('#').next_back() {
        if let Some((name, version)) = fragment.split_once('@') {
            return (name.to_string(), version.to_string());
        }
    }
    // Old format: "name version (...)"
    let parts: Vec<&str> = repr.split_whitespace().collect();
    (
        parts.first().unwrap_or(&"unknown").to_string(),
        parts.get(1).unwrap_or(&"?").to_string(),
    )
}

pub struct ProjectMetadata {
    pub metadata: Metadata,
    pub workspace_root: PathBuf,
}

impl ProjectMetadata {
    pub fn load(manifest_path: Option<&Path>) -> Result<Self> {
        let mut cmd = MetadataCommand::new();

        if let Some(path) = manifest_path {
            if !path.exists() {
                bail!("Cargo.toml not found at {}", path.display());
            }
            cmd.manifest_path(path);
        }

        let metadata = cmd
            .exec()
            .context("failed to load cargo metadata — is this a valid Rust project?")?;

        let workspace_root = metadata.workspace_root.clone().into();

        let lock_path: PathBuf = metadata.workspace_root.join("Cargo.lock").into();
        if !lock_path.exists() {
            bail!(
                "Cargo.lock not found at {} — run `cargo generate-lockfile` first",
                lock_path.display()
            );
        }

        Ok(Self {
            metadata,
            workspace_root,
        })
    }

    pub fn is_workspace(&self) -> bool {
        self.metadata.root_package().is_none()
    }

    pub fn project_name(&self) -> String {
        self.metadata
            .root_package()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| {
                // Use workspace directory name
                self.workspace_root
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "workspace".to_string())
            })
    }

    /// Returns workspace members, or a single-element vec for non-workspace projects.
    pub fn target_packages(&self, filter: &[String]) -> Vec<&Package> {
        let members: Vec<&Package> = self
            .metadata
            .workspace_members
            .iter()
            .filter_map(|id| self.metadata.packages.iter().find(|p| p.id == *id))
            .collect();

        if filter.is_empty() {
            members
        } else {
            members
                .into_iter()
                .filter(|p| filter.contains(&p.name))
                .collect()
        }
    }

    pub fn direct_deps_of(&self, package: &Package) -> Vec<&Package> {
        let resolve = match &self.metadata.resolve {
            Some(r) => r,
            None => return vec![],
        };

        let node = resolve.nodes.iter().find(|n| n.id == package.id);

        let node = match node {
            Some(n) => n,
            None => return vec![],
        };

        let dep_ids: Vec<&PackageId> = node.deps.iter().map(|d| &d.pkg).collect();

        self.metadata
            .packages
            .iter()
            .filter(|p| dep_ids.contains(&&p.id))
            .collect()
    }

    /// The source directory for a package (parent of its Cargo.toml).
    pub fn package_dir(&self, package: &Package) -> PathBuf {
        package
            .manifest_path
            .parent()
            .expect("manifest_path has no parent")
            .into()
    }

    pub fn resolve(&self) -> Option<&Resolve> {
        self.metadata.resolve.as_ref()
    }

    pub fn package_by_id(&self) -> HashMap<&PackageId, &Package> {
        self.metadata.packages.iter().map(|p| (&p.id, p)).collect()
    }
}
