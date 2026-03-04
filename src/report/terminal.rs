use colored::Colorize;
use comfy_table::{Cell, Color, ContentArrangement, Table};

use super::{GeistReport, MemberReport};

pub fn render(report: &GeistReport) {
    println!();
    println!(
        "{}",
        format!("  👻 crategeist report: {}", report.project_name)
            .bold()
            .white()
    );
    println!();

    render_security(report);
    render_timing(report);

    for member in &report.members {
        if report.members.len() > 1 {
            println!("  {}", format!("── {} ──", member.name).bold().cyan());
            println!();
        }
        render_unused(member);
        render_critical_path(member);
    }
}

fn render_security(report: &GeistReport) {
    let security = match &report.security {
        Some(s) => s,
        None => {
            println!("  {} {}", "security:".bold(), "skipped".dimmed());
            println!();
            return;
        }
    };

    println!("  {}", "security".bold().red());
    println!();

    if security.vulnerabilities.is_empty() && security.warnings.is_empty() {
        println!("  {}", "no known vulnerabilities found".green());
        println!();
        return;
    }

    if !security.vulnerabilities.is_empty() {
        let mut table = Table::new();
        table.set_content_arrangement(ContentArrangement::Dynamic);
        table.set_header(vec![
            Cell::new("ID").fg(Color::White),
            Cell::new("Package").fg(Color::White),
            Cell::new("Severity").fg(Color::White),
            Cell::new("Title").fg(Color::White),
        ]);

        for vuln in &security.vulnerabilities {
            let severity = vuln.severity.as_deref().unwrap_or("unknown");

            table.add_row(vec![
                Cell::new(&vuln.id),
                Cell::new(format!("{} v{}", vuln.package, vuln.version)),
                Cell::new(severity),
                Cell::new(&vuln.title),
            ]);
        }

        println!("{table}");
        println!();
    }

    if !security.warnings.is_empty() {
        println!("  {}", "warnings:".yellow());
        for w in &security.warnings {
            let title = w.title.as_deref().unwrap_or(&w.kind);
            println!(
                "    {} {} v{}: {}",
                "!".yellow(),
                w.package,
                w.version,
                title
            );
        }
        println!();
    }
}

fn render_timing(report: &GeistReport) {
    let timing = match &report.timing {
        Some(t) => t,
        None => {
            println!("  {} {}", "compile time:".bold(), "skipped".dimmed());
            println!();
            return;
        }
    };

    println!("  {}", "compile time".bold().blue());
    println!();

    let compiled = timing.compiled_timings();
    if compiled.is_empty() {
        println!("  {}", "all crates were cached (fresh)".dimmed());
        println!();
        return;
    }

    let total = timing.total_compiled_secs();

    let mut sorted: Vec<_> = compiled;
    sorted.sort_by(|a, b| b.duration_secs.partial_cmp(&a.duration_secs).unwrap());
    sorted.truncate(10);

    let mut table = Table::new();
    table.set_content_arrangement(ContentArrangement::Dynamic);
    table.set_header(vec![
        Cell::new("Crate").fg(Color::White),
        Cell::new("Duration").fg(Color::White),
        Cell::new("% Total").fg(Color::White),
    ]);

    for t in &sorted {
        let pct = if total > 0.0 {
            (t.duration_secs / total) * 100.0
        } else {
            0.0
        };
        table.add_row(vec![
            Cell::new(format!("{} v{}", t.name, t.version)),
            Cell::new(format!("{:.2}s", t.duration_secs)),
            Cell::new(format!("{:.1}%", pct)),
        ]);
    }

    println!("{table}");
    println!(
        "  total wall clock: {:.2}s | sum of crate times: {:.2}s",
        timing.total_wall_clock_secs, total
    );
    println!();
}

fn render_unused(member: &MemberReport) {
    println!("  {}", "dead dependencies".bold().yellow());
    println!();

    if member.unused.unused.is_empty() {
        println!("  {}", "no unused dependencies detected".green());
    } else {
        for dep in &member.unused.unused {
            println!(
                "    {} {} v{} — consider removing",
                "x".red(),
                dep.name,
                dep.version
            );
        }
        println!();
        println!(
            "  {}",
            "note: proc macros and build-only deps may be false positives".dimmed()
        );
    }

    println!("  {} source files scanned", member.unused.scanned_files);
    println!();
}

fn render_critical_path(member: &MemberReport) {
    println!("  {}", "build blockers".bold().magenta());
    println!();

    if member.critical_path.critical_path.is_empty() {
        println!("  {}", "could not determine critical path".dimmed());
    } else {
        println!("  {}:", "critical path (longest dependency chain)".dimmed());
        for (i, entry) in member.critical_path.critical_path.iter().enumerate() {
            let timing_str = entry
                .timing_secs
                .map(|t| format!(" ({:.2}s)", t))
                .unwrap_or_default();

            let connector = if i == member.critical_path.critical_path.len() - 1 {
                "└─"
            } else {
                "├─"
            };
            println!(
                "    {} {} v{}{}",
                connector, entry.name, entry.version, timing_str
            );
        }

        if let Some(total) = member.critical_path.total_path_time_secs {
            println!("  critical path total: {:.2}s", total);
        }
    }

    println!();

    if !member.critical_path.most_depended.is_empty() {
        let mut table = Table::new();
        table.set_content_arrangement(ContentArrangement::Dynamic);
        table.set_header(vec![
            Cell::new("Crate").fg(Color::White),
            Cell::new("Depended on by").fg(Color::White),
        ]);

        for dep in &member.critical_path.most_depended {
            table.add_row(vec![
                Cell::new(format!("{} v{}", dep.name, dep.version)),
                Cell::new(format!("{} crates", dep.reverse_dep_count)),
            ]);
        }

        println!("  {}:", "most depended-on crates".dimmed());
        println!("{table}");
        println!();
    }
}
