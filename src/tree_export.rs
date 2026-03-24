#![allow(clippy::cast_precision_loss)]
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fmt::Write as _;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use familybook::db::tree::{FamilyTree, PedigreeTree, PersonSummary};
use printpdf::{
    BuiltinFont, Color as PdfColor, Line as PdfLine, Mm, PdfDocument, Point as PdfPoint,
    Polygon as PdfPolygon, Rgb as PdfRgb,
    path::{PaintMode, WindingOrder},
};

const NODE_RADIUS: f32 = 42.0;
const H_SPACING: f32 = 180.0;
const V_SPACING: f32 = 188.0;
const EDGE_BREAK_DISTANCE: f32 = 10.0;
const EXPORT_MARGIN: f32 = 70.0;
const NAME_MAX_CHARS: usize = 36;
const NAME_LINE_CHARS: usize = 18;

// Simple geometry types used by the PDF export layout.
#[derive(Debug, Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
}

impl Pt {
    fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

// [r, g, b] in 0.0..=1.0
type Rgb = [f32; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeRole {
    Root,
    Ancestor,
    Spouse,
    Child,
}

#[derive(Debug, Clone, Copy)]
enum EdgeRole {
    Parent,
    Spouse,
    Child,
}

#[derive(Debug, Clone)]
struct VisualNode {
    person_id: String,
    name: String,
    center: Pt,
    role: NodeRole,
    is_stub: bool,
}

#[derive(Debug, Clone, Copy)]
struct VisualEdge {
    from: usize,
    to: usize,
    role: EdgeRole,
}

#[derive(Debug, Clone)]
struct GraphLayout {
    nodes: Vec<VisualNode>,
    edges: Vec<VisualEdge>,
}

#[derive(Debug, Clone)]
struct ExportNode {
    center: Pt,
    name: String,
    role: NodeRole,
    is_stub: bool,
}

#[derive(Debug, Clone)]
struct ExportEdge {
    points: Vec<Pt>,
    role: EdgeRole,
}

#[derive(Debug, Clone)]
struct ExportLayout {
    width: f32,
    height: f32,
    nodes: Vec<ExportNode>,
    edges: Vec<ExportEdge>,
}

pub fn export_svg(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
    path: &Path,
) -> Result<()> {
    let layout = layout_from_sources(pedigree, family_tree)
        .ok_or_else(|| anyhow!("No hay datos de arbol para exportar"))?;
    let export = build_export_layout(&layout);

    let mut svg = String::new();
    writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
    writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="0 0 {:.0} {:.0}">"#,
        export.width, export.height, export.width, export.height
    )?;
    writeln!(
        svg,
        "  <rect width=\"100%\" height=\"100%\" fill=\"#f2f4f8\"/>"
    )?;

    for edge in &export.edges {
        let points = edge
            .points
            .iter()
            .map(|p| format!("{:.1},{:.1}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(" ");
        let color = html_color(edge_color(edge.role));
        writeln!(
            svg,
            r#"  <polyline points="{}" fill="none" stroke="{}" stroke-width="1.6"/>"#,
            points, color
        )?;
    }

    for node in &export.nodes {
        let fill = html_color(node_fill(node.role, node.is_stub));
        let stroke = html_color([0.72, 0.75, 0.81]);
        writeln!(
            svg,
            r#"  <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="1.2"/>"#,
            node.center.x, node.center.y, NODE_RADIUS, fill, stroke
        )?;

        for (line_idx, line) in wrap_name_lines(&node.name).iter().enumerate() {
            let y = node.center.y + NODE_RADIUS + 18.0 + line_idx as f32 * 14.0;
            writeln!(
                svg,
                "  <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"12\" fill=\"#26313f\" font-family=\"Arial, sans-serif\">{}</text>",
                node.center.x - NODE_RADIUS,
                y,
                xml_escape(line)
            )?;
        }
    }

    writeln!(svg, "</svg>")?;
    std::fs::write(path, svg).with_context(|| format!("write svg {}", path.display()))?;
    Ok(())
}

pub fn export_pdf(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
    path: &Path,
) -> Result<()> {
    let layout = layout_from_sources(pedigree, family_tree)
        .ok_or_else(|| anyhow!("No hay datos de arbol para exportar"))?;
    let export = build_export_layout(&layout);

    const PX_TO_MM: f32 = 0.264_583_32;

    let page_w = (export.width * PX_TO_MM).max(10.0);
    let page_h = (export.height * PX_TO_MM).max(10.0);

    let (doc, page, layer) = PdfDocument::new("FamilyBook Tree", Mm(page_w), Mm(page_h), "Tree");
    let layer_ref = doc.get_page(page).get_layer(layer);
    let font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .context("add builtin font")?;

    for edge in &export.edges {
        layer_ref.set_outline_color(to_pdf_color(edge_color(edge.role)));
        layer_ref.set_outline_thickness(1.3);

        let points = edge
            .points
            .iter()
            .map(|point| (to_pdf_point(*point, export.height, PX_TO_MM), false))
            .collect::<Vec<_>>();
        let line = PdfLine {
            points,
            is_closed: false,
        };
        layer_ref.add_line(line);
    }

    for node in &export.nodes {
        layer_ref.set_fill_color(to_pdf_color(node_fill(node.role, node.is_stub)));
        layer_ref.set_outline_color(to_pdf_color([0.72, 0.75, 0.81]));
        layer_ref.set_outline_thickness(0.9);

        let ring = circle_ring(node.center, NODE_RADIUS, export.height, PX_TO_MM);
        let polygon = PdfPolygon {
            rings: vec![ring],
            mode: PaintMode::FillStroke,
            winding_order: WindingOrder::NonZero,
        };
        layer_ref.add_polygon(polygon);

        layer_ref.set_fill_color(to_pdf_color([0.16, 0.20, 0.25]));
        for (line_idx, line) in wrap_name_lines(&node.name).iter().enumerate() {
            let x = (node.center.x - NODE_RADIUS) * PX_TO_MM;
            let y = (export.height - (node.center.y + NODE_RADIUS + 16.0 + line_idx as f32 * 14.0))
                * PX_TO_MM;
            layer_ref.use_text(line, 10.5, Mm(x), Mm(y), &font);
        }
    }

    let file = File::create(path).with_context(|| format!("create pdf {}", path.display()))?;
    let mut writer = BufWriter::new(file);
    doc.save(&mut writer).context("save tree pdf")?;
    Ok(())
}

fn layout_from_sources(
    pedigree: Option<&Arc<PedigreeTree>>,
    family_tree: Option<&Arc<FamilyTree>>,
) -> Option<GraphLayout> {
    let root = pedigree
        .as_ref()
        .map(|tree| tree.root.clone())
        .or_else(|| family_tree.as_ref().map(|tree| tree.root.clone()))?;

    let mut nodes = Vec::new();
    let mut node_index_by_id: HashMap<String, usize> = HashMap::new();
    let mut slot_person_by_id: HashMap<u32, String> = HashMap::new();
    let mut edges = Vec::new();

    let root_idx = insert_node(
        &mut nodes,
        &mut node_index_by_id,
        &root,
        Pt::new(0.0, 0.0),
        NodeRole::Root,
    );

    if let Some(pedigree) = pedigree {
        for level in &pedigree.levels {
            let total = level.nodes.len().max(1);
            let span = (total.saturating_sub(1) as f32) * H_SPACING;

            for (idx, node) in level.nodes.iter().enumerate() {
                let x = idx as f32 * H_SPACING - span / 2.0;
                let y = -(level.generation as f32) * V_SPACING;
                let role = if node.person.person_id == root.person_id {
                    NodeRole::Root
                } else {
                    NodeRole::Ancestor
                };
                let index = insert_node(
                    &mut nodes,
                    &mut node_index_by_id,
                    &node.person,
                    Pt::new(x, y),
                    role,
                );
                slot_person_by_id.insert(node.slot, nodes[index].person_id.clone());
            }
        }

        for edge in &pedigree.edges {
            let Some(from_id) = slot_person_by_id.get(&edge.from) else {
                continue;
            };
            let Some(to_id) = slot_person_by_id.get(&edge.to) else {
                continue;
            };
            let Some(from_idx) = node_index_by_id.get(from_id).copied() else {
                continue;
            };
            let Some(to_idx) = node_index_by_id.get(to_id).copied() else {
                continue;
            };
            if from_idx != to_idx {
                edges.push(VisualEdge {
                    from: from_idx,
                    to: to_idx,
                    role: EdgeRole::Parent,
                });
            }
        }
    }

    let mut spouse_ids = Vec::new();
    if let Some(family) = family_tree {
        let spouses = family_level_nodes(family, "spouse");
        for (idx, spouse) in spouses.iter().enumerate() {
            let x = (idx as f32 + 1.0) * H_SPACING;
            let spouse_idx = insert_node(
                &mut nodes,
                &mut node_index_by_id,
                spouse,
                Pt::new(x, 0.0),
                NodeRole::Spouse,
            );
            spouse_ids.push(nodes[spouse_idx].person_id.clone());
            if spouse_idx != root_idx {
                edges.push(VisualEdge {
                    from: root_idx,
                    to: spouse_idx,
                    role: EdgeRole::Spouse,
                });
            }
        }

        let children = family_level_nodes(family, "child");
        let total = children.len().max(1);
        let span = (total.saturating_sub(1) as f32) * H_SPACING;
        for (idx, child) in children.iter().enumerate() {
            let x = idx as f32 * H_SPACING - span / 2.0;
            let child_idx = insert_node(
                &mut nodes,
                &mut node_index_by_id,
                child,
                Pt::new(x, V_SPACING),
                NodeRole::Child,
            );
            if child_idx != root_idx {
                edges.push(VisualEdge {
                    from: root_idx,
                    to: child_idx,
                    role: EdgeRole::Child,
                });
            }
            if let Some(primary_spouse_id) = spouse_ids.first()
                && let Some(spouse_idx) = node_index_by_id.get(primary_spouse_id).copied()
                && spouse_idx != child_idx
            {
                edges.push(VisualEdge {
                    from: spouse_idx,
                    to: child_idx,
                    role: EdgeRole::Child,
                });
            }
        }
    }

    dedupe_edges(&mut edges);

    Some(GraphLayout { nodes, edges })
}

fn build_export_layout(layout: &GraphLayout) -> ExportLayout {
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;

    for node in &layout.nodes {
        min_x = min_x.min(node.center.x - NODE_RADIUS - 8.0);
        max_x = max_x.max(node.center.x + NODE_RADIUS + 8.0);
        min_y = min_y.min(node.center.y - NODE_RADIUS - 8.0);
        max_y = max_y.max(node.center.y + NODE_RADIUS + 52.0);
    }

    if layout.nodes.is_empty() {
        min_x = 0.0;
        max_x = 900.0;
        min_y = 0.0;
        max_y = 500.0;
    }

    let width = (max_x - min_x + EXPORT_MARGIN * 2.0).max(420.0);
    let height = (max_y - min_y + EXPORT_MARGIN * 2.0).max(320.0);

    let shift = Pt::new(-min_x + EXPORT_MARGIN, -min_y + EXPORT_MARGIN);

    let nodes = layout
        .nodes
        .iter()
        .map(|node| ExportNode {
            center: Pt::new(node.center.x + shift.x, node.center.y + shift.y),
            name: node.name.clone(),
            role: node.role,
            is_stub: node.is_stub,
        })
        .collect::<Vec<_>>();

    let edges = layout
        .edges
        .iter()
        .filter_map(|edge| {
            let from = layout.nodes.get(edge.from)?;
            let to = layout.nodes.get(edge.to)?;
            let from_shift = Pt::new(from.center.x + shift.x, from.center.y + shift.y);
            let to_shift = Pt::new(to.center.x + shift.x, to.center.y + shift.y);
            Some(ExportEdge {
                points: edge_points(edge.role, from_shift, to_shift, NODE_RADIUS),
                role: edge.role,
            })
        })
        .collect::<Vec<_>>();

    ExportLayout {
        width,
        height,
        nodes,
        edges,
    }
}

fn insert_node(
    nodes: &mut Vec<VisualNode>,
    index: &mut HashMap<String, usize>,
    person: &PersonSummary,
    center: Pt,
    role: NodeRole,
) -> usize {
    if let Some(existing_idx) = index.get(&person.person_id).copied() {
        if let Some(existing) = nodes.get_mut(existing_idx) {
            if role_priority(role) > role_priority(existing.role) {
                existing.role = role;
            }
            if role == NodeRole::Root {
                existing.center = center;
            }
        }
        return existing_idx;
    }

    let person_id = person.person_id.clone();
    let node = VisualNode {
        person_id: person_id.clone(),
        name: display_name(person),
        center,
        role,
        is_stub: person.is_stub == 1,
    };
    let idx = nodes.len();
    nodes.push(node);
    index.insert(person_id, idx);
    idx
}

const fn role_priority(role: NodeRole) -> u8 {
    match role {
        NodeRole::Root => 4,
        NodeRole::Child => 3,
        NodeRole::Spouse => 2,
        NodeRole::Ancestor => 1,
    }
}

fn family_level_nodes<'a>(tree: &'a FamilyTree, key: &str) -> &'a [PersonSummary] {
    tree.levels
        .iter()
        .find(|level| level.label.to_lowercase().contains(key))
        .map(|level| level.nodes.as_slice())
        .unwrap_or(&[])
}

fn dedupe_edges(edges: &mut Vec<VisualEdge>) {
    let mut seen = std::collections::HashSet::new();
    edges.retain(|edge| {
        let ordered = if edge.from <= edge.to {
            (edge.from, edge.to, edge.role as u8)
        } else {
            (edge.to, edge.from, edge.role as u8)
        };
        seen.insert(ordered)
    });
}

fn display_name(person: &PersonSummary) -> String {
    let base = person
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(person.person_id.as_str());
    let mut label = base.chars().take(NAME_MAX_CHARS).collect::<String>();
    if base.chars().count() > NAME_MAX_CHARS {
        label.push('…');
    }
    label
}

fn wrap_name_lines(name: &str) -> Vec<String> {
    let parts = name
        .split_whitespace()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut index = 0usize;

    for _ in 0..2 {
        if index >= parts.len() {
            break;
        }

        let mut line = String::new();
        while index < parts.len() {
            let word = parts[index];
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };

            if candidate.chars().count() <= NAME_LINE_CHARS {
                line = candidate;
                index += 1;
                continue;
            }

            if line.is_empty() {
                line = if NAME_LINE_CHARS > 1 {
                    let mut clipped = word
                        .chars()
                        .take(NAME_LINE_CHARS.saturating_sub(1))
                        .collect::<String>();
                    clipped.push('…');
                    clipped
                } else {
                    "…".to_string()
                };
                index += 1;
            }
            break;
        }

        if !line.is_empty() {
            lines.push(line);
        }
    }

