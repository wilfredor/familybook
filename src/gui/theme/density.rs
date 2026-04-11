#[derive(Debug, Clone)]
pub struct RadiusTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
}

#[derive(Debug, Clone)]
pub struct SpaceTokens {
    pub s0: f32,
    pub s1: f32,
    pub s2: f32,
    pub s3: f32,
    pub s4: f32,
    pub s5: f32,
    pub s6: f32,
}

#[derive(Debug, Clone)]
pub struct ControlHeightTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
}

#[derive(Debug, Clone)]
pub struct IconSizeTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
}

#[derive(Debug, Clone)]
pub struct BorderWidthTokens {
    pub hairline: f32,
    pub default: f32,
}

#[derive(Debug, Clone)]
pub struct OpacityTokens {
    pub disabled: f32,
    pub subtle: f32,
}

#[derive(Debug, Clone)]
pub struct FocusRingTokens {
    pub width: f32,
}

#[derive(Debug, Clone)]
pub struct TransitionTokens {
    pub fast_ms: u64,
    pub minimal: bool,
}

/// Windows 95 system metrics (GetSystemMetrics at 96 DPI)
#[derive(Debug, Clone)]
pub struct Win95MetricsTokens {
    pub caption_height:        f32,  // 18.0 — SM_CYCAPTION
    pub caption_button_w:      f32,  // 16.0 — SM_CXSIZE
    pub caption_button_h:      f32,  // 14.0 — SM_CYSIZE
    pub scrollbar_width:       f32,  // 16.0 — SM_CXVSCROLL
    pub scrollbar_arrow_h:     f32,  // 16.0 — scrollbar arrow button height
    pub menu_item_height:      f32,  // 19.0 — SM_CYMENU
    pub menu_checkmark_size:   f32,  // 13.0 — SM_CXMENUCHECK
    pub checkbox_indicator:    f32,  // 13.0 — canonical checkbox/radio indicator
    pub tab_height:            f32,  // 20.0 — tab control height
    pub status_bar_height:     f32,  // 20.0 — status bar height
    pub toolbar_button_size:   f32,  // 24.0 — toolbar button size
    pub group_box_title_gap:   f32,  // 8.0  — gap for group box title
    pub progress_bar_height:   f32,  // 14.0 — progress bar height
    pub progress_chunk_width:  f32,  // 8.0  — progress bar chunk width
    pub progress_chunk_gap:    f32,  // 2.0  — gap between progress chunks
    pub dialog_margin:         f32,  // 11.0 — dialog outer margin (7 DLU vert)
    pub dialog_button_spacing: f32,  // 11.0 — button-to-button spacing (7 DLU)
    pub dialog_min_button_w:   f32,  // 75.0 — minimum button width (50 DLU)
}

impl Win95MetricsTokens {
    pub fn win95() -> Self {
        Self {
            caption_height:        18.0,
            caption_button_w:      16.0,
            caption_button_h:      14.0,
            scrollbar_width:       16.0,
            scrollbar_arrow_h:     16.0,
            menu_item_height:      19.0,
            menu_checkmark_size:   13.0,
            checkbox_indicator:    13.0,
            tab_height:            20.0,
            status_bar_height:     20.0,
            toolbar_button_size:   24.0,
            group_box_title_gap:   8.0,
            progress_bar_height:   14.0,
            progress_chunk_width:  8.0,
            progress_chunk_gap:    2.0,
            dialog_margin:         11.0,
            dialog_button_spacing: 11.0,
            dialog_min_button_w:   75.0,
        }
    }

    pub fn default_modern() -> Self {
        Self {
            caption_height:        28.0,
            caption_button_w:      12.0,
            caption_button_h:      12.0,
            scrollbar_width:       8.0,
            scrollbar_arrow_h:     8.0,
            menu_item_height:      28.0,
            menu_checkmark_size:   16.0,
            checkbox_indicator:    16.0,
            tab_height:            32.0,
            status_bar_height:     24.0,
            toolbar_button_size:   32.0,
            group_box_title_gap:   12.0,
            progress_bar_height:   8.0,
            progress_chunk_width:  0.0,
            progress_chunk_gap:    0.0,
            dialog_margin:         16.0,
            dialog_button_spacing: 8.0,
            dialog_min_button_w:   80.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DensityTokens {
    pub radius: RadiusTokens,
    pub space: SpaceTokens,
    pub control_height: ControlHeightTokens,
    pub icon: IconSizeTokens,
    pub border_width: BorderWidthTokens,
    pub opacity: OpacityTokens,
    pub focus_ring: FocusRingTokens,
    pub transition: TransitionTokens,
    pub win95_metrics: Win95MetricsTokens,
}

impl DensityTokens {
    pub fn compact() -> Self {
        Self {
            radius: RadiusTokens {
                xs: 2.0,
                sm: 3.0,
                md: 4.0,
            },
            space: SpaceTokens {
                s0: 0.0,
                s1: 2.0,
                s2: 4.0,
                s3: 6.0,
                s4: 8.0,
                s5: 12.0,
                s6: 16.0,
            },
            control_height: ControlHeightTokens {
                xs: 18.0,
                sm: 22.0,
                md: 28.0,
            },
            icon: IconSizeTokens {
                xs: 10.0,
                sm: 12.0,
                md: 14.0,
            },
            border_width: BorderWidthTokens {
                hairline: 1.0,
                default: 1.0,
            },
            opacity: OpacityTokens {
                disabled: 0.5,
                subtle: 0.82,
            },
            focus_ring: FocusRingTokens { width: 1.0 },
            transition: TransitionTokens {
                fast_ms: 90,
                minimal: true,
            },
            win95_metrics: Win95MetricsTokens::default_modern(),
        }
    }

    pub fn windows95() -> Self {
        Self {
            radius: RadiusTokens {
                xs: 0.0,
                sm: 0.0,
                md: 0.0,
            },
            space: SpaceTokens {
                s0: 0.0,
                s1: 2.0,
                s2: 4.0,
                s3: 6.0,
                s4: 8.0,
                s5: 11.0,
                s6: 16.0,
            },
            control_height: ControlHeightTokens {
                xs: 21.0,
                sm: 21.0,
                md: 23.0,
            },
            icon: IconSizeTokens {
                xs: 12.0,
                sm: 14.0,
                md: 16.0,
            },
            border_width: BorderWidthTokens {
                hairline: 1.0,
                default: 2.0,
            },
            opacity: OpacityTokens {
                disabled: 1.0,
                subtle: 1.0,
            },
            focus_ring: FocusRingTokens { width: 1.0 },
            transition: TransitionTokens {
                fast_ms: 0,
                minimal: true,
            },
            win95_metrics: Win95MetricsTokens::win95(),
        }
    }
}
