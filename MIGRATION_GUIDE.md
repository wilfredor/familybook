# FamilyBook UI Refactoring - Migration Guide

This guide explains how to migrate views from the old functional API to the new Zed-style struct-based component API.

## Overview

The FamilyBook UI has been refactored to follow Zed's architectural patterns:
- **Before**: Theme passed as `&AppTheme` parameter to render functions
- **After**: Theme accessed via global context with `cx.theme()`

## Key Changes

### 1. Theme Access

**Old Pattern:**
```rust
pub fn render_explorer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = &self.theme;
    // use theme parameter
}
```

**New Pattern:**
```rust
pub fn render_explorer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme();  // Global context access
    // use theme from context
}
```

### 2. Components - From Functions to Structs

#### Button Component

**Old Pattern:**
```rust
button(theme, label, ButtonVariant::Primary, ControlSize::Md, false)
    .id("my_button")
    .on_click(cx.listener(|this, _, _, cx| { /* ... */ }))
```

**New Pattern:**
```rust
AppButton::new("my_button", label)
    .variant(ButtonVariant::Primary)
    .size(ControlSize::Md)
    // Note: on_click still needs to be chained after render
```

#### Panel Component

**Old Pattern:**
```rust
app_panel(theme, PanelVariant::Elevated)
    .p_2()
    .child(content)
```

**New Pattern:**
```rust
AppPanel::elevated()
    .p_2()
    .child(content)
```

Or:
```rust
AppPanel::new(PanelVariant::Elevated)
    .p_2()
    .child(content)
```

#### Badge Component

**Old Pattern:**
```rust
badge(theme, "Label", BadgeVariant::Success)
```

**New Pattern:**
```rust
AppBadge::new("Label", BadgeVariant::Success)
```

### 3. Layout Helpers

New layout helper functions reduce boilerplate:

```rust
use crate::gui::ui::{h_flex, v_flex, h_group, v_group};

// Horizontal flexbox with centered items
h_flex().gap_2()
    .child(left_content)
    .child(right_content)

// Vertical flexbox with gap
v_group()
    .child(top)
    .child(middle)
    .child(bottom)
```

### 4. Typography Styling

**Old Pattern:**
```rust
div()
    .text_size(theme.text_sm())
    .text_size(theme.text_ui_sm())
```

**New Pattern (with StyledTypography trait):**
```rust
div()
    .text_ui_sm(cx)  // Reads theme from context
```

### 5. Icons - Type-Safe

**Old Pattern:**
```rust
// String-based icon paths (no type safety)
img(path)
```

**New Pattern:**
```rust
use crate::gui::ui::Icon;

Icon::new(IconName::Person)
Icon::new(IconName::Tree).size(px(24.0))
Icon::new(IconName::Search).color(theme.tokens.colors.text.primary)
```

## Migration Checklist

### For Each View File:

- [ ] Replace `let theme = &self.theme` with `let theme = cx.theme()` (if needed for non-context functions)
- [ ] Replace `button(theme, ...)` with `AppButton::new(...).variant(...)`
- [ ] Replace `app_panel(theme, ...)` with `AppPanel::new(...)`
- [ ] Replace `badge(theme, ...)` with `AppBadge::new(...)`
- [ ] Replace `divider(theme)` with `AppDivider`
- [ ] Replace `section(theme, ...)` with `AppSection::new(...)`
- [ ] Replace manual `div().flex().flex_row()` with `h_flex()`
- [ ] Replace manual `div().flex().flex_col()` with `v_flex()`
- [ ] Replace icon strings with `Icon::new(IconName::...)`

## Implementation Priority

1. **High Impact, Low Risk:**
   - Panels, badges, dividers (no event listeners needed)
   - Layout helpers (pure visual changes)

2. **Medium Impact, Medium Risk:**
   - Buttons without event listeners
   - Icons with type safety

3. **Lower Priority (Can Stay Old for Now):**
   - Buttons with complex event listeners (old API still works)
   - Custom styled elements (old API still works)

## Backward Compatibility

The old functional API remains available:
- `button()` function still works
- `app_panel()` function still works
- `badge()` function still works
- Can mix old and new APIs in the same view

Views can be migrated gradually without breaking the application.

## Example: Migrate a Button

### Before:
```rust
button(theme, "Export", ButtonVariant::Secondary, ControlSize::Sm, false)
    .id("export_btn")
    .on_click(cx.listener(|this, _, _, cx| {
        this.export_data();
        cx.notify();
    }))
```

### After (Option 1 - Using struct):
```rust
AppButton::new("export_btn", "Export")
    .variant(ButtonVariant::Secondary)
    .size(ControlSize::Sm)
    // on_click must be applied to the rendered element
    .on_click(cx.listener(|this, _, _, cx| {
        this.export_data();
        cx.notify();
    }))
```

### After (Option 2 - Keep old API for now):
```rust
// Can still use old API while other components migrate
button(&cx.theme(), "Export", ButtonVariant::Secondary, ControlSize::Sm, false)
    .id("export_btn")
    .on_click(cx.listener(|this, _, _, cx| {
        this.export_data();
        cx.notify();
    }))
```

## Testing After Migration

Run tests to verify:
```bash
cargo test --lib
cargo build --release
```

All 80 tests should pass. No regressions expected.

## Questions?

Refer to:
- `src/gui/ui/primitives.rs` - Component struct definitions
- `src/gui/ui/layout.rs` - Layout helpers
- `src/gui/ui/icons.rs` - Icon system
- `src/gui/theme/` - Theme and styling system
