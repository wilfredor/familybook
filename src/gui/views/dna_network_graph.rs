/// DNA Match Network Graph (Análisis sub-tab 3).
///
/// Renders a force-layout-style cluster map: matches are shown as colored
/// circles grouped by IBD cluster (Leeds Method).  Each cluster sits in its
/// own quadrant; within a cluster nodes are arranged in a sub-circle.
///
/// Up to 60 matches are shown (top by cM).  Singletons (no cluster partner)
/// appear as small gray nodes around the outer ring.
use gpui::{Context, IntoElement, SharedString, canvas, div, prelude::*, px, rgb};

use familybook::dna::clustering::{cluster_color, compute_clusters};

use crate::gui::{GpuiRoot, i18n};

// ── Layout constants ──────────────────────────────────────────────────────────

/// Maximum nodes rendered (top-N by cM).
const MAX_NODES: usize = 60;
/// Radius of each node circle (px, unscaled).
const NODE_R: f32 = 10.0;
// ── Node description ──────────────────────────────────────────────────────────

struct GraphNode {
    /// Normalized canvas position [0, 1].
    x: f32,
    y: f32,
    color_hex: u32,
    name: String,
    cm: f64,
    cluster_id: Option<usize>,
}

// ── Layout ────────────────────────────────────────────────────────────────────

