use cargo_metadata::{PackageId, Resolve};
use petgraph::graph::{DiGraph, NodeIndex};
use std::collections::HashMap;

use super::timing::CrateTiming;
use crate::metadata::parse_package_id_repr;

#[derive(Debug, Clone)]
struct CrateNode {
    name: String,
    version: String,
}

#[derive(Debug, Clone)]
pub struct CriticalPathEntry {
    pub name: String,
    pub version: String,
    pub timing_secs: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct MostDepended {
    pub name: String,
    pub version: String,
    pub reverse_dep_count: usize,
}

#[derive(Debug)]
pub struct CriticalPathReport {
    pub critical_path: Vec<CriticalPathEntry>,
    pub most_depended: Vec<MostDepended>,
    pub total_path_time_secs: Option<f64>,
}

pub fn analyze_critical_path(
    resolve: &Resolve,
    root_id: &PackageId,
    packages: &HashMap<&PackageId, &cargo_metadata::Package>,
    timings: Option<&[CrateTiming]>,
) -> CriticalPathReport {
    let mut graph = DiGraph::<CrateNode, ()>::new();
    let mut id_to_node: HashMap<&PackageId, NodeIndex> = HashMap::new();

    // Build graph nodes
    for node in &resolve.nodes {
        let (name, version) = packages
            .get(&node.id)
            .map(|p| (p.name.clone(), p.version.to_string()))
            .unwrap_or_else(|| parse_package_id_repr(&node.id.repr));

        let idx = graph.add_node(CrateNode { name, version });
        id_to_node.insert(&node.id, idx);
    }

    // Build edges: dependency -> dependent
    // If A depends on B, B must build before A
    // Edge direction: B -> A (B blocks A)
    for node in &resolve.nodes {
        if let Some(&dependent_idx) = id_to_node.get(&node.id) {
            for dep in &node.deps {
                if let Some(&dep_idx) = id_to_node.get(&dep.pkg) {
                    graph.add_edge(dep_idx, dependent_idx, ());
                }
            }
        }
    }

    // Timing lookup
    let timing_map: HashMap<String, f64> = timings
        .map(|ts| {
            ts.iter()
                .filter(|t| !t.fresh)
                .map(|t| (t.name.clone(), t.duration_secs))
                .collect()
        })
        .unwrap_or_default();

    // Longest path via topological DP
    let critical_path = compute_longest_path(&graph, root_id, &id_to_node, &timing_map);

    // Reverse dependency count (most-depended-on crates)
    let mut reverse_deps: HashMap<NodeIndex, usize> = HashMap::new();
    for node in &resolve.nodes {
        for dep in &node.deps {
            if let Some(&dep_idx) = id_to_node.get(&dep.pkg) {
                *reverse_deps.entry(dep_idx).or_insert(0) += 1;
            }
        }
    }

    let mut most_depended: Vec<MostDepended> = reverse_deps
        .iter()
        .map(|(&idx, &count)| {
            let node = &graph[idx];
            MostDepended {
                name: node.name.clone(),
                version: node.version.clone(),
                reverse_dep_count: count,
            }
        })
        .collect();

    most_depended.sort_by(|a, b| b.reverse_dep_count.cmp(&a.reverse_dep_count));
    most_depended.truncate(10);

    let total_path_time = if timing_map.is_empty() {
        None
    } else {
        Some(critical_path.iter().filter_map(|e| e.timing_secs).sum())
    };

    CriticalPathReport {
        critical_path,
        most_depended,
        total_path_time_secs: total_path_time,
    }
}

fn compute_longest_path(
    graph: &DiGraph<CrateNode, ()>,
    root_id: &PackageId,
    id_to_node: &HashMap<&PackageId, NodeIndex>,
    timing_map: &HashMap<String, f64>,
) -> Vec<CriticalPathEntry> {
    let root_idx = match id_to_node.get(root_id) {
        Some(&idx) => idx,
        None => return vec![],
    };

    // DP: dist[v] = longest path from any leaf to v
    let mut dist: HashMap<NodeIndex, f64> = HashMap::new();
    let mut predecessor: HashMap<NodeIndex, NodeIndex> = HashMap::new();

    // Use petgraph's topological sort
    let topo = match petgraph::algo::toposort(graph, None) {
        Ok(order) => order,
        Err(_) => return vec![], // cycle detected
    };

    for &node_idx in &topo {
        let node_weight = timing_map
            .get(&graph[node_idx].name)
            .copied()
            .unwrap_or(1.0); // default weight 1.0 if no timing

        let mut best_dist = 0.0f64;
        let mut best_pred = None;

        // Check all predecessors (incoming edges)
        for neighbor in graph.neighbors_directed(node_idx, petgraph::Direction::Incoming) {
            let candidate = dist.get(&neighbor).copied().unwrap_or(0.0);
            if candidate > best_dist {
                best_dist = candidate;
                best_pred = Some(neighbor);
            }
        }

        dist.insert(node_idx, best_dist + node_weight);
        if let Some(pred) = best_pred {
            predecessor.insert(node_idx, pred);
        }
    }

    // Trace back from root
    let mut path = Vec::new();
    let mut current = root_idx;
    loop {
        let node = &graph[current];
        path.push(CriticalPathEntry {
            name: node.name.clone(),
            version: node.version.clone(),
            timing_secs: timing_map.get(&node.name).copied(),
        });

        match predecessor.get(&current) {
            Some(&prev) => current = prev,
            None => break,
        }
    }

    path.reverse();
    path
}
