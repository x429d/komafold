use crate::core::image_pipeline::{ImagePrefetcher, MetadataProbe, PageImageLoader};
use crate::core::localization::{LocKey, tf1};
use crate::core::ordering::{ChapterIndex, IndexedChapter};
use crate::core::persistence::AppPreferences;
use crate::core::reader_logic::{
    PageLayoutCalculator, ReaderInteraction, ReaderScrollAxis, ReaderSideZone, SpreadBuilder,
    WebtoonStripLayout,
};
use crate::models::{
    ChapterItem, FitMode, LayoutMode, MangaItem, MangaProgress, PageRenderQuality, PageSlot,
    PageSource, ReaderSpread, ReadingDirection,
};
use rune::{Live, Tx, Waker};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebtoonSeekRequest {
    pub id: u64,
    pub page: usize,
}

pub struct ReaderChromeState {
    pub is_side_visible: bool,
    pub is_side_hovered: bool,
    pub pointer_near_side: bool,
    pub hide_deadline: Option<Instant>,
}

impl Default for ReaderChromeState {
    fn default() -> Self {
        Self {
            is_side_visible: false,
            is_side_hovered: false,
            pointer_near_side: false,
            hide_deadline: None,
        }
    }
}

impl ReaderChromeState {
    const SIDE_REVEAL_ZONE: f32 = 20.0;
    const SIDE_KEEP_ALIVE_ZONE: f32 = 280.0;
    const HIDE_DELAY: Duration = Duration::from_millis(420);

    pub fn update_pointer(&mut self, x_from_left: f32, tx: &mut Tx) -> bool {
        let side_limit = if self.is_side_visible {
            Self::SIDE_KEEP_ALIVE_ZONE
        } else {
            Self::SIDE_REVEAL_ZONE
        };
        let near_side = x_from_left <= side_limit;
        if near_side == self.pointer_near_side {
            return false;
        }
        self.pointer_near_side = near_side;
        if near_side {
            let was_visible = self.is_side_visible;
            self.reveal_side();
            if !was_visible {
                tx.animated();
            }
            !was_visible
        } else {
            self.schedule_side_hide(tx);
            false
        }
    }

    pub fn pointer_exited(&mut self, tx: &mut Tx) -> bool {
        self.pointer_near_side = false;
        self.schedule_side_hide(tx);
        false
    }

    pub fn set_side_hovered(&mut self, hovering: bool, tx: &mut Tx) -> bool {
        if hovering == self.is_side_hovered {
            return false;
        }
        self.is_side_hovered = hovering;
        if hovering {
            let was_visible = self.is_side_visible;
            self.reveal_side();
            if !was_visible {
                tx.animated();
            }
            !was_visible
        } else {
            if !self.pointer_near_side {
                self.schedule_side_hide(tx);
            }
            false
        }
    }

    pub fn toggle_side(&mut self, tx: &mut Tx) {
        if self.is_side_visible {
            self.hide_all();
        } else {
            self.reveal_side();
        }
        tx.animated();
    }

    pub fn hide_all(&mut self) {
        self.hide_deadline = None;
        self.pointer_near_side = false;
        self.is_side_hovered = false;
        self.is_side_visible = false;
    }

    fn reveal_side(&mut self) {
        self.hide_deadline = None;
        self.is_side_visible = true;
    }

    fn schedule_side_hide(&mut self, tx: &mut Tx) {
        let now = Instant::now();
        self.hide_deadline = Some(now + Self::HIDE_DELAY);
        tx.wake_after(Self::HIDE_DELAY);
    }

    pub fn poll(&mut self, now: Instant) -> bool {
        if let Some(deadline) = self.hide_deadline
            && now >= deadline
        {
            self.hide_deadline = None;
            if !self.pointer_near_side && !self.is_side_hovered && self.is_side_visible {
                self.is_side_visible = false;
                return true;
            }
        }
        false
    }
}

pub struct MetadataResult {
    pub generation: u64,
    pub slots: Vec<PageSlot>,
    pub start_page: usize,
}

#[allow(dead_code)]
pub struct ReadingSession {
    pub id: Uuid,
    pub manga: MangaItem,
    pub chapter: ChapterItem,

    pub layout_mode: LayoutMode,
    pub fit_mode: FitMode,
    pub direction: ReadingDirection,
    pub cover_page_offset: bool,

    pub page_slots: Vec<PageSlot>,
    pub spreads: Vec<ReaderSpread>,
    pub spread_index: usize,
    pub current_page_index: usize,
    pub is_loading_chapter: bool,
    pub last_turn_forward: Option<bool>,

    // Zoom & pan camera (single/spread & webtoon)
    pub zoom: f32,
    pub pan: [f32; 2],
    pub live_zoom: Live<f32>,
    pub live_pan: Live<[f32; 2]>,
    pub viewport_size: [f32; 2],
    pub webtoon_scroll: Live<[f32; 2]>,
    last_tracked_scroll_y: f32,

    // Smooth animated zoom glide
    zoom_glide: Option<ZoomGlide>,

    // Drag / swipe / wheel gesture accumulators
    pub drag_pan_start: [f32; 2],
    pub is_dragging_pan: bool,
    pub pointer_zone: ReaderSideZone,
    pub last_pointer_viewport: [f32; 2],
    pub turn_offset: Live<[f32; 2]>,
    pub exiting_spread: Option<(usize, f32)>,
    pub peek_direction: Option<bool>,
    turn_glide: Option<TurnGlide>,
    pub wheel_accum: f32,
    pub wheel_gesture_dx: f32,
    pub wheel_gesture_dy: f32,
    pub wheel_last_dy: f32,
    pub wheel_momentum_accum: f32,
    pub wheel_fired: bool,
    pub wheel_in_phased_gesture: bool,
    pub wheel_gesture_axis: Option<ReaderScrollAxis>,
    pub wheel_last_event: Option<Instant>,
    pub last_wheel_step: Option<Instant>,