/// Build graph node positions from cluster data.
/// Returns (nodes, edges) where each edge is (node_idx_a, node_idx_b).
fn build_layout(
    items: &[familybook::dna::analysis::DnaMatchItem],
    min_match_cm: f64,
    min_seg_cm: f64,
) -> (Vec<GraphNode>, Vec<(usize, usize)>) {
    // Take top MAX_NODES matches by cM
    let mut ranked: Vec<&familybook::dna::analysis::DnaMatchItem> = items
        .iter()
        .filter(|m| m.total_cm.unwrap_or(0.0) >= min_match_cm)
        .collect();
    ranked.sort_by(|a, b| {
        b.total_cm
            .unwrap_or(0.0)
            .partial_cmp(&a.total_cm.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    ranked.truncate(MAX_NODES);

    if ranked.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let (clusters, _) = compute_clusters(items, min_match_cm, min_seg_cm);

    // Build name → cluster_id map
    let mut name_to_cluster: std::collections::HashMap<&str, usize> = Default::default();
    for c in &clusters {
        for name in &c.match_names {
            name_to_cluster.insert(name.as_str(), c.cluster_id);
        }
    }

    // Separate into clustered vs singleton
    let n_clusters = clusters.len();
    let cx_c = 0.5_f32; // canvas center
    let cy_c = 0.5_f32;

    // Place each cluster center on a circle
    let cluster_ring_r = if n_clusters <= 1 { 0.0 } else { 0.28 };
    let mut cluster_centers: Vec<(f32, f32)> = Vec::new();
    for i in 0..n_clusters {
        let angle = if n_clusters == 1 {
            0.0_f32
        } else {
            2.0 * std::f32::consts::PI * i as f32 / n_clusters as f32 - std::f32::consts::FRAC_PI_2
        };
        cluster_centers.push((
            cx_c + cluster_ring_r * angle.cos(),
            cy_c + cluster_ring_r * angle.sin(),
        ));
    }

    let mut nodes: Vec<GraphNode> = Vec::new();

    // Place clustered matches
    for (ci, cluster) in clusters.iter().enumerate() {
        let cc = cluster_centers[ci];
        let members: Vec<&str> = ranked
            .iter()
            .filter(|m| cluster.match_names.contains(&m.match_name))
            .map(|m| m.match_name.as_str())
            .collect();
        let n = members.len();
        // Sub-circle radius scales with cluster size
        let sub_r = (0.02 + 0.015 * (n as f32).sqrt()).min(0.18);
        for (j, name) in members.iter().enumerate() {
            let angle = 2.0 * std::f32::consts::PI * j as f32 / n.max(1) as f32;
            let x = cc.0 + sub_r * angle.cos();
            let y = cc.1 + sub_r * angle.sin();
            let m = ranked.iter().find(|m| m.match_name == *name);
            nodes.push(GraphNode {
                x: x.clamp(0.04, 0.96),
                y: y.clamp(0.04, 0.96),
                color_hex: cluster_color(ci),
                name: name.to_string(),
                cm: m.and_then(|m| m.total_cm).unwrap_or(0.0),
                cluster_id: Some(ci),
            });
        }
    }

    // Place singletons on outer ring
    let clustered_names: std::collections::HashSet<&str> = clusters
        .iter()
        .flat_map(|c| c.match_names.iter().map(|n| n.as_str()))
        .collect();
    let singletons: Vec<&&familybook::dna::analysis::DnaMatchItem> = ranked
        .iter()
        .filter(|m| !clustered_names.contains(m.match_name.as_str()))
        .collect();
    let n_sing = singletons.len();
    for (i, m) in singletons.iter().enumerate() {
        let angle = 2.0 * std::f32::consts::PI * i as f32 / n_sing.max(1) as f32
            - std::f32::consts::FRAC_PI_2;
        let r = 0.40;
        nodes.push(GraphNode {
            x: (cx_c + r * angle.cos()).clamp(0.04, 0.96),
            y: (cy_c + r * angle.sin()).clamp(0.04, 0.96),
            color_hex: 0x6B7280,
            name: m.match_name.clone(),
            cm: m.total_cm.unwrap_or(0.0),
            cluster_id: name_to_cluster.get(m.match_name.as_str()).copied(),
        });
    }

    // Edges: pairs of nodes in the same cluster (within-cluster only to avoid clutter)
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for ci in 0..n_clusters {
        let in_cluster: Vec<usize> = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.cluster_id == Some(ci))
            .map(|(i, _)| i)
            .collect();
        // Star topology: connect all to first node to avoid O(n²) edges
        if let Some(&hub) = in_cluster.first() {
            for &spoke in in_cluster.iter().skip(1) {
                edges.push((hub, spoke));
            }
        }
    }

    (nodes, edges)
}

// ── Render ────────────────────────────────────────────────────────────────────

impl GpuiRoot {
    pub(crate) fn render_dna_network_graph(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let t = i18n::t(self.lang);
        let theme = &self.theme;
        let bg_app = theme.tokens.colors.bg.app;
        let c_border = theme.tokens.colors.border.default;
        let c_panel = theme.tokens.colors.bg.panel;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dis = theme.tokens.colors.text.disabled;
        let c_accent = theme.tokens.colors.accent.default;

        let Some(ref resp) = self.dna.matches else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.dna_graph_load_hint),
                )
                .into_any_element();
        };

        if resp.items.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div()
                        .text_sm()
                        .text_color(c_dis)
                        .child(t.dna_graph_no_matches),
                )
                .into_any_element();
        }

        let min_match = self.dna.analysis_ui.cluster_min_match_cm;
        let min_seg = self.dna.analysis_ui.cluster_min_seg_cm;
        let selected = self.dna.matches_ui.selected.clone();

        let (nodes, edges) = build_layout(&resp.items, min_match, min_seg);

        if nodes.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(bg_app)
                .child(
                    div().text_sm().text_color(c_dis).child(
                        t.dna_graph_no_threshold
                            .replace("{}", &format!("{min_match:.0}")),
                    ),
                )
                .into_any_element();
        }

        // ── Stats bar ─────────────────────────────────────────────────────────
        let n_clustered = nodes.iter().filter(|n| n.cluster_id.is_some()).count();
        let n_sing = nodes.len() - n_clustered;
        let n_clusters = nodes
            .iter()
            .filter_map(|n| n.cluster_id)
            .collect::<std::collections::HashSet<_>>()
            .len();

        let stats_bar = div()
            .px_3()
            .py_1()
            .bg(c_panel)
            .border_b_1()
            .border_color(c_border)
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .child(div().text_xs().text_color(c_muted).child(format!(
                "{} {}",
                nodes.len(),
                t.dna_graph_nodes
            )))
            .child(
                div()
                    .text_xs()
                    .text_color(c_accent)
                    .child(format!("{n_clusters} {}", t.dna_graph_clusters)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c_dis)
                    .child(format!("{n_sing} {}", t.dna_graph_singletons)),
            )
            .child(div().flex_1())
            .child(
                div().text_xs().text_color(c_dis).child(
                    t.dna_graph_threshold
                        .replace("{}", &format!("{min_match:.0}")),
                ),
            );

        // ── Canvas: edges ─────────────────────────────────────────────────────
        // Pre-extract data for closures
        let edge_positions: Vec<(f32, f32, f32, f32, u32)> = edges
            .iter()
            .map(|(a, b)| {
                let na = &nodes[*a];
                let nb = &nodes[*b];
                (na.x, na.y, nb.x, nb.y, na.color_hex)
            })
            .collect();

        let edge_canvas = canvas(
            move |_, _, _| {},
            move |bounds, _, window: &mut gpui::Window, _| {
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                for (ax, ay, bx, by, _color_hex) in &edge_positions {
                    let x1 = ox + ax * w;
                    let y1 = oy + ay * h;
                    let x2 = ox + bx * w;
                    let y2 = oy + by * h;
                    // Draw a thin 1px line as a sequence of small quads
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(1.0);
                    let steps = (len / 2.0) as usize;
                    for step in 0..=steps {
                        let t = step as f32 / steps.max(1) as f32;
                        let px_ = x1 + t * dx;
                        let py_ = y1 + t * dy;
                        window.paint_quad(gpui::fill(
                            gpui::Bounds::new(
                                gpui::point(px(px_ - 0.5), px(py_ - 0.5)),
                                gpui::size(px(1.0), px(1.0)),
                            ),
                            gpui::Hsla {
                                h: 0.0,
                                s: 0.0,
                                l: 0.6,
                                a: 0.25,
                            },
                        ));
                    }
                }
            },
        )
        .absolute()
        .inset_0();

        // ── Nodes: positioned divs ────────────────────────────────────────────
        let mut graph_area = div()
            .relative()
            .size_full()
            .child(edge_canvas.into_any_element());

        for (node_idx, node) in nodes.iter().enumerate() {
            let is_selected = selected.as_deref() == Some(node.name.as_str());
            let node_color = gpui::Rgba::from(rgb(node.color_hex));
            let border_color = if is_selected {
                c_accent
            } else {
                node_color.into()
            };
            let r = if is_selected { NODE_R + 3.0 } else { NODE_R };
            let name_preview: String = if node.name.len() > 16 {
                format!("{}…", &node.name[..15])
            } else {
                node.name.clone()
            };
            let cm_label = if node.cm > 0.0 {
                format!("{:.0}", node.cm)
            } else {
                String::new()
            };

            let name_click = node.name.clone();
            let node_el = div()
                .id(SharedString::from(format!("graph_node_{node_idx}")))
                .absolute()
                // Position: x/y are 0-1 normalized; we use %-based left/top
                // GPUI supports .left(relative(f32)) for percentage
                .left(gpui::relative(node.x))
                .top(gpui::relative(node.y))
                // Offset by -r so the center aligns with the position
                .ml(px(-r))
                .mt(px(-r))
                .w(px(r * 2.0))
                .h(px(r * 2.0))
                .rounded_full()
                .bg(node_color)
                .border(px(if is_selected { 2.0 } else { 1.0 }))
                .border_color(border_color)
                .cursor_pointer()
                .hover(|h| h.opacity(0.8))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let new_sel = if this.dna.matches_ui.selected.as_deref() == Some(&name_click) {
                        None
                    } else {
                        Some(name_click.clone())
                    };
                    this.handle_message(crate::gui::messages::DnaMsg::SelectMatch(new_sel), cx);
                }))
                .child(
                    div()
                        .text_size(px(7.0))
                        .text_color(gpui::Hsla::from(rgb(0xFFFFFF_u32)))
                        .child(cm_label),
                );

            // Tooltip-style label above the node when selected
            let labeled = if is_selected {
                div()
                    .id(SharedString::from(format!("graph_label_{node_idx}")))
                    .absolute()
                    .left(gpui::relative(node.x))
                    .top(gpui::relative(node.y))
                    .ml(px(-50.0))
                    .mt(px(-(r + 18.0)))
                    .w(px(100.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_1()
                            .py_0p5()
                            .bg(c_panel)
                            .border_1()
                            .border_color(c_border)
                            .rounded(theme.corner(3.0))
                            .text_size(px(9.0))
                            .text_color(c_muted)
                            .text_center()
                            .child(name_preview),
                    )
                    .into_any_element()
            } else {
                div().into_any_element()
            };

            graph_area = graph_area.child(labeled).child(node_el);
        }

        // ── Legend ────────────────────────────────────────────────────────────
        let (clusters_for_legend, _) = compute_clusters(&resp.items, min_match, min_seg);
        let mut legend = div()
            .absolute()
            .bottom(px(8.0))
            .right(px(8.0))
            .p_2()
            .bg(c_panel)
            .border_1()
            .border_color(c_border)
            .rounded(theme.corner(4.0))
            .flex()
            .flex_col()
            .gap_0p5();
        for cluster in clusters_for_legend.iter().take(8) {
            let color = gpui::Rgba::from(rgb(cluster.color_hex));
            legend = legend.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(color))
                    .child(div().text_size(px(9.0)).text_color(c_muted).child(format!(
                            "{}) ",
                            t.dna_graph_cluster_label
                                .replacen("{}", &(cluster.cluster_id + 1).to_string(), 1)
                                .replacen("{}", &cluster.match_names.len().to_string(), 1)
                                .replacen("{:.0}", &format!("{:.0}", cluster.total_cm), 1),
                        ))),
            );
        }
        legend = legend.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .mt_1()
                .child(
                    div()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded_full()
                        .bg(gpui::Rgba::from(rgb(0x6B7280_u32))),
                )
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_dis)
                        .child(t.dna_graph_singleton),
                ),
        );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg_app)
            .child(stats_bar)
            .child(
                div()
                    .flex_grow()
                    .relative()
                    .overflow_hidden()
                    .child(graph_area)
                    .child(legend),
            )
            .into_any_element()
    }
}
