mod draw;
mod input;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use crossterm::execute;
use crossterm::terminal::{
    self, EnterAlternateScreen, LeaveAlternateScreen, SetTitle, disable_raw_mode, enable_raw_mode,
};
use std::io::{self, Stdout, Write};
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthChar;

use crate::app::Modal;
pub use crate::theme::Rgb;
use crate::theme::*;

pub const NOTE: &str = "\u{f001}";

pub const PREV: &str = "\u{f048}";
pub const NEXT: &str = "\u{f051}";
pub const HEART_O: &str = "\u{f08a}";
pub const GEAR: &str = "\u{f013}";
pub const POWER: &str = "\u{f011}";
pub const REPEAT: &str = "\u{f01e}";
pub const RANDOM: &str = "\u{f074}";
pub const PLAY: &str = "\u{f04b}";
pub const PAUSE: &str = "\u{f04c}";
pub const HEART: &str = "\u{f004}";
pub const SEARCH: &str = "\u{f002}";
pub const VOL: &str = "\u{f028}";
pub const MUTE: &str = "\u{f026}";
pub const LIST: &str = "\u{f03a}";
pub const FOLDER: &str = "\u{f07b}";
pub const CLOCK: &str = "\u{f017}";
pub const PAW: &str = "\u{f1b0}";
pub const EXPAND: &str = "\u{f065}";

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
}

impl Style {
    pub const fn new(fg: Rgb, bg: Rgb) -> Self {
        Self {
            fg,
            bg,
            bold: false,
        }
    }