    // Chrome & overlays
    pub chrome: ReaderChromeState,
    pub toast: Option<String>,
    pub toast_deadline: Option<Instant>,
    pub seek_request: WebtoonSeekRequest,
    pub is_help_visible: bool,
    pub is_page_entry_visible: bool,
    pub is_chapter_picker_visible: bool,
    pub page_entry_edit: rune::TextEdit,
    pub chapter_query_edit: rune::TextEdit,

    // Scrubber hover state
    pub scrubber_hover_x: Option<f32>,
    pub scrubber_hovering: bool,
    pub scrubber_dragging: bool,

    // Async metadata loading
    metadata_generation: u64,
    metadata_rx: Option<mpsc::Receiver<MetadataResult>>,
    pub progress_deadline: Option<Instant>,
    pub pending_progress_write: bool,
}

#[derive(Clone, Copy, Debug)]
struct ZoomGlide {
    start_time: f64,
    duration: f64,
    from_zoom: f32,
    to_zoom: f32,
    from_pan: [f32; 2],
    to_pan: [f32; 2],
    anchor_viewport: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct TurnGlide {
    start_time: f64,
    duration: f64,
    from_x: f32,
    to_x: f32,
}

impl ReadingSession {
    pub const TURN_PAGE_GAP: f32 = 16.0;
    const PROGRESS_DELAY: Duration = Duration::from_millis(280);
    const TOAST_DURATION: Duration = Duration::from_millis(2400);

    pub fn new(
        manga: MangaItem,
        chapter: ChapterItem,
        start_page: usize,
        prefs: &AppPreferences,
        waker: Option<Waker>,
    ) -> Self {
        let mut session = Self {
            id: Uuid::new_v4(),
            manga,
            chapter,
            layout_mode: prefs.layout_mode,
            fit_mode: prefs.fit_mode,
            direction: prefs.direction,
            cover_page_offset: prefs.cover_page_offset,
            page_slots: Vec::new(),
            spreads: Vec::new(),
            spread_index: 0,
            current_page_index: 0,
            is_loading_chapter: true,
            last_turn_forward: None,
            zoom: 1.0,
            pan: [0.0, 0.0],
            live_zoom: Live::new(1.0),
            live_pan: Live::new([0.0, 0.0]),
            viewport_size: [1280.0, 820.0],
            webtoon_scroll: Live::new([0.0, 0.0]),
            last_tracked_scroll_y: 0.0,
            zoom_glide: None,
            drag_pan_start: [0.0, 0.0],
            is_dragging_pan: false,
            pointer_zone: ReaderSideZone::Middle,
            last_pointer_viewport: [640.0, 410.0],
            turn_offset: Live::new([0.0, 0.0]),
            exiting_spread: None,
            peek_direction: None,
            turn_glide: None,
            wheel_accum: 0.0,
            wheel_gesture_dx: 0.0,
            wheel_gesture_dy: 0.0,
            wheel_last_dy: 0.0,
            wheel_momentum_accum: 0.0,
            wheel_fired: false,
            wheel_in_phased_gesture: false,
            wheel_gesture_axis: None,
            wheel_last_event: None,
            last_wheel_step: None,
            chrome: ReaderChromeState::default(),
            toast: None,
            toast_deadline: None,
            seek_request: WebtoonSeekRequest { id: 0, page: 0 },
            is_help_visible: false,
            is_page_entry_visible: false,
            is_chapter_picker_visible: false,
            page_entry_edit: rune::TextEdit::new(""),
            chapter_query_edit: rune::TextEdit::new(""),
            scrubber_hover_x: None,
            scrubber_hovering: false,
            scrubber_dragging: false,
            metadata_generation: 0,
            metadata_rx: None,
            progress_deadline: None,
            pending_progress_write: false,
        };
        session.load_metadata(start_page, waker);
        session
    }

    pub fn load_metadata(&mut self, start_page: usize, waker: Option<Waker>) {
        self.metadata_generation = self.metadata_generation.wrapping_add(1);
        let generation = self.metadata_generation;
        self.is_loading_chapter = true;
        self.last_turn_forward = None;
        let pages = self.chapter.pages.clone();
        let sources: Vec<PageSource> = pages.iter().map(|p| p.source.clone()).collect();
        let (tx, rx) = mpsc::channel();
        self.metadata_rx = Some(rx);

        std::thread::Builder::new()
            .name("komafold-meta".into())
            .spawn(move || {
                PageImageLoader::prepare(&sources);
                let sizes = MetadataProbe::shared().sizes(&sources);
                let slots = pages
                    .into_iter()
                    .map(|p| {
                        let size = sizes.get(&p.source).copied().unwrap_or([1000.0, 1500.0]);
                        PageSlot::new(p.source, size)
                    })
                    .collect();
                let _ = tx.send(MetadataResult {
                    generation,
                    slots,
                    start_page,
                });
                if let Some(w) = waker {
                    w();
                }
            })
            .ok();
    }

