#[derive(Debug, Clone)]
pub(crate) enum HistoricalMsg {
    LoadAnniversaries,
    AnniversariesSetWindow(u32),
    YearSliderMouseDown { thumb: u8, screen_x: f32 },
    YearSliderMouseMove { screen_x: f32 },
    YearSliderMouseUp,
    #[allow(dead_code)]
    SetWikiLang(String),
    SetLangFilter(Option<String>),
    PageNext,
    PagePrev,
}
