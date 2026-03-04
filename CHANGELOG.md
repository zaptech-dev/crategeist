# Changelog

## 0.1.0

Initial release.

- Security audit via RustSec advisory database
- Per-crate compile time measurement
- Dead dependency detection via source scanning
- Critical path analysis through dependency graph
- Most depended-on crates ranking
- Terminal output with colored tables
- Self-contained HTML report generation
- Workspace support with per-member analysis
- `-p`/`--package` flag for targeting specific workspace members
- `--skip-timing` and `--skip-security` flags