    pub fn poll(&mut self, clock: f64, now: Instant, tx: &mut Tx) -> bool {
        let mut changed = false;

        if let Some(rx) = &self.metadata_rx
            && let Ok(res) = rx.try_recv()
            && res.generation == self.metadata_generation
        {
            self.metadata_rx = None;
            self.page_slots = res.slots;
            self.rebuild_spreads(res.start_page);
            self.is_loading_chapter = false;
            self.reset_camera_instant();
            if self.layout_mode == LayoutMode::Webtoon {
                self.scroll_webtoon_to_page(self.current_page_index, tx);
            } else {
                self.seek_request = WebtoonSeekRequest {
                    id: self.seek_request.id + 1,
                    page: self.current_page_index,
                };
            }
            self.update_prefetch();
            self.pending_progress_write = true;
            changed = true;
        }

        if self.chrome.poll(now) {
            tx.animated();
            changed = true;
        }

        if let Some(deadline) = self.toast_deadline
            && now >= deadline
        {
            self.toast_deadline = None;
            if self.toast.take().is_some() {
                tx.animated();
                changed = true;
            }
        }

        if let Some(deadline) = self.progress_deadline
            && now >= deadline
        {
            self.progress_deadline = None;
            self.pending_progress_write = true;
            changed = true;
        }

        if let Some(glide) = self.zoom_glide {
            let prev_quality = self.render_quality();
            let elapsed = (clock - glide.start_time).max(0.0);
            let t = (elapsed / glide.duration).clamp(0.0, 1.0) as f32;
            let eased = 1.0 - (1.0 - t).powi(3);
            let z = glide.from_zoom + (glide.to_zoom - glide.from_zoom) * eased;
            let mut needs_commit = true;
            if self.layout_mode == LayoutMode::Webtoon {
                let next_scroll = self.webtoon_scroll_for_zoom(
                    glide.from_zoom,
                    glide.from_pan,
                    z,
                    glide.anchor_viewport,
                );
                self.set_webtoon_zoom(z, next_scroll, tx);
            } else {
                let px = glide.from_pan[0] + (glide.to_pan[0] - glide.from_pan[0]) * eased;
                let py = glide.from_pan[1] + (glide.to_pan[1] - glide.from_pan[1]) * eased;
                self.set_camera(z, [px, py]);
                needs_commit = t >= 1.0
                    || self.chrome.is_side_visible
                    || self.render_quality() != prev_quality;
            }
            if t >= 1.0 {
                self.zoom_glide = None;
            } else {
                tx.wake_after(Duration::from_millis(6));
            }
            if needs_commit {
                changed = true;
            }
        }

        if let Some(glide) = self.turn_glide {
            let elapsed = (clock - glide.start_time).max(0.0);
            let t = (elapsed / glide.duration).clamp(0.0, 1.0) as f32;
            let eased = 1.0 - (1.0 - t).powi(3);
            let x = glide.from_x + (glide.to_x - glide.from_x) * eased;
            self.turn_offset.snap([x, 0.0]);
            if t >= 1.0 {
                self.turn_glide = None;
                self.exiting_spread = None;
                self.peek_direction = None;
                changed = true;
            } else {
                tx.wake_after(Duration::from_millis(6));
            }
        }

        if !changed && (self.zoom_glide.is_some() || self.turn_glide.is_some()) {
            tx.live_only();
        }

        if self.layout_mode == LayoutMode::Webtoon
            && !self.is_loading_chapter
            && !self.page_slots.is_empty()
            && self.zoom_glide.is_none()
        {
            let sy = self.webtoon_scroll.get()[1].max(0.0);
            if (sy - self.last_tracked_scroll_y).abs() > 0.5 {
                self.last_tracked_scroll_y = sy;
                let page = self.webtoon_page_at_scroll_y(sy);
                if page != self.current_page_index {
                    self.note_visible_page(page, tx);
                    changed = true;
                }
            }
        }

        changed
    }

    pub fn webtoon_page_at_scroll_y(&self, scroll_y: f32) -> usize {
        if self.page_slots.is_empty() {
            return 0;
        }
        let layout = WebtoonStripLayout::make(
            &self.page_slots,
            self.fit_mode,
            self.viewport_size,
            self.zoom,
        );
        let vh = self.viewport_size[1].max(1.0);
        let max_y = (layout.total_height - vh).max(0.0);
        if max_y > 1.0 && scroll_y >= max_y - 2.0 {
            self.page_slots.len().saturating_sub(1)
        } else {
            layout.page_index_containing_y(scroll_y + vh * 0.25)
        }
    }

    pub fn rebuild_spreads(&mut self, anchor_page: usize) {
        self.last_turn_forward = None;
        self.reset_turn_animation();
        self.spreads =
            SpreadBuilder::spreads(&self.page_slots, self.layout_mode, self.cover_page_offset);
        if self.spreads.is_empty() {
            self.spread_index = 0;
            self.current_page_index = 0;
            return;
        }
        let anchor = anchor_page.min(self.page_slots.len().saturating_sub(1));
        if let Some(idx) = self
            .spreads
            .iter()
            .position(|s| s.page_indices.contains(&anchor))
        {
            self.spread_index = idx;
        } else {
            self.spread_index = self.spread_index.min(self.spreads.len() - 1);
        }
        self.sync_page_index_to_spread();
    }

    fn sync_page_index_to_spread(&mut self) {
        if let Some(spread) = self.current_spread() {
            self.current_page_index = spread.page_indices.iter().copied().max().unwrap_or(0);
        }
    }

    pub fn current_spread(&self) -> Option<&ReaderSpread> {
        self.spreads.get(self.spread_index)
    }

    pub fn current_slots(&self) -> Vec<PageSlot> {
        let Some(spread) = self.current_spread() else {
            return Vec::new();
        };
        spread
            .page_indices
            .iter()
            .filter_map(|&idx| self.page_slots.get(idx).cloned())
            .collect()
    }