    if index < parts.len()
        && let Some(last) = lines.last_mut()
    {
        if last.chars().count() >= NAME_LINE_CHARS {
            *last = if NAME_LINE_CHARS > 1 {
                let mut clipped = last
                    .chars()
                    .take(NAME_LINE_CHARS.saturating_sub(1))
                    .collect::<String>();
                clipped.push('…');
                clipped
            } else {
                "…".to_string()
            };
        } else {
            last.push('…');
        }
    }

    lines
}

fn node_fill(role: NodeRole, is_stub: bool) -> Rgb {
    if is_stub {
        return [0.90, 0.91, 0.93];
    }
    match role {
        NodeRole::Root => [0.76, 0.87, 0.98],
        NodeRole::Ancestor => [0.90, 0.94, 0.99],
        NodeRole::Spouse => [0.92, 0.96, 0.90],
        NodeRole::Child => [0.95, 0.90, 0.98],
    }
}

fn edge_color(role: EdgeRole) -> Rgb {
    match role {
        EdgeRole::Parent => [0.55, 0.61, 0.69],
        EdgeRole::Spouse => [0.46, 0.56, 0.73],
        EdgeRole::Child => [0.62, 0.55, 0.75],
    }
}

fn edge_points(role: EdgeRole, from_center: Pt, to_center: Pt, radius: f32) -> Vec<Pt> {
    let overlap = (radius * 0.12).clamp(1.0, 4.0);
    let anchor_radius = (radius - overlap).max(0.0);

    match role {
        EdgeRole::Spouse => {
            let direction = if to_center.x >= from_center.x {
                1.0
            } else {
                -1.0
            };
            let start = Pt::new(from_center.x + anchor_radius * direction, from_center.y);
            let end = Pt::new(to_center.x - anchor_radius * direction, to_center.y);
            vec![start, end]
        }
        EdgeRole::Parent | EdgeRole::Child => {
            let direction = if to_center.y >= from_center.y {
                1.0
            } else {
                -1.0
            };
            let start = Pt::new(from_center.x, from_center.y + anchor_radius * direction);
            let end = Pt::new(to_center.x, to_center.y - anchor_radius * direction);
            let elbow_y = start.y + EDGE_BREAK_DISTANCE * direction;
            vec![
                start,
                Pt::new(start.x, elbow_y),
                Pt::new(end.x, elbow_y),
                end,
            ]
        }
    }
}

fn html_color(color: Rgb) -> String {
    let r = (color[0] * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (color[1] * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (color[2] * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn to_pdf_color(color: Rgb) -> PdfColor {
    PdfColor::Rgb(PdfRgb::new(color[0], color[1], color[2], None))
}

fn to_pdf_point(point: Pt, export_height: f32, px_to_mm: f32) -> PdfPoint {
    PdfPoint::new(
        Mm(point.x * px_to_mm),
        Mm((export_height - point.y).max(0.0) * px_to_mm),
    )
}

fn circle_ring(
    center: Pt,
    radius: f32,
    export_height: f32,
    px_to_mm: f32,
) -> Vec<(PdfPoint, bool)> {
    let steps = 24;
    (0..=steps)
        .map(|idx| {
            let angle = (idx as f32 / steps as f32) * TAU;
            let x = center.x + radius * angle.cos();
            let y = center.y + radius * angle.sin();
            (to_pdf_point(Pt::new(x, y), export_height, px_to_mm), false)
        })
        .collect()
}
