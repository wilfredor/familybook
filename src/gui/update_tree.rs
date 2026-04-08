use gpui::Context;

use super::messages::{
    AppMessage, BookMsg, DnaMsg, ExplorerMsg, FactsMsg, HistoricalMsg, MediaMsg, NotesMsg,
    ProjectMsg, SourcesMsg, SyncMsg, TreeMsg, UiMsg,
};
use super::{GpuiRoot, PendingProjectAction, View, i18n};

impl GpuiRoot {
    pub(crate) fn handle_tree_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── Tree ────────────────────────────────────────────────────────────
            AppMessage::LoadTreeForRoot(root_id) => {
                self.load_tree_for_root_async(root_id, false, cx);
            }
            AppMessage::ReloadTree => {
                let root = self.explorer.root_person_id.clone();
                self.load_tree_for_root_async(root, false, cx);
            }
            AppMessage::ExpandSiblings(pid) => {
                self.toggle_siblings_for_node(pid, cx);
            }
            AppMessage::CollapseSiblings(pid) => {
                self.tree.expanded_siblings.remove(&pid);
                cx.notify();
            }
            AppMessage::ToggleAncestors(pid) => {
                self.expand_parents_from(pid, cx);
            }
            AppMessage::ToggleChildren(pid) => {
                self.expand_children_from(pid, cx);
            }
            AppMessage::SetActiveSpouse(spouse_id) => {
                self.set_active_spouse(spouse_id, cx);
            }
            AppMessage::ToggleSpouseMenu => {
                self.tree.spouse_menu_open = !self.tree.spouse_menu_open;
                cx.notify();
            }
            AppMessage::OpenNodeAddMenu(pid) => {
                self.tree.node_add_menu_open = Some(pid);
                cx.notify();
            }
            AppMessage::CloseNodeAddMenu => {
                self.tree.node_add_menu_open = None;
                cx.notify();
            }
            AppMessage::SetPedigreeDepth(depth) => {
                self.tree.pedigree_depth = depth;
                cx.notify();
            }
            AppMessage::Tree(TreeMsg::SetTreeLayoutMode(mode))
            | AppMessage::SetTreeLayoutMode(mode) => {
                use crate::gui::views::tree::TreeLayoutMode;
                self.tree.layout_mode = mode;
                if mode == TreeLayoutMode::Descendants {
                    self.load_descendants_async(cx);
                } else {
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                }
                cx.notify();
            }
            AppMessage::Tree(TreeMsg::SetTreeFanChartStyle(style))
            | AppMessage::SetTreeFanChartStyle(style) => {
                self.tree.fan_chart_style = style;
                cx.notify();
            }
            AppMessage::Tree(TreeMsg::ExportTreeSvg) | AppMessage::ExportTreeSvg => {
                if let Err(e) = self.export_svg() {
                    self.set_error(format!("export SVG: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Tree(TreeMsg::ExportTreePdf) | AppMessage::ExportTreePdf => {
                if let Err(e) = self.export_pdf() {
                    self.set_error(format!("export PDF: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::PrintTree => {
                if let Err(e) = self.print_tree() {
                    self.set_error(format!("print tree: {e:#}"));
                    cx.notify();
                }
            }

            AppMessage::Tree(TreeMsg::ToggleDescendantsSection)
            | AppMessage::ToggleDescendantsSection => {
                if self.explorer.descendants_loading {
                    return;
                }
                if self.explorer.person_descendants.is_some() {
                    self.explorer.descendants_expanded = !self.explorer.descendants_expanded;
                    cx.notify();
                    return;
                }
                let person_id = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone());
                let Some(person_id) = person_id else {
                    return;
                };
                self.explorer.descendants_loading = true;
                self.explorer.descendants_expanded = true;
                cx.notify();
                let db_path = self.db_path.clone();
                cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let pid = person_id.clone();
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let conn = familybook::db::open_connection(&db_path)?;
                                familybook::db::tree::load_descendants_tree(&conn, &pid, 6)
                            })
                            .await;
                        this.update(&mut cx, |this, cx| {
                            this.explorer.descendants_loading = false;
                            match result {
                                Ok(tree) => {
                                    this.handle_message(
                                        AppMessage::DescendantsLoaded(std::sync::Arc::new(tree)),
                                        cx,
                                    );
                                }
                                Err(err) => {
                                    this.explorer.descendants_expanded = false;
                                    this.set_error(format!("load descendants: {err:#}"));
                                    cx.notify();
                                }
                            }
                        })
                        .ok();
                    }
                })
                .detach();
            }

            _ => {}
        }
    }
}