    pub fn current_display_slots(&self) -> Vec<PageSlot> {
        let mut slots = self.current_slots();
        if self.direction == ReadingDirection::Rtl {
            slots.reverse();
        }
        slots
    }

    pub fn total_pages(&self) -> usize {
        self.page_slots.len()
    }

    pub fn current_page_label(&self) -> String {
        let total = self.total_pages();
        if self.layout_mode == LayoutMode::Webtoon {
            if total == 0 {
                return "0 / 0".to_owned();
            }
            return format!("{} / {total}", self.current_page_index + 1);
        }
        let Some(spread) = self.current_spread() else {
            return format!("0 / {total}");
        };
        let mut pages: Vec<usize> = spread.page_indices.iter().map(|i| i + 1).collect();
        pages.sort_unstable();
        if pages.len() == 2 {
            format!("{}–{} / {total}", pages[0], pages[1])
        } else {
            format!("{} / {total}", pages.first().copied().unwrap_or(0))
        }
    }

    pub fn chapter_suffix(&self) -> Option<&str> {
        let ch = self.chapter.title.trim();
        let manga = self.manga.title.trim();
        if ch.is_empty() || ch.eq_ignore_ascii_case(manga) {
            None
        } else {
            Some(ch)
        }
    }

    pub fn chapter_entries(&self) -> Vec<IndexedChapter> {
        ChapterIndex::entries(&self.manga.chapters, self.chapter_query_edit.text.as_str())
    }

    pub fn is_chapter_completed(&self, chapter: &ChapterItem, mp: Option<&MangaProgress>) -> bool {
        mp.and_then(|m| m.chapters.get(&chapter.id))
            .is_some_and(|c| c.is_completed)
    }

    pub fn prefetch_sources(&self) -> Vec<PageSource> {
        if self.page_slots.is_empty() {
            return Vec::new();
        }
        let len = self.page_slots.len();
        let anchor = self.current_page_index.min(len - 1);
        let mut out = Vec::with_capacity(7);
        let offsets: [isize; 7] = [0, 1, -1, 2, 3, -2, 4];
        for delta in offsets {
            let idx = anchor as isize + delta;
            if idx >= 0 && (idx as usize) < len {
                out.push(self.page_slots[idx as usize].source.clone());
            }
        }
        out
    }

    pub fn update_prefetch(&self) {
        let sources = self.prefetch_sources();
        ImagePrefetcher::shared().update_prefetch_window(&sources);
    }

    pub fn render_quality(&self) -> PageRenderQuality {
        if self.zoom >= 2.2 {
            PageRenderQuality::High
        } else {
            PageRenderQuality::Standard
        }
    }

    pub fn set_demo_slots(&mut self, slots: Vec<PageSlot>, anchor_page: usize) {
        self.metadata_generation = self.metadata_generation.wrapping_add(1);
        self.metadata_rx = None;
        self.page_slots = slots;
        self.rebuild_spreads(anchor_page);
        self.is_loading_chapter = false;
    }

    // MARK: - Camera / Zoom / Pan

    pub fn reset_camera_instant(&mut self) {
        self.zoom_glide = None;
        if self.layout_mode == LayoutMode::Webtoon {
            self.set_camera(1.0, [0.0, 0.0]);
            return;
        }
        let base = self.content_base_size();
        let vh = self.viewport_size[1].max(1.0);
        let top_pan_y = ((base[1] - vh) / 2.0).max(0.0);
        self.set_camera(1.0, [0.0, top_pan_y]);
    }

    pub fn set_camera(&mut self, zoom: f32, pan: [f32; 2]) {
        let z = zoom.clamp(1.0, 5.0);
        let clamped_pan = self.clamp_pan(z, pan);
        self.zoom = z;
        self.pan = clamped_pan;
        self.live_zoom.set(z);
        self.live_pan.set(clamped_pan);
    }

    pub fn content_base_size(&self) -> [f32; 2] {
        if self.layout_mode == LayoutMode::Webtoon {
            let strip =
                WebtoonStripLayout::make(&self.page_slots, self.fit_mode, self.viewport_size, 1.0);
            return [strip.strip_width.max(1.0), strip.total_height.max(1.0)];
        }
        let slots = self.current_display_slots();
        if slots.is_empty() {
            return self.viewport_size;
        }
        let layout = PageLayoutCalculator::layout(&slots, self.fit_mode, self.viewport_size, 0.0);
        [layout.container_size[0], layout.container_size[1]]
    }

    pub fn can_pan(&self) -> bool {
        if self.zoom > 1.001 {
            return true;
        }
        let base = self.content_base_size();
        if self.layout_mode == LayoutMode::Webtoon {
            return base[0] > self.viewport_size[0] + 0.5;
        }
        base[0] > self.viewport_size[0] + 0.5 || base[1] > self.viewport_size[1] + 0.5
    }

    #[allow(dead_code)]
    pub fn fits_horizontally(&self) -> bool {
        let base = self.content_base_size();
        base[0] * self.zoom <= self.viewport_size[0] + 1.0
    }

    #[allow(dead_code)]
    pub fn fits_vertically(&self) -> bool {
        let base = self.content_base_size();
        base[1] * self.zoom <= self.viewport_size[1] + 1.0
    }

