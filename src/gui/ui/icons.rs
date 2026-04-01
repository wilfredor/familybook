#![allow(dead_code)]
use gpui::{IntoElement, ParentElement, Styled};

/// Typed icon names for the application.
/// Each variant maps to an icon resource (emoji, SVG, or symbol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum IconName {
    // Navigation & Control
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    
    // Actions
    Plus,
    Edit,
    Delete,
    Search,
    Sync,
    Settings,
    
    // Family Tree
    Person,
    Tree,
    DNA,
    
    // Status & Info
    Check,
    Close,
    Warning,
    Info,
    Error,
    
    // Media & Documents
    Image,
    Video,
    Audio,
    Document,
    
    // Other
    Menu,
    Expand,
    Collapse,
}

impl IconName {
    /// Get the Unicode character or emoji representation for this icon.
    /// These can be replaced with SVG paths or proper icon assets later.
    pub fn symbol(self) -> &'static str {
        match self {
            // Navigation
            IconName::ArrowLeft => "◀",
            IconName::ArrowRight => "▶",
            IconName::ArrowUp => "▲",
            IconName::ArrowDown => "▼",
            
            // Actions
            IconName::Plus => "➕",
            IconName::Edit => "✏️",
            IconName::Delete => "🗑️",
            IconName::Search => "🔍",
            IconName::Sync => "🔄",
            IconName::Settings => "⚙️",
            
            // Family Tree
            IconName::Person => "👤",
            IconName::Tree => "🌳",
            IconName::DNA => "🧬",
            
            // Status
            IconName::Check => "✓",
            IconName::Close => "✕",
            IconName::Warning => "⚠️",
            IconName::Info => "ℹ️",
            IconName::Error => "❌",
            
            // Media
            IconName::Image => "🖼️",
            IconName::Video => "🎬",
            IconName::Audio => "🔊",
            IconName::Document => "📄",
            
            // Other
            IconName::Menu => "☰",
            IconName::Expand => "⬙",
            IconName::Collapse => "⬗",
        }
    }
}

/// Struct-based icon component.
/// Renders an icon with optional color and sizing from context.
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct Icon {
    name: IconName,
    /// Optional explicit size (in pixels).
    /// If not provided, inherits from parent text size.
    size: Option<gpui::Pixels>,
    /// Optional explicit color.
    /// If not provided, inherits from parent text color.
    color: Option<gpui::Hsla>,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: None,
            color: None,
        }
    }
    
    pub fn size(mut self, size: gpui::Pixels) -> Self {
        self.size = Some(size);
        self
    }
    
    pub fn color(mut self, color: gpui::Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl gpui::RenderOnce for Icon {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let mut element = gpui::div().child(self.name.symbol());
        
        if let Some(size) = self.size {
            element = element.text_size(size);
        }
        
        if let Some(color) = self.color {
            element = element.text_color(color);
        }
        
        element
    }
}
