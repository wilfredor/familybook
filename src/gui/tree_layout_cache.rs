use super::*;
use crate::gui::views::tree_types::{GraphLayout, TreeLayoutCache};

impl GpuiRoot {
    /// Increment `tree_version`, invalidating the layout cache.
    pub(crate) fn invalidate_tree_layout(&mut self) {
        self.layout.tree_version = self.layout.tree_version.wrapping_add(1);
        self.layout.tree_layout_cache = None;
    }

    /// Get the cached tree layout if still valid, otherwise return `None`.
    ///
    /// Full wiring into the render loop (computing and storing the layout on
    /// cache miss) is deferred to a follow-up change.
    #[allow(dead_code)]
    pub(crate) fn tree_layout_cached(&self) -> Option<&GraphLayout> {
        let cache = self.layout.tree_layout_cache.as_ref()?;
        if cache.version == self.layout.tree_version {
            Some(&cache.layout)
        } else {
            None
        }
    }

    /// Store a freshly-computed layout in the cache, tagged with the current
    /// `tree_version`.
    #[allow(dead_code)]
    pub(crate) fn store_tree_layout_cache(&mut self, layout: GraphLayout) {
        self.layout.tree_layout_cache = Some(TreeLayoutCache {
            version: self.layout.tree_version,
            layout,
        });
    }
}