    pub fn webtoon_scroll_for_zoom(
        &self,
        from_zoom: f32,
        from_scroll: [f32; 2],
        to_zoom: f32,
        anchor_viewport: [f32; 2],
    ) -> [f32; 2] {
        if self.page_slots.is_empty() {
            return [0.0, 0.0];
        }
        let vw = self.viewport_size[0].floor().max(1.0);
        let vh = self.viewport_size[1].floor().max(1.0);
        let from_z = from_zoom.max(0.01);
        let to_z = to_zoom.clamp(1.0, 5.0);
        let ratio = to_z / from_z;

        let old_strip =
            WebtoonStripLayout::make(&self.page_slots, self.fit_mode, self.viewport_size, from_z);
        let new_strip =
            WebtoonStripLayout::make(&self.page_slots, self.fit_mode, self.viewport_size, to_z);

        let old_w = old_strip.strip_width.max(vw);
        let new_w = new_strip.strip_width.max(vw);
        let old_cx = old_w * 0.5;
        let new_cx = new_w * 0.5;

        let dx_from_center = (from_scroll[0] + anchor_viewport[0]) - old_cx;
        let max_sx = (new_w - vw).max(0.0);
        let next_sx = (new_cx + dx_from_center * ratio - anchor_viewport[0]).clamp(0.0, max_sx);

        let max_sy = (new_strip.total_height - vh).max(0.0);
        let next_sy =
            ((from_scroll[1] + anchor_viewport[1]) * ratio - anchor_viewport[1]).clamp(0.0, max_sy);

        [next_sx, next_sy]
    }

    fn set_webtoon_zoom(&mut self, zoom: f32, scroll: [f32; 2], tx: &mut Tx) {
        let z = zoom.clamp(1.0, 5.0);
        self.zoom = z;
        self.pan = [0.0, 0.0];
        self.live_zoom.set(z);
        self.live_pan.set([0.0, 0.0]);
        self.webtoon_scroll.set(scroll);
        tx.scroll_to_instant("webtoon-scroll", scroll[0], scroll[1]);
    }

    pub fn clamp_pan(&self, zoom: f32, pan: [f32; 2]) -> [f32; 2] {
        let base = self.content_base_size();
        let vw = self.viewport_size[0].max(1.0);
        let vh = self.viewport_size[1].max(1.0);
        let max_x = ((base[0] * zoom - vw) / 2.0).max(0.0);
        let max_y = ((base[1] * zoom - vh) / 2.0).max(0.0);
        [pan[0].clamp(-max_x, max_x), pan[1].clamp(-max_y, max_y)]
    }

    pub fn zoom_at(
        &mut self,
        target_zoom: f32,
        anchor_viewport: [f32; 2],
        animated: bool,
        tx: &mut Tx,
    ) {
        let next_z = target_zoom.clamp(1.0, 5.0);
        if self.layout_mode == LayoutMode::Webtoon {
            let from_scroll = self.webtoon_scroll.get();
            if !animated {
                self.zoom_glide = None;
                let next_scroll =
                    self.webtoon_scroll_for_zoom(self.zoom, from_scroll, next_z, anchor_viewport);
                self.set_webtoon_zoom(next_z, next_scroll, tx);
            } else {
                self.zoom_glide = Some(ZoomGlide {
                    start_time: tx.clock(),
                    duration: 0.28,
                    from_zoom: self.zoom,
                    to_zoom: next_z,
                    from_pan: from_scroll,
                    to_pan: [0.0, 0.0],
                    anchor_viewport,
                });
                tx.wake_after(Duration::ZERO);
            }
            return;
        }

        let cx = self.viewport_size[0] / 2.0;
        let cy = self.viewport_size[1] / 2.0;
        let ax = anchor_viewport[0] - cx;
        let ay = anchor_viewport[1] - cy;
        let ratio = next_z / self.zoom.max(0.01);
        let next_pan = if (next_z - 1.0).abs() < 0.001 {
            self.clamp_pan(1.0, [0.0, self.pan[1]])
        } else {
            self.clamp_pan(
                next_z,
                [
                    ax - (ax - self.pan[0]) * ratio,
                    ay - (ay - self.pan[1]) * ratio,
                ],
            )
        };
        if !animated {
            self.zoom_glide = None;
            self.set_camera(next_z, next_pan);
        } else {
            self.zoom_glide = Some(ZoomGlide {
                start_time: tx.clock(),
                duration: 0.28,
                from_zoom: self.zoom,
                to_zoom: next_z,
                from_pan: self.pan,
                to_pan: next_pan,
                anchor_viewport,
            });
            tx.wake_after(Duration::ZERO);
        }
    }

    pub fn zoom_in(&mut self, tx: &mut Tx) {
        let center = [self.viewport_size[0] / 2.0, self.viewport_size[1] / 2.0];
        self.zoom_at(self.zoom * 1.25, center, true, tx);
    }

    pub fn zoom_out(&mut self, tx: &mut Tx) {
        let center = [self.viewport_size[0] / 2.0, self.viewport_size[1] / 2.0];
        self.zoom_at(self.zoom / 1.25, center, true, tx);
    }

    pub fn reset_zoom(&mut self, animated: bool, tx: &mut Tx) {
        let center = [self.viewport_size[0] / 2.0, self.viewport_size[1] / 2.0];
        self.zoom_at(1.0, center, animated, tx);
    }

    pub fn smart_zoom_at(&mut self, at: [f32; 2], tx: &mut Tx) {
        let target = if self.zoom > 1.05 { 1.0 } else { 2.5 };
        self.zoom_at(target, at, true, tx);
    }