    pub const fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Cell {
    ch: char,
    style: Style,
    continuation: bool,
}

pub struct Canvas {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    transparent: bool,
    /// 弹窗打开进度 0..1，绘制时用来做滑入/滑出。
    anim: f32,
}

impl Canvas {
    pub fn new(width: usize, height: usize, style: Style, transparent: bool) -> Self {
        Self {
            width,
            height,
            cells: vec![
                Cell {
                    ch: ' ',
                    style,
                    continuation: false,
                };
                width * height
            ],
            transparent,
            anim: 1.0,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn set_anim(&mut self, anim: f32) {
        self.anim = anim.clamp(0.0, 1.0);
    }

    pub fn anim(&self) -> f32 {
        self.anim
    }

    /// 给整屏压一层底色，让弹窗浮起来。透明模式下不压，否则会画出实底。
    pub fn dim(&mut self, amount: f32) {
        if self.transparent {
            return;
        }
        let base = base();
        let amount = f64::from(amount);
        for cell in &mut self.cells {
            cell.style.fg = mix(cell.style.fg, base, amount);
            cell.style.bg = mix(cell.style.bg, base, amount);
        }
    }

    fn set(&mut self, x: usize, y: usize, ch: char, style: Style) {
        if x < self.width && y < self.height {
            let index = y * self.width + x;
            self.cells[index] = Cell {
                ch,
                style,
                continuation: false,
            };
        }
    }

    pub fn put(&mut self, x: usize, y: usize, text: &str, style: Style) -> usize {
        if y >= self.height {
            return x;
        }
        let mut column = x;
        for ch in text.chars() {
            let width = UnicodeWidthChar::width(ch).unwrap_or(0);
            if width == 0 {
                if column > 0 {
                    let previous = y * self.width + column - 1;
                    if !self.cells[previous].continuation {
                        self.cells[previous].ch = ch;
                    }
                }
                continue;
            }
            if column + width > self.width {
                break;
            }
            self.set(column, y, ch, style);
            for extra in 1..width {
                let index = y * self.width + column + extra;
                self.cells[index] = Cell {
                    ch: ' ',
                    style,
                    continuation: true,
                };
            }
            column += width;
        }
        column
    }

    pub fn fill(&mut self, x: usize, y: usize, width: usize, height: usize, style: Style) {
        for row in y..(y + height).min(self.height) {
            for column in x..(x + width).min(self.width) {
                self.set(column, row, ' ', style);
            }
        }
    }

    pub fn border(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        title: &str,
        style: Style,
    ) {
        if width < 2 || height < 2 {
            return;
        }
        let right = x + width - 1;
        let bottom = y + height - 1;
        self.put(x, y, "╭", style);
        self.put(right, y, "╮", style);
        self.put(x, bottom, "╰", style);
        self.put(right, bottom, "╯", style);
        for column in x + 1..right {
            self.put(column, y, "─", style);
            self.put(column, bottom, "─", style);
        }
        for row in y + 1..bottom {
            self.put(x, row, "│", style);
            self.put(right, row, "│", style);
        }
        if !title.is_empty() {
            self.put(x + 2, y, &format!(" {title} "), style);
        }
    }

    pub fn centered(&mut self, row: usize, text: &str, style: Style) {
        let width = text_width(text);
        let x = self.width.saturating_sub(width) / 2;
        self.put(x, row, text, style);
    }

    /// 只重写变化的行：设置页这类静态弹窗不再每帧整屏重画，闪屏随之消失。
    /// 行内再按变化区间拆分，弹窗里只有跳动的一小格会更新，整行不再闪喵~
    fn render(&self, previous: &[Cell], previous_width: usize, force: bool) -> String {
        let emit_style = |output: &mut String, style: Style| {
            output.push_str(&format!(
                "\x1b[38;2;{};{};{}m",
                style.fg.0, style.fg.1, style.fg.2
            ));
            if self.transparent
                && (style.bg == base() || style.bg == mantle() || style.bg == crust())
            {
                output.push_str("\x1b[49m");
            } else {
                output.push_str(&format!(
                    "\x1b[48;2;{};{};{}m",
                    style.bg.0, style.bg.1, style.bg.2
                ));
            }
        };
        // 终端尺寸变化或强制整帧时不能只比差异，否则终端自己重排后会留下空洞。
        let redraw = force || previous.len() != self.cells.len() || previous_width != self.width;
        let mut output = String::with_capacity(self.width * self.height * 2);
        // 同步更新（DECSET 2026）：支持它的终端整帧原子提交，不再撕裂。
        output.push_str("\x1b[?2026h");
        for row in 0..self.height {
            let start = row * self.width;
            let end = start + self.width;
            if !redraw && previous[start..end] == self.cells[start..end] {
                continue;
            }

            // 找出这一行里真正变化的列；变化很少时只补那几段，避免整行重画。
            let mut spans: Vec<(usize, usize)> = Vec::new();
            let mut column = 0usize;
            while column < self.width {
                if !redraw && previous[start + column] == self.cells[start + column] {
                    column += 1;
                    continue;
                }
                let mut span_start = column;
                // 变化落在宽字符的右半格时，把左半格一起带上。
                while span_start > 0 && self.cells[start + span_start].continuation {
                    span_start -= 1;
                }
                let mut span_end = column + 1;
                // 宽字符右半格跟着一起更新，否则只改半格会把字符拆坏。
                while span_end < self.width && self.cells[start + span_end].continuation {
                    span_end += 1;
                }
                if let Some(last) = spans.last_mut()
                    && span_start <= last.1 + 2
                {
                    last.1 = last.1.max(span_end);
                } else {
                    spans.push((span_start, span_end));
                }
                column = span_end;
            }
            if spans.is_empty() {
                continue;
            }
            // 变化太多就直接整行重写，少发几段转义序列更快。
            let changed: usize = spans.iter().map(|(a, b)| b - a).sum();
            let full_row = redraw || changed * 3 >= self.width * 2;
            if full_row {
                output.push_str(&format!("\x1b[{};1H\x1b[0m", row + 1));
                self.push_row(&mut output, row, 0, self.width, &emit_style);
                // 整行已经写满，不再发 EL；部分终端写到最后一列会立刻换行，
                // 这时 EL 会把下一行清掉，看起来就是「那一行消失了」喵。
                output.push_str("\x1b[0m");
                continue;
            }
            for (span_start, span_end) in spans {
                output.push_str(&format!("\x1b[{};{}H", row + 1, span_start + 1));
                self.push_row(&mut output, row, span_start, span_end, &emit_style);
                output.push_str("\x1b[0m");
            }
        }
        output.push_str("\x1b[?2026l");
        output
    }

    /// 把一行中的一段格子写进输出，跳过宽字符的占位格。
    fn push_row(
        &self,
        output: &mut String,
        row: usize,
        from: usize,
        to: usize,
        emit_style: &impl Fn(&mut String, Style),
    ) {
        let mut style = Style::new(txt(), base());
        let mut active = false;
        for column in from..to {
            let cell = self.cells[row * self.width + column];
            if cell.continuation {
                continue;
            }
            if cell.style != style {
                style = cell.style;
                output.push_str("\x1b[0m");
                if style.bold {
                    output.push_str("\x1b[1m");
                }
                emit_style(output, style);
                active = true;
            }
            if !active {
                emit_style(output, style);
                active = true;
            }
            output.push(cell.ch);
        }
    }
}

pub fn text_width(text: &str) -> usize {
    text.chars()
        .map(|ch| UnicodeWidthChar::width(ch).unwrap_or(0))
        .sum()
}

pub fn truncate(text: &str, width: usize) -> String {
    let mut result = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + char_width > width {
            break;
        }
        result.push(ch);
        used += char_width;
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    pub const fn new(x: usize, y: usize, width: usize, height: usize) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(&self, x: u16, y: u16) -> bool {
        let (x, y) = (x as usize, y as usize);
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalButton {
    Close,
    Confirm,
    Cancel,
    Reset,
    Clear,
    Apply,
    Refresh,
    Capture,
    MoveUp,
    MoveDown,
    Remove,
    Open,
}

impl ModalButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::Close => "关闭 Esc",
            Self::Confirm => "确定 Enter",
            Self::Cancel => "取消 Esc",
            Self::Reset => "恢复 r",
            Self::Clear => "清空 x",
            Self::Apply => "应用 Enter",
            Self::Refresh => "重读 r",
            Self::Capture => "改键 Enter",
            Self::MoveUp => "上移 K",
            Self::MoveDown => "下移 J",
            Self::Remove => "移出 d",
            Self::Open => "打开 Enter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tab(usize),
    Row(usize),
    FolderRow(usize),
    FolderPlay(usize),
    PlayPause,
    Prev,
    Next,
    Mode,
    Shuffle,
    Favorite,
    Search,
    Settings,
    Help,
    Queue,
    Quit,
    Progress,
    Volume,
    MuteButton,
    SeekBack,
    SeekForward,
    Time,
    Scrollbar,
    ModeChip,
    SpeedChip,
    PauseChip,
    SleepChip,
    QueueChip,
    AbChip,
    EqChip,
    NextPreview,
    TrackInfo,
    LyricsFull,
    LyricsFullBack,
    QueueRow(usize),
    HomeRecent(usize),
    HomeFavorite(usize),
    HomeFolder(usize),
    HomeStats,
    StatsBack,
    StatsClear,
    HomeFolders,
    SettingTab(usize),
    SettingRow(usize),
    SettingLeft(usize),
    SettingRight(usize),
    ModalRow(usize),
    BrowseTab(usize),
    EqualizerRow(usize),
    EqualizerLeft(usize),
    EqualizerRight(usize),
    ModalButton(ModalButton),
    ModalPanel,
    Fullscreen,
    DownloadInput,
    DownloadSearch,
    DownloadRow(usize),
    DownloadCheck(usize),
    FormatRow(usize),
    TrackMenuRow(usize),
}

impl Hit {
    pub fn label(self) -> &'static str {
        match self {
            Hit::Tab(0) => "首页 · h",
            Hit::Tab(1) => "全部歌曲 · 1",
            Hit::Tab(2) => "收藏 · 2",
            Hit::Tab(3) => "最近播放 · 3",
            Hit::Tab(4) => "浏览曲库 · Ctrl+A",
            Hit::Tab(5) => "B 站下载 · d",
            Hit::Tab(_) => "视图",
            Hit::Row(_) => "单击选中 · 再点一次播放",
            Hit::FolderRow(_) => "双击进入文件夹 · 空格播放整个文件夹",
            Hit::FolderPlay(_) => "直接播放这个文件夹",
            Hit::PlayPause => "播放 / 暂停 · 空格",
            Hit::Prev => "上一首 · p",
            Hit::Next => "下一首 · n",
            Hit::Mode => "循环模式 · L",
            Hit::Shuffle => "打乱队列 · S",
            Hit::Favorite => "收藏选中曲目 · f",
            Hit::Search => "搜索 · /",
            Hit::Settings => "设置 · c",
            Hit::Help => "快捷键 · ?",
            Hit::Queue => "播放队列 · u",
            Hit::Quit => "退出 neko · q",
            Hit::Progress => "点击跳转进度",
            Hit::Volume => "点击或拖动调节音量",
            Hit::MuteButton => "静音开关 · m",
            Hit::SeekBack => "后退 5 秒 · ←",
            Hit::SeekForward => "前进 5 秒 · →",
            Hit::Time => "点击切换已播放 / 剩余时间",
            Hit::Scrollbar => "点击或拖动跳转列表",
            Hit::ModeChip => "切换播放模式 · L",
            Hit::SpeedChip => "恢复 1.00x · 0",
            Hit::PauseChip => "播放 / 暂停 · 空格",
            Hit::SleepChip => "睡眠定时 · t",
            Hit::QueueChip => "打开播放队列 · u",
            Hit::AbChip => "A-B 循环 · a",
            Hit::EqChip => "打开均衡器 · E",
            Hit::NextPreview => "下一首 · n",
            Hit::TrackInfo => "曲目详情 · i",
            Hit::LyricsFull => "全屏歌词 · F",
            Hit::LyricsFullBack => "返回 · Esc",
            Hit::QueueRow(_) => "单击选中 · 再点一次播放",
            Hit::HomeRecent(_) => "播放这首最近曲目",
            Hit::HomeFavorite(_) => "播放这首收藏",
            Hit::HomeFolder(_) => "进入这个文件夹",
            Hit::HomeStats => "收听统计 · v",
            Hit::StatsBack => "返回上一页 · Esc",
            Hit::StatsClear => "清空收听统计 · x",
            Hit::HomeFolders => "打开全部页的文件夹",
            Hit::SettingTab(_) => "切换到这类设置",
            Hit::SettingRow(_) => "单击选中 · 双击调整",
            Hit::SettingLeft(_) | Hit::SettingRight(_) => "点击调整",
            Hit::ModalRow(_) => "单击选中 · 双击确认",
            Hit::BrowseTab(_) => "切换专辑 / 歌手 / 流派",
            Hit::EqualizerRow(_) => "单击选中 · 双击归零",
            Hit::EqualizerLeft(_) => "降低 1 dB",
            Hit::EqualizerRight(_) => "提高 1 dB",
            Hit::ModalButton(button) => button.label(),
            Hit::ModalPanel => "窗口",
            Hit::Fullscreen => "全屏播放 · Ctrl+F",
            Hit::DownloadInput => "点击编辑搜索词 · Enter 搜索",
            Hit::DownloadSearch => "开始搜索",
            Hit::DownloadRow(_) => "单击选中 · 双击选格式下载",
            Hit::DownloadCheck(_) => "勾选这首",
            Hit::FormatRow(_) => "单击选中 · 双击下载",
            Hit::TrackMenuRow(_) => "单击执行",
        }
    }
}

/// Termux 会把 Alt+N 拆成 ESC 和 n 两个事件；这段窗口内把它们合并喵~
const ALT_MERGE_WINDOW: Duration = Duration::from_millis(60);

#[derive(Default)]
pub struct UiState {
    pub hover: Option<Hit>,
    pub hits: Vec<(Hit, Rect)>,
    pub last_click: Option<(std::time::Instant, Hit)>,
    pub dragging_volume: bool,
    pub dragging_scrollbar: bool,
    /// 下一次绘制整帧重发，用于动画结束或交互后修复终端自己重排造成的空洞。
    pub force_full: bool,
    /// 刚收到的半截 Alt 序列（终端拆开的 ESC），等一个字符来合并喵~
    pub pending_alt: Option<Instant>,
    settle_frames: u8,
    was_animating: bool,
}

impl UiState {
    pub fn hit_at(&self, x: u16, y: u16) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(hit, _)| *hit)
    }

