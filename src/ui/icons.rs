//! Bộ icon của peaTag: SVG 24×24 dạng nét mảnh, được GPUI tô theo `text_color`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Upload,
    FileCode,
    Plus,
    Refresh,
    Sun,
    Moon,
    Monitor,
    X,
    Code,
    Eye,
    Play,
    Tag,
    Globe,
    Alert,
    CheckCircle,
    Info,
    Trash,
    Columns,
    ChevronRight,
    Sliders,
    Chart,
    Folder,
}

impl Icon {
    pub const ALL: &'static [Icon] = &[
        Icon::Upload,
        Icon::FileCode,
        Icon::Plus,
        Icon::Refresh,
        Icon::Sun,
        Icon::Moon,
        Icon::Monitor,
        Icon::X,
        Icon::Code,
        Icon::Eye,
        Icon::Play,
        Icon::Tag,
        Icon::Globe,
        Icon::Alert,
        Icon::CheckCircle,
        Icon::Info,
        Icon::Trash,
        Icon::Columns,
        Icon::ChevronRight,
        Icon::Sliders,
        Icon::Chart,
        Icon::Folder,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Icon::Upload => "upload",
            Icon::FileCode => "file-code",
            Icon::Plus => "plus",
            Icon::Refresh => "refresh",
            Icon::Sun => "sun",
            Icon::Moon => "moon",
            Icon::Monitor => "monitor",
            Icon::X => "x",
            Icon::Code => "code",
            Icon::Eye => "eye",
            Icon::Play => "play",
            Icon::Tag => "tag",
            Icon::Globe => "globe",
            Icon::Alert => "alert",
            Icon::CheckCircle => "check-circle",
            Icon::Info => "info",
            Icon::Trash => "trash",
            Icon::Columns => "columns",
            Icon::ChevronRight => "chevron-right",
            Icon::Sliders => "sliders",
            Icon::Chart => "chart",
            Icon::Folder => "folder",
        }
    }

    pub fn asset_path(self) -> String {
        format!("icons/{}.svg", self.name())
    }

    pub fn from_name(name: &str) -> Option<Icon> {
        Icon::ALL.iter().copied().find(|icon| icon.name() == name)
    }

    pub fn svg(self) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.body()
        )
    }

    fn body(self) -> &'static str {
        match self {
            Icon::Upload => r#"<path d="M12 15V4"/><path d="m7 9 5-5 5 5"/><path d="M20 15v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-3"/>"#,
            Icon::FileCode => r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/><path d="m10 12-2 2 2 2"/><path d="m14 16 2-2-2-2"/>"#,
            Icon::Plus => r#"<path d="M12 5v14"/><path d="M5 12h14"/>"#,
            Icon::Refresh => r#"<path d="M3 12a9 9 0 0 1 15.5-6.2L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-15.5 6.2L3 16"/><path d="M3 21v-5h5"/>"#,
            Icon::Sun => r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#,
            Icon::Moon => r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9z"/>"#,
            Icon::Monitor => r#"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"#,
            Icon::X => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
            Icon::Code => r#"<path d="m16 18 6-6-6-6"/><path d="m8 6-6 6 6 6"/>"#,
            Icon::Eye => r#"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/>"#,
            Icon::Play => r#"<path d="M7 4.5v15l12-7.5z" fill="black"/>"#,
            Icon::Tag => r#"<path d="M12.59 2.59A2 2 0 0 0 11.17 2H4a2 2 0 0 0-2 2v7.17a2 2 0 0 0 .59 1.42l8.7 8.7a2.43 2.43 0 0 0 3.42 0l6.58-6.58a2.43 2.43 0 0 0 0-3.42z"/><circle cx="7.5" cy="7.5" r="1.5"/>"#,
            Icon::Globe => r#"<circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>"#,
            Icon::Alert => r#"<circle cx="12" cy="12" r="10"/><path d="M12 8v4"/><path d="M12 16h.01"/>"#,
            Icon::CheckCircle => r#"<circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/>"#,
            Icon::Info => r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#,
            Icon::Trash => r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#,
            Icon::Columns => r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M12 3v18"/>"#,
            Icon::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
            Icon::Sliders => r#"<path d="M4 21v-7"/><path d="M4 10V3"/><path d="M12 21v-9"/><path d="M12 8V3"/><path d="M20 21v-5"/><path d="M20 12V3"/><path d="M2 14h4"/><path d="M10 8h4"/><path d="M18 16h4"/>"#,
            Icon::Chart => r#"<path d="M3 3v18h18"/><path d="M8 17v-4"/><path d="M13 17V8"/><path d="M18 17v-7"/>"#,
            Icon::Folder => r#"<path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2z"/>"#,
        }
    }
}