    /// Scroll down/up one screen height when zoomed or tall; returns true if consumed.
    pub fn scroll_screen(&mut self, forward: bool, tx: &mut Tx) -> bool {
        if self.layout_mode == LayoutMode::Webtoon {
            let layout = WebtoonStripLayout::make(
                &self.page_slots,
                self.fit_mode,
                self.viewport_size,
                self.zoom,
            );
            let vh = self.viewport_size[1].max(1.0);
            let max_y = (layout.total_height - vh).max(0.0);
            let step = vh * 0.85;
            let [cur_x, current] = self.webtoon_scroll.get();
            if forward && current < max_y - 1.0 {
                let target = (current + step).min(max_y);
                tx.scroll_to("webtoon-scroll", cur_x, target);
                return true;
            }
            if !forward && current > 1.0 {
                let target = (current - step).max(0.0);
                tx.scroll_to("webtoon-scroll", cur_x, target);
                return true;
            }
            return false;
        }

        let base = self.content_base_size();
        let vh = self.viewport_size[1].max(1.0);
        let max_y = ((base[1] * self.zoom - vh) / 2.0).max(0.0);
        if max_y <= 1.0 {
            return false;
        }
        let step = vh * 0.85;
        if forward && self.pan[1] > -max_y + 1.0 {
            let next_y = (self.pan[1] - step).max(-max_y);
            self.zoom_glide = Some(ZoomGlide {
                start_time: tx.clock(),
                duration: 0.20,
                from_zoom: self.zoom,
                to_zoom: self.zoom,
                from_pan: self.pan,
                to_pan: [self.pan[0], next_y],
                anchor_viewport: [self.viewport_size[0] * 0.5, self.viewport_size[1] * 0.5],
            });
            tx.wake_after(Duration::ZERO);
            return true;
        }
        if !forward && self.pan[1] < max_y - 1.0 {
            let next_y = (self.pan[1] + step).min(max_y);
            self.zoom_glide = Some(ZoomGlide {
                start_time: tx.clock(),
                duration: 0.20,
                from_zoom: self.zoom,
                to_zoom: self.zoom,
                from_pan: self.pan,
                to_pan: [self.pan[0], next_y],
                anchor_viewport: [self.viewport_size[0] * 0.5, self.viewport_size[1] * 0.5],
            });
            tx.wake_after(Duration::ZERO);
            return true;
        }
        false
    }

    // MARK: - Preferences mutations

    pub fn set_layout_mode(&mut self, mode: LayoutMode, prefs: &mut AppPreferences, tx: &mut Tx) {
        if self.layout_mode == mode {
            return;
        }
        self.layout_mode = mode;
        prefs.layout_mode = mode;
        prefs.save();
        self.rebuild_spreads(self.current_page_index);
        self.reset_camera_instant();
        if mode == LayoutMode::Webtoon {
            self.scroll_webtoon_to_page(self.current_page_index, tx);
        } else {
            self.seek_request = WebtoonSeekRequest {
                id: self.seek_request.id + 1,
                page: self.current_page_index,
            };
        }
    }

    pub fn set_fit_mode(&mut self, mode: FitMode, prefs: &mut AppPreferences, tx: &mut Tx) {
        if self.fit_mode == mode {
            return;
        }
        let webtoon_anchor =
            if self.layout_mode == LayoutMode::Webtoon && !self.page_slots.is_empty() {
                let old_strip = WebtoonStripLayout::make(
                    &self.page_slots,
                    self.fit_mode,
                    self.viewport_size,
                    self.zoom,
                );
                let old_sy = self.webtoon_scroll.get()[1].max(0.0);
                let page = old_strip.page_index_containing_y(old_sy);
                let top = old_strip.tops.get(page).copied().unwrap_or(0.0);
                let h = old_strip.heights.get(page).copied().unwrap_or(1.0).max(1.0);
                let frac = ((old_sy - top) / h).clamp(0.0, 1.0);
                Some((page, frac))
            } else {
                None
            };

        self.fit_mode = mode;
        prefs.fit_mode = mode;
        prefs.save();
        self.reset_turn_animation();
        self.reset_camera_instant();

        if let Some((page, frac)) = webtoon_anchor {
            let new_strip =
                WebtoonStripLayout::make(&self.page_slots, self.fit_mode, self.viewport_size, 1.0);
            let vh = self.viewport_size[1].max(1.0);
            let max_y = (new_strip.total_height - vh).max(0.0);
            let top = new_strip.tops.get(page).copied().unwrap_or(0.0);
            let h = new_strip.heights.get(page).copied().unwrap_or(1.0);
            let target_y = (top + frac * h).clamp(0.0, max_y);
            self.webtoon_scroll.set([0.0, target_y]);
            self.last_tracked_scroll_y = target_y;
            tx.scroll_to_instant("webtoon-scroll", 0.0, target_y);
        }
    }

    pub fn set_direction(&mut self, dir: ReadingDirection, prefs: &mut AppPreferences) {
        self.direction = dir;
        prefs.direction = dir;
        prefs.save();
    }

    pub fn toggle_direction(&mut self, prefs: &mut AppPreferences) {
        if self.layout_mode == LayoutMode::Webtoon {
            return;
        }
        let next = if self.direction == ReadingDirection::Rtl {
            ReadingDirection::Ltr
        } else {
            ReadingDirection::Rtl
        };
        self.set_direction(next, prefs);
    }

    pub fn set_cover_page_offset(&mut self, offset: bool, prefs: &mut AppPreferences) {
        if self.cover_page_offset == offset {
            return;
        }
        self.cover_page_offset = offset;
        prefs.cover_page_offset = offset;
        prefs.save();
        self.rebuild_spreads(self.current_page_index);
        self.reset_camera_instant();
    }

    pub fn toggle_cover_page_offset(&mut self, prefs: &mut AppPreferences) {
        self.set_cover_page_offset(!self.cover_page_offset, prefs);
    }

    // MARK: - Swipe & page-turn animation

    pub fn reset_turn_animation(&mut self) {
        self.turn_glide = None;
        self.exiting_spread = None;
        self.peek_direction = None;
        self.turn_offset.snap([0.0, 0.0]);
    }