    fn double_click(&mut self, hit: Hit) -> bool {
        let now = std::time::Instant::now();
        let double = self
            .last_click
            .map(|(at, last)| last == hit && now.duration_since(at).as_millis() < 450)
            .unwrap_or(false);
        self.last_click = if double { None } else { Some((now, hit)) };
        double
    }
}

pub struct Terminal {
    stdout: Stdout,
    title: String,
    previous: Vec<Cell>,
    previous_width: usize,
}

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let mut stdout = io::stdout();
            let _ = execute!(
                stdout,
                PopKeyboardEnhancementFlags,
                Show,
                DisableMouseCapture,
                LeaveAlternateScreen
            );
            previous(info);
        }));
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, Hide, EnableMouseCapture)?;
        // 先关掉 xterm modifyOtherKeys（crossterm 解析不了 CSI 27;2;code~，Shift 键会整个丢失），
        // 再请求 kitty 键盘协议，让 Shift+字母以 CSI u 上报；不支持的终端会忽略。
        let _ = stdout.write_all(b"\x1b[>4;0m");
        let _ = execute!(
            stdout,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        );
        Ok(Self {
            stdout,
            title: String::new(),
            previous: Vec::new(),
            previous_width: 0,
        })
    }

    pub fn draw(&mut self, app: &crate::app::App, ui: &mut UiState) -> io::Result<()> {
        let title = match app.current_path() {
            Some(path) => format!(
                "▶ {} · neko",
                path.file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "neko".into())
            ),
            None => "neko · 本地音乐".to_string(),
        };
        if title != self.title {
            execute!(self.stdout, SetTitle(&title))?;
            self.title = title;
        }
        let (width, height) = terminal::size()?;
        let mut canvas = Canvas::new(
            width as usize,
            height as usize,
            Style::new(txt(), base()),
            app.transparent,
        );
        canvas.set_anim(app.modal_anim);
        // 动画结束后的两帧整帧重发，修复动画中途被终端丢掉的行。
        let animating = app.animating();
        if ui.was_animating && !animating {
            ui.settle_frames = 2;
        }
        ui.was_animating = animating;
        let force = ui.force_full || ui.settle_frames > 0;
        ui.force_full = false;
        ui.settle_frames = ui.settle_frames.saturating_sub(1);
        let hover = ui.hover;
        let mut hits = Vec::new();
        draw::render(&mut canvas, app, hover, &mut hits);
        ui.hits = hits;
        let output = canvas.render(&self.previous, self.previous_width, force);
        self.previous = std::mem::take(&mut canvas.cells);
        self.previous_width = canvas.width();
        self.stdout.write_all(output.as_bytes())?;
        self.stdout.flush()
    }

    pub fn leave(&mut self) {
        let _ = execute!(
            self.stdout,
            PopKeyboardEnhancementFlags,
            Show,
            DisableMouseCapture,
            LeaveAlternateScreen
        );
        let _ = disable_raw_mode();
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.leave();
    }
}