    pub fn settle_turn_animation(&mut self) {
        if self.turn_glide.is_some() || self.exiting_spread.is_some() {
            self.reset_turn_animation();
        }
    }

    pub fn begin_swipe_gesture(&mut self) -> f32 {
        if self.exiting_spread.is_none()
            && self.turn_glide.is_some()
            && self.peek_direction.is_some()
        {
            self.turn_glide = None;
            self.turn_offset.get()[0]
        } else {
            self.settle_turn_animation();
            0.0
        }
    }

    pub fn rebound_swipe(&mut self, tx: &mut Tx) {
        let current_x = self.turn_offset.get()[0];
        self.exiting_spread = None;
        if current_x.abs() < 0.5 {
            self.turn_glide = None;
            self.peek_direction = None;
            self.turn_offset.snap([0.0, 0.0]);
            return;
        }
        self.turn_glide = Some(TurnGlide {
            start_time: tx.clock(),
            duration: 0.18,
            from_x: current_x,
            to_x: 0.0,
        });
        tx.wake_after(Duration::ZERO);
    }

    fn start_turn_to(&mut self, next_spread_idx: usize, moving_forward: bool, tx: &mut Tx) {
        let old_idx = self.spread_index;
        let from_right = ReaderInteraction::comes_from_right(moving_forward, self.direction);
        let step_width = self.viewport_size[0].max(320.0) + Self::TURN_PAGE_GAP;
        let current_x = self.turn_offset.get()[0];
        let exit_sign = if from_right { -1.0 } else { 1.0 };
        let start_x = if from_right { step_width } else { -step_width } + current_x;

        self.exiting_spread = (old_idx != next_spread_idx).then_some((old_idx, exit_sign));
        self.peek_direction = None;
        self.last_turn_forward = Some(moving_forward);
        self.spread_index = next_spread_idx;
        self.sync_page_index_to_spread();
        self.update_prefetch();
        self.pending_progress_write = true;

        self.turn_offset.snap([start_x, 0.0]);
        self.turn_glide = Some(TurnGlide {
            start_time: tx.clock(),
            duration: 0.16,
            from_x: start_x,
            to_x: 0.0,
        });
        tx.wake_after(Duration::ZERO);
    }

    // MARK: - Navigation

    /// Returns `Some(true)` if chapter advance needed, `Some(false)` if chapter retreat needed,
    /// `None` if handled within current chapter.
    pub fn next(&mut self, tx: &mut Tx) -> Option<bool> {
        match self.layout_mode {
            LayoutMode::Single | LayoutMode::Spread => {
                if self.spread_index + 1 < self.spreads.len() {
                    self.reset_camera_instant();
                    self.start_turn_to(self.spread_index + 1, true, tx);
                    None
                } else {
                    Some(true)
                }
            }
            LayoutMode::Webtoon => {
                if self.current_page_index + 1 < self.page_slots.len() {
                    self.seek_webtoon(self.current_page_index + 1, tx);
                    None
                } else {
                    Some(true)
                }
            }
        }
    }

    pub fn previous(&mut self, tx: &mut Tx) -> Option<bool> {
        match self.layout_mode {
            LayoutMode::Single | LayoutMode::Spread => {
                if self.spread_index > 0 {
                    self.reset_camera_instant();
                    self.start_turn_to(self.spread_index - 1, false, tx);
                    None
                } else {
                    Some(false)
                }
            }
            LayoutMode::Webtoon => {
                if self.current_page_index > 0 {
                    self.seek_webtoon(self.current_page_index - 1, tx);
                    None
                } else {
                    Some(false)
                }
            }
        }
    }

    pub fn go_to_page(&mut self, page: usize, tx: &mut Tx) {
        if self.page_slots.is_empty() {
            return;
        }
        let target = page.min(self.page_slots.len() - 1);
        match self.layout_mode {
            LayoutMode::Single | LayoutMode::Spread => {
                self.reset_camera_instant();
                if let Some(idx) = self
                    .spreads
                    .iter()
                    .position(|s| s.page_indices.contains(&target))
                {
                    if idx != self.spread_index {
                        let moving_forward = idx > self.spread_index;
                        self.start_turn_to(idx, moving_forward, tx);
                    } else {
                        self.reset_turn_animation();
                        self.last_turn_forward = None;
                        self.sync_page_index_to_spread();
                        self.update_prefetch();
                        self.pending_progress_write = true;
                    }
                }
            }
            LayoutMode::Webtoon => {
                self.seek_webtoon(target, tx);
            }
        }
    }

    fn scroll_webtoon_to_page(&mut self, page: usize, tx: &mut Tx) {
        let clamped = page.min(self.page_slots.len().saturating_sub(1));
        self.current_page_index = clamped;
        self.seek_request = WebtoonSeekRequest {
            id: self.seek_request.id + 1,
            page: clamped,
        };
        let layout = WebtoonStripLayout::make(
            &self.page_slots,
            self.fit_mode,
            self.viewport_size,
            self.zoom,
        );
        let vh = self.viewport_size[1].max(1.0);
        let max_y = (layout.total_height - vh).max(0.0);
        let target_y = layout
            .tops
            .get(clamped)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, max_y);
        self.webtoon_scroll.set([0.0, target_y]);
        self.last_tracked_scroll_y = target_y;
        tx.scroll_to_instant("webtoon-scroll", 0.0, target_y);
    }

    fn seek_webtoon(&mut self, page: usize, tx: &mut Tx) {
        self.reset_camera_instant();
        self.scroll_webtoon_to_page(page, tx);
        self.update_prefetch();
        self.pending_progress_write = true;
    }

    pub fn note_visible_page(&mut self, index: usize, tx: &mut Tx) {
        if self.page_slots.is_empty() {
            return;
        }
        let clamped = index.min(self.page_slots.len() - 1);
        if clamped == self.current_page_index {
            return;
        }
        self.current_page_index = clamped;
        self.update_prefetch();
        self.progress_deadline = Some(Instant::now() + Self::PROGRESS_DELAY);
        tx.wake_after(Self::PROGRESS_DELAY);
    }

    pub fn switch_to(
        &mut self,
        new_manga: MangaItem,
        new_chapter: ChapterItem,
        start_page: usize,
        waker: Option<Waker>,
        tx: &mut Tx,
    ) {
        let prev_id = self.manga.id.clone();
        self.manga = new_manga.clone();
        self.chapter = new_chapter.clone();
        self.page_slots.clear();
        self.spreads.clear();
        self.spread_index = 0;
        self.current_page_index = 0;
        self.last_tracked_scroll_y = 0.0;
        self.last_turn_forward = None;
        self.reset_turn_animation();
        self.is_dragging_pan = false;
        self.wheel_accum = 0.0;
        self.wheel_gesture_dx = 0.0;
        self.wheel_gesture_dy = 0.0;
        self.wheel_last_dy = 0.0;
        self.wheel_momentum_accum = 0.0;
        self.wheel_fired = false;
        self.wheel_in_phased_gesture = false;
        self.wheel_gesture_axis = None;
        self.wheel_last_event = None;
        self.reset_camera_instant();
        self.is_loading_chapter = true;
        self.is_chapter_picker_visible = false;
        self.chapter_query_edit.clear();
        self.seek_request = WebtoonSeekRequest { id: 0, page: 0 };
        self.load_metadata(start_page, waker);

        let subtitle = if new_manga.id == prev_id {
            new_chapter.title
        } else {
            format!("{} · {}", new_manga.title, new_chapter.title)
        };
        self.show_toast(tf1(LocKey::ToastNextUp, subtitle), tx);
    }

    // MARK: - Overlays & Toast

    pub fn show_help(&mut self) {
        self.is_page_entry_visible = false;
        self.page_entry_edit.clear();
        self.is_chapter_picker_visible = false;
        self.chapter_query_edit.clear();
        self.is_help_visible = true;
        self.chrome.hide_all();
    }

    pub fn hide_help(&mut self) {
        self.is_help_visible = false;
    }

    pub fn toggle_help(&mut self) {
        if self.is_help_visible {
            self.hide_help();
        } else {
            self.show_help();
        }
    }

    pub fn show_chapter_picker(&mut self, tx: &mut Tx) {
        if self.manga.chapters.is_empty() {
            return;
        }
        self.is_help_visible = false;
        self.is_page_entry_visible = false;
        self.page_entry_edit.clear();
        self.chapter_query_edit.clear();
        self.is_chapter_picker_visible = true;
        self.chrome.hide_all();
        tx.focus("chapter-picker-search", true);
    }

    pub fn hide_chapter_picker(&mut self) {
        self.is_chapter_picker_visible = false;
        self.chapter_query_edit.clear();
    }

    pub fn toggle_chapter_picker(&mut self, tx: &mut Tx) {
        if self.is_chapter_picker_visible {
            self.hide_chapter_picker();
        } else {
            self.show_chapter_picker(tx);
        }
    }

    pub fn begin_page_entry(&mut self, tx: &mut Tx) {
        if self.page_slots.is_empty() {
            return;
        }
        self.is_help_visible = false;
        self.is_chapter_picker_visible = false;
        self.chapter_query_edit.clear();
        self.is_page_entry_visible = true;
        self.page_entry_edit.clear();
        self.chrome.hide_all();
        tx.focus("page-entry-input", true);
    }

    pub fn cancel_page_entry(&mut self) {
        self.is_page_entry_visible = false;
        self.page_entry_edit.clear();
    }

    pub fn commit_page_entry(&mut self, tx: &mut Tx) {
        if !self.is_page_entry_visible {
            return;
        }
        let text = self.page_entry_edit.text.as_str().to_owned();
        self.is_page_entry_visible = false;
        self.page_entry_edit.clear();

        let total = self.total_pages();
        if let Some(index) = crate::core::reader_logic::ReaderInteraction::page_index(&text, total)
        {
            self.go_to_page(index, tx);
        } else {
            self.show_toast(tf1(LocKey::ToastInvalidPage, total), tx);
        }
    }

    pub fn show_toast(&mut self, message: impl Into<String>, tx: &mut Tx) {
        self.toast = Some(message.into());
        self.toast_deadline = Some(Instant::now() + Self::TOAST_DURATION);
        tx.wake_after(Self::TOAST_DURATION);
    }

    #[allow(dead_code)]
    pub fn progress_record_needed(&mut self) -> Option<(MangaItem, ChapterItem, usize, bool)> {
        if !self.pending_progress_write || self.page_slots.is_empty() {
            return None;
        }
        self.pending_progress_write = false;
        let completed = self.current_page_index >= self.page_slots.len() - 1;
        Some((
            self.manga.clone(),
            self.chapter.clone(),
            self.current_page_index,
            completed,
        ))
    }

    pub fn current_progress_snapshot(&self) -> Option<(MangaItem, ChapterItem, usize, bool)> {
        if self.page_slots.is_empty() {
            return None;
        }
        let completed = self.current_page_index >= self.page_slots.len() - 1;
        Some((
            self.manga.clone(),
            self.chapter.clone(),
            self.current_page_index,
            completed,
        ))
    }
}