pub fn handle_key(app: &mut crate::app::App, ui: &mut UiState, key: crossterm::event::KeyEvent) {
    // 上一帧攒着的 Esc：后面紧跟的字符说明这是被终端拆开的 Alt+键喵~
    if let Some(at) = ui.pending_alt.take() {
        let mergeable = key.modifiers.is_empty()
            && matches!(key.code, KeyCode::Char(_))
            && at.elapsed() <= ALT_MERGE_WINDOW;
        if mergeable {
            let merged = KeyEvent::new(key.code, KeyModifiers::ALT);
            deliver_key(app, ui, merged);
            return;
        }
        deliver_key(app, ui, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    }
    if key.modifiers.is_empty() && key.code == KeyCode::Esc {
        // 先别急着当成 Esc，等半拍看看有没有跟着字符喵~
        ui.pending_alt = Some(Instant::now());
        return;
    }
    deliver_key(app, ui, key);
}

fn deliver_key(app: &mut crate::app::App, ui: &mut UiState, key: KeyEvent) {
    let modal = app.modal;
    let lyrics_full = app.lyrics_full;
    ui.last_click = None;
    input::handle_key(app, key);
    if app.modal != modal || app.lyrics_full != lyrics_full {
        ui.hover = None;
        // 弹窗开合时才整帧重画；普通按键交给差异渲染，不会闪喵~
        ui.force_full = true;
    }
}

/// 主循环每帧调用：没等到后续字符的 Esc 补发成普通 Esc 喵~
pub fn flush_pending_esc(app: &mut crate::app::App, ui: &mut UiState) {
    if let Some(at) = ui.pending_alt
        && at.elapsed() > ALT_MERGE_WINDOW
    {
        ui.pending_alt = None;
        deliver_key(app, ui, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    }
}

pub fn handle_mouse(app: &mut crate::app::App, ui: &mut UiState, mouse: MouseEvent) {
    // 鼠标动作前先把半截 Esc 落地，避免 ESC 和点击顺序颠倒喵~
    if ui.pending_alt.take().is_some() {
        deliver_key(app, ui, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    }
    match mouse.kind {
        MouseEventKind::Moved => {
            // 悬停只影响一两行，差异渲染足够，不必整屏重画喵~
            ui.hover = ui.hit_at(mouse.column, mouse.row);
        }
        MouseEventKind::Down(MouseButton::Right) => {
            ui.force_full = true;
            ui.last_click = None;
            if app.modal.is_some() || app.lyrics_full {
                return;
            }
            match ui.hit_at(mouse.column, mouse.row) {
                Some(Hit::Row(index)) => {
                    app.selected = index
                        + if app.view == "all" {
                            app.folder_entries.len()
                        } else {
                            0
                        };
                    app.open_track_menu();
                    ui.hover = None;
                }
                Some(Hit::HomeRecent(index)) => {
                    app.home_selected = index;
                    app.open_track_menu();
                    ui.hover = None;
                }
                _ => {}
            }
        }
        MouseEventKind::Down(MouseButton::Left) => {
            ui.force_full = true;
            let hit = ui.hit_at(mouse.column, mouse.row);
            let modal = app.modal;
            let lyrics_full = app.lyrics_full;
            let modal_button = matches!(hit, Some(Hit::ModalButton(_)));
            let double_clickable = matches!(
                hit,
                Some(
                    Hit::Row(_)
                        | Hit::QueueRow(_)
                        | Hit::SettingRow(_)
                        | Hit::ModalRow(_)
                        | Hit::EqualizerRow(_)
                        | Hit::FolderRow(_)
                        | Hit::DownloadRow(_)
                        | Hit::FormatRow(_)
                )
            );
            ui.hover = hit;
            if app.modal.is_some() {
                match hit {
                    Some(hit) => handle_modal_click(app, ui, hit),
                    None => app.close_modal(),
                }
                if modal_button || app.modal != modal {
                    ui.hover = None;
                }
                if !double_clickable {
                    ui.last_click = None;
                }
                return;
            }
            let Some(hit) = hit else {
                ui.last_click = None;
                return;
            };
            match hit {
                Hit::Tab(index) => match index {
                    0 => app.set_view("home"),
                    1 => app.set_view("all"),
                    2 => app.set_view("fav"),
                    3 => app.set_view("recent"),
                    4 => app.open_browse(),
                    _ => app.open_download(),
                },
                Hit::Row(index) => {
                    let offset = if app.view == "all" {
                        app.folder_entries.len()
                    } else {
                        0
                    };
                    app.selected = index + offset;
                    app.pulse_list(app.selected);
                    if ui.double_click(hit) {
                        app.play_selected();
                    }
                }
                Hit::FolderRow(index) => {
                    app.selected = index;
                    app.pulse_list(app.selected);
                    if ui.double_click(hit) {
                        app.enter_folder(index);
                    }
                }
                Hit::FolderPlay(index) => app.play_folder(index),
                Hit::HomeRecent(index) => app.play_home_recent(index),
                Hit::HomeFavorite(index) => app.play_home_favorite(index),
                Hit::HomeFolder(index) => app.open_home_folder(index),
                Hit::HomeStats => app.open_stats(),
                Hit::StatsBack => app.leave_stats(),
                Hit::StatsClear => {
                    app.clear_stats();
                    app.stats_scroll = 0;
                }
                Hit::HomeFolders => app.set_view("all"),
                Hit::DownloadInput => app.dl_editing = true,
                Hit::DownloadSearch => {
                    app.dl_editing = false;
                    app.start_download_search();
                }
                Hit::DownloadRow(index) => {
                    app.dl_selected = index.min(app.dl_candidates.len().saturating_sub(1));
                    if ui.double_click(hit) {
                        app.download_selected();
                    }
                }
                Hit::DownloadCheck(index) => {
                    app.dl_selected = index.min(app.dl_candidates.len().saturating_sub(1));
                    app.toggle_download_check();
                }
                Hit::FormatRow(index) => {
                    app.dl_format_selected = index.min(app.dl_formats.len().saturating_sub(1));
                    if ui.double_click(hit) {
                        app.confirm_format_download();
                    }
                }
                Hit::Scrollbar => {
                    ui.dragging_scrollbar = true;
                    jump_scrollbar(app, ui, mouse.row);
                }
                Hit::ModeChip => app.cycle_mode(),
                Hit::SpeedChip => app.reset_speed(),
                Hit::PauseChip => app.play_or_toggle(),
                Hit::SleepChip => app.cycle_sleep(),
                Hit::QueueChip => app.open_modal(Modal::Queue),
                Hit::AbChip => app.cycle_ab(),
                Hit::EqChip => app.open_modal(Modal::Equalizer),
                Hit::NextPreview => app.skip(true),
                Hit::TrackInfo => app.open_modal(Modal::Info),
                Hit::LyricsFull => app.toggle_full_lyrics(),
                Hit::Fullscreen => app.toggle_full_lyrics(),
                Hit::LyricsFullBack => {
                    app.lyrics_full = false;
                    app.notify("退出全屏歌词");
                }
                Hit::PlayPause => app.play_or_toggle(),
                Hit::Prev => app.skip(false),
                Hit::Next => app.skip(true),
                Hit::Mode => app.cycle_mode(),
                Hit::Shuffle => app.shuffle_now(),
                Hit::Favorite => {
                    if app.lyrics_full {
                        app.toggle_favorite_current();
                    } else {
                        app.toggle_favorite();
                    }
                }
                Hit::Search => app.open_modal(crate::app::Modal::Search),
                Hit::Settings => app.open_modal(crate::app::Modal::Settings),
                Hit::Help => app.open_modal(crate::app::Modal::Help),
                Hit::Queue => app.open_modal(crate::app::Modal::Queue),
                Hit::Quit => app.quit = true,
                Hit::Progress => {
                    if let Some((_, rect)) = ui.hits.iter().rev().find(|(h, _)| *h == Hit::Progress)
                    {
                        let fraction = if rect.width == 0 {
                            0.0
                        } else {
                            ((mouse.column as usize).saturating_sub(rect.x) as f64)
                                / rect.width as f64
                        };
                        let duration = app.mpv.state.duration.unwrap_or(0.0);
                        if duration > 0.0 {
                            app.seek_absolute(fraction.clamp(0.0, 1.0) * duration);
                        }
                    }
                }
                Hit::Volume => {
                    ui.dragging_volume = true;
                    set_volume_from_mouse(app, ui, mouse.column);
                }
                Hit::MuteButton => app.toggle_mute(),
                Hit::SeekBack => app.seek_relative(-5.0),
                Hit::SeekForward => app.seek_relative(5.0),
                Hit::Time => app.toggle_remaining(),
                _ => {}
            }
            // 点击可能让控件消失，清掉悬停避免底部提示残留。
            if app.modal != modal || app.lyrics_full != lyrics_full {
                ui.hover = None;
            }
            if !double_clickable {
                ui.last_click = None;
            }
        }
        MouseEventKind::Drag(MouseButton::Left) => {
            if ui.dragging_volume {
                set_volume_from_mouse(app, ui, mouse.column);
            } else if ui.dragging_scrollbar {
                jump_scrollbar(app, ui, mouse.row);
            }
        }
        MouseEventKind::Up(MouseButton::Left) => {
            ui.force_full = true;
            ui.dragging_volume = false;
            ui.dragging_scrollbar = false;
        }
        MouseEventKind::ScrollDown => {
            ui.last_click = None;
            ui.force_full = true;
            if app.lyrics_full {
                return;
            }
            if ui.hover == Some(Hit::Volume) {
                app.volume_delta(-5.0);
                return;
            }
            if let Some(modal) = app.modal {
                match modal {
                    crate::app::Modal::Settings => {
                        app.settings_scroll(1, matches!(ui.hover, Some(Hit::SettingTab(_))));
                    }
                    crate::app::Modal::Queue => {
                        app.queue_selected =
                            (app.queue_selected + 1).min(app.session.len().saturating_sub(1));
                    }
                    crate::app::Modal::Directory => app.dir_move(1),
                    crate::app::Modal::Equalizer => {
                        app.eq_selected = (app.eq_selected + 1).min(crate::app::EQ_BANDS.len());
                    }
                    crate::app::Modal::AudioDevice => app.device_move(1),
                    crate::app::Modal::Keybindings => {
                        app.keybind_selected =
                            (app.keybind_selected + 1).min(crate::keymap::ACTIONS.len() - 1);
                    }
                    crate::app::Modal::Browse => app.browse_move(1),
                    crate::app::Modal::TrackMenu => app.track_menu_move(1),
                    _ => app.modal_scroll += 3,
                }
            } else if app.view == "download" {
                app.dl_editing = false;
                if app.dl_formatting || !app.dl_formats.is_empty() {
                    app.format_move(1);
                } else {
                    app.download_move(1);
                }
            } else if app.view == "stats" {
                app.stats_scroll += 1;
            } else {
                app.move_selection(3);
                ui.hover = ui.hit_at(mouse.column, mouse.row);
            }
        }
        MouseEventKind::ScrollUp => {
            ui.last_click = None;
            ui.force_full = true;
            if app.lyrics_full {
                return;
            }
            if ui.hover == Some(Hit::Volume) {
                app.volume_delta(5.0);
                return;
            }
            if let Some(modal) = app.modal {
                match modal {
                    crate::app::Modal::Settings => {
                        app.settings_scroll(-1, matches!(ui.hover, Some(Hit::SettingTab(_))));
                    }
                    crate::app::Modal::Queue => {
                        app.queue_selected = app.queue_selected.saturating_sub(1);
                    }
                    crate::app::Modal::Directory => app.dir_move(-1),
                    crate::app::Modal::Equalizer => {
                        app.eq_selected = app.eq_selected.saturating_sub(1);
                    }
                    crate::app::Modal::AudioDevice => app.device_move(-1),
                    crate::app::Modal::Keybindings => {
                        app.keybind_selected = app.keybind_selected.saturating_sub(1);
                    }
                    crate::app::Modal::Browse => app.browse_move(-1),
                    crate::app::Modal::TrackMenu => app.track_menu_move(-1),
                    _ => app.modal_scroll = app.modal_scroll.saturating_sub(3),
                }
            } else if app.view == "download" {
                app.dl_editing = false;
                if app.dl_formatting || !app.dl_formats.is_empty() {
                    app.format_move(-1);
                } else {
                    app.download_move(-1);
                }
            } else if app.view == "stats" {
                app.stats_scroll = app.stats_scroll.saturating_sub(1);
            } else {
                app.move_selection(-3);
                ui.hover = ui.hit_at(mouse.column, mouse.row);
            }
        }
        _ => {}
    }
}

fn handle_modal_click(app: &mut crate::app::App, ui: &mut UiState, hit: Hit) {
    match hit {
        Hit::ModalPanel => {}
        Hit::QueueRow(index) => {
            app.queue_selected = index;
            if ui.double_click(hit) {
                app.play_queue_index(index);
                app.close_modal();
            }
        }
        Hit::SettingTab(index) => {
            app.setting_category = index.min(crate::app::SETTING_GROUPS.len().saturating_sub(1));
            app.setting_selected = app.setting_group()[0];
            app.focus_settings_pane();
        }
        Hit::SettingRow(index) => {
            app.setting_selected = index;
            app.focus_settings_pane();
            if ui.double_click(hit) {
                app.activate_setting(index);
            }
        }
        Hit::SettingLeft(index) => {
            app.setting_selected = index;
            app.focus_settings_pane();
            app.adjust_setting(index, -1);
        }
        Hit::SettingRight(index) => {
            app.setting_selected = index;
            app.focus_settings_pane();
            app.adjust_setting(index, 1);
        }
        Hit::ModalRow(index) => {
            select_modal_row(app, index);
            if ui.double_click(hit) {
                activate_modal_row(app);
            }
        }
        Hit::BrowseTab(index) => {
            let kind = ["album", "artist", "genre"][index.min(2)];
            app.set_browse(kind);
        }
        Hit::EqualizerRow(index) => {
            app.eq_selected = index.min(crate::app::EQ_BANDS.len());
            if ui.double_click(hit) {
                app.activate_eq_row();
            }
        }
        Hit::EqualizerLeft(index) => {
            app.eq_selected = index.min(crate::app::EQ_BANDS.len());
            app.adjust_eq(index, -1.0);
        }
        Hit::EqualizerRight(index) => {
            app.eq_selected = index.min(crate::app::EQ_BANDS.len());
            app.adjust_eq(index, 1.0);
        }
        Hit::TrackMenuRow(index) => app.run_track_menu(index),
        Hit::ModalButton(button) => handle_modal_button(app, button),
        _ => app.close_modal(),
    }
}

fn select_modal_row(app: &mut crate::app::App, index: usize) {
    match app.modal {
        Some(Modal::Directory) => {
            app.dir_selected = index.min(app.cfg.music_dirs.len().saturating_sub(1));
        }
        Some(Modal::AudioDevice) => {
            app.device_selected = index.min(app.devices.len().saturating_sub(1));
        }
        Some(Modal::Keybindings) => {
            app.keybind_selected = index.min(crate::keymap::ACTIONS.len().saturating_sub(1));
        }
        Some(Modal::Browse) => {
            app.browse_selected = index.min(app.browse_groups.len().saturating_sub(1));
        }
        _ => {}
    }
}

fn activate_modal_row(app: &mut crate::app::App) {
    match app.modal {
        Some(Modal::Directory) => app.rescan(),
        Some(Modal::AudioDevice) => app.apply_device(),
        Some(Modal::Keybindings) => app.begin_capture_binding(),
        Some(Modal::Equalizer) => app.activate_eq_row(),
        Some(Modal::Queue) => app.play_queue_index(app.queue_selected),
        Some(Modal::Settings) => app.activate_setting(app.setting_selected),
        Some(Modal::Browse) => app.select_browse_group(),
        _ => {}
    }
}

fn handle_modal_button(app: &mut crate::app::App, button: ModalButton) {
    let Some(modal) = app.modal else {
        return;
    };
    match button {
        ModalButton::Close => app.close_modal(),
        ModalButton::Confirm => {
            if modal == Modal::DeleteTrack {
                app.confirm_delete_track();
            } else {
                app.submit_modal();
            }
        }
        ModalButton::Cancel => app.cancel_modal(),
        ModalButton::Reset => match modal {
            Modal::Equalizer => app.reset_eq(),
            Modal::Keybindings => {
                if let Some(action) = crate::keymap::ACTIONS.get(app.keybind_selected) {
                    app.reset_binding(*action);
                }
            }
            _ => {}
        },
        ModalButton::Clear => {
            if modal == Modal::Queue {
                app.queue_clear();
            }
        }
        ModalButton::Apply => {
            if modal == Modal::AudioDevice {
                app.apply_device();
            }
        }
        ModalButton::Refresh => {
            if modal == Modal::AudioDevice {
                app.open_modal(Modal::AudioDevice);
            }
        }
        ModalButton::Capture => app.begin_capture_binding(),
        ModalButton::MoveUp => {
            if modal == Modal::Queue {
                app.queue_move(-1);
            }
        }
        ModalButton::MoveDown => {
            if modal == Modal::Queue {
                app.queue_move(1);
            }
        }
        ModalButton::Remove => {
            if modal == Modal::Queue {
                app.queue_remove();
            }
        }
        ModalButton::Open => activate_modal_row(app),
    }
}

fn jump_scrollbar(app: &mut crate::app::App, ui: &UiState, row: u16) {
    let Some((_, rect)) = ui.hits.iter().rev().find(|(hit, _)| *hit == Hit::Scrollbar) else {
        return;
    };
    if rect.height == 0 {
        return;
    }
    let total = app.row_count();
    let rows = rect.height;
    let max_offset = total.saturating_sub(rows);
    let fraction =
        ((row as usize).saturating_sub(rect.y) as f64 / rect.height as f64).clamp(0.0, 1.0);
    let top = (fraction * max_offset as f64).round() as usize;
    app.selected = (top + rows / 2).min(total.saturating_sub(1));
}

fn set_volume_from_mouse(app: &mut crate::app::App, ui: &UiState, column: u16) {
    if let Some((_, rect)) = ui.hits.iter().rev().find(|(hit, _)| *hit == Hit::Volume) {
        let fraction = if rect.width == 0 {
            0.0
        } else {
            ((column as usize).saturating_sub(rect.x) as f64) / rect.width as f64
        };
        app.set_volume(fraction.clamp(0.0, 1.0) * 100.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(width: usize, height: usize) -> Canvas {
        Canvas::new(width, height, Style::new(txt(), base()), false)
    }

    #[test]
    fn render_skips_unchanged_rows() {
        let mut canvas = canvas(4, 3);
        let first = canvas.render(&[], 0, false);
        assert!(!first.contains("\x1b[2J"), "frame must not hard-clear");
        assert!(
            first.contains("\x1b[3;1H"),
            "first frame must draw all rows"
        );

        let same = canvas.render(&canvas.cells.clone(), 4, false);
        assert_eq!(same, "\x1b[?2026h\x1b[?2026l", "idle frame writes nothing");

        let full = canvas.render(&canvas.cells.clone(), 4, true);
        assert!(full.contains("\x1b[1;1H"), "forced frame redraws row 1");
        assert!(full.contains("\x1b[3;1H"), "forced frame redraws row 3");

        let previous = canvas.cells.clone();
        canvas.put(0, 1, "x", Style::new(txt(), base()));
        let changed = canvas.render(&previous, 4, false);
        assert!(changed.contains("\x1b[2;1H"), "changed row is redrawn");
        assert!(!changed.contains("\x1b[1;1H"), "unaffected row stays");
    }

    #[test]
    fn dim_skips_transparent_canvas() {
        let mut solid = canvas(1, 1);
        let mut clear = Canvas::new(1, 1, Style::new(txt(), base()), true);
        let before = clear.cells[0].style;
        solid.dim(0.5);
        clear.dim(0.5);
        assert!(solid.cells[0].style != before);
        assert!(clear.cells[0].style == before);
    }
}
