//! B 站下载页：搜索框、任务进度、候选卡片和格式表都在这喵~
use super::*;
use crate::app::App;
use crate::library;

/// 渐变边框，左上角粉色一路淡到右下角的薰衣草紫喵~
fn frame(canvas: &mut Canvas, x: usize, top: usize, width: usize, height: usize) {
    if width < 2 || height < 2 {
        return;
    }
    let right = x + width - 1;
    let bottom = top + height - 1;
    for column in x + 1..right {
        let ratio = (column - x) as f64 / width.max(1) as f64;
        let color = mix(pink(), lavender(), ratio * 0.75);
        canvas.put(
            column,
            top,
            "─",
            Style::new(mix(color, surface1(), 0.25), mantle()),
        );
        canvas.put(
            column,
            bottom,
            "─",
            Style::new(mix(color, surface1(), 0.6), mantle()),
        );
    }
    canvas.put(x, top, "╭", Style::new(pink(), mantle()));
    canvas.put(right, top, "╮", Style::new(lavender(), mantle()));
    canvas.put(
        x,
        bottom,
        "╰",
        Style::new(mix(pink(), surface1(), 0.45), mantle()),
    );
    canvas.put(
        right,
        bottom,
        "╯",
        Style::new(mix(lavender(), surface1(), 0.45), mantle()),
    );
    for row in top + 1..bottom {
        let ratio = (row - top) as f64 / height.max(1) as f64;
        let color = mix(surface1(), mauve(), ratio * 0.4);
        canvas.put(x, row, "│", Style::new(color, mantle()));
        canvas.put(right, row, "│", Style::new(color, mantle()));
    }
}

/// 没有动画字段，就用系统时间的毫秒数转小风车喵~
fn spinner() -> &'static str {
    const FRAMES: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|span| span.as_millis())
        .unwrap_or(0);
    FRAMES[(millis / 90) as usize % FRAMES.len()]
}

/// 搜索框：编辑时底色亮起并带粉色光标，右边是一枚 Enter 键帽喵~
#[allow(clippy::too_many_arguments)]
fn draw_search(
    canvas: &mut Canvas,
    app: &App,
    x: usize,
    y: usize,
    width: usize,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let label = format!("{SEARCH} 搜索");
    let label_w = text_width(&label);
    canvas.put(x, y, &label, Style::new(mauve(), mantle()).bold());
    let field_x = x + label_w + 2;
    let field_w = width.saturating_sub(label_w + 2);
    if field_w <= 4 {
        return;
    }
    let field_bg = if app.dl_editing {
        surface1()
    } else {
        surface0()
    };
    canvas.fill(field_x, y, field_w, 1, Style::new(txt(), field_bg));
    canvas.put(
        field_x,
        y,
        if app.dl_editing { "▍" } else { " " },
        Style::new(pink(), field_bg),
    );
    let chars: Vec<char> = app.input.chars().collect();
    let cursor = app.input_cursor.min(chars.len());
    let char_width = |ch: char| UnicodeWidthChar::width(ch).unwrap_or(0);
    let button = " Enter 搜索 ";
    let button_w = text_width(button);
    let show_button = field_w > button_w + 6;
    let text_w = field_w.saturating_sub(3 + if show_button { button_w } else { 0 });
    let mut start = 0usize;
    while start < cursor {
        let used: usize = chars[start..cursor].iter().map(|ch| char_width(*ch)).sum();
        if used <= text_w.saturating_sub(1) {
            break;
        }
        start += 1;
    }
    let mut text = String::new();
    let mut used = 0usize;
    for ch in &chars[start..] {
        let w = char_width(*ch);
        if used + w > text_w {
            break;
        }
        text.push(*ch);
        used += w;
    }
    if text.is_empty() && !app.dl_editing {
        canvas.put(
            field_x + 2,
            y,
            &truncate("关键词 / BV / av / 链接", text_w),
            Style::new(overlay0(), field_bg),
        );
    } else {
        canvas.put(field_x + 2, y, &text, Style::new(txt(), field_bg).bold());
    }
    if app.dl_editing {
        let cursor_offset: usize = chars[start..cursor].iter().map(|ch| char_width(*ch)).sum();
        canvas.put(
            field_x + 2 + cursor_offset.min(text_w),
            y,
            "▌",
            Style::new(pink(), surface1()).bold(),
        );
    }
    hits.push((Hit::DownloadInput, Rect::new(x, y, width, 1)));
    if show_button {
        let bx = field_x + field_w - button_w;
        let active = hover == Some(Hit::DownloadSearch);
        let bg = if active { surface0() } else { surface1() };
        let fg = if active { pink() } else { peach() };
        canvas.fill(bx, y, button_w, 1, Style::new(fg, bg));
        canvas.put(bx, y, button, Style::new(fg, bg).bold());
        hits.push((Hit::DownloadSearch, Rect::new(bx, y, button_w, 1)));
    }
}

/// 详情小字：下载目录、cookies 状态和搜索上限喵~
fn draw_facts(canvas: &mut Canvas, x: usize, y: usize, width: usize, app: &App) {
    let dir = app
        .roots()
        .into_iter()
        .next()
        .unwrap_or_else(crate::config::default_music_dir);
    let cookies = crate::download::cookie_file(&app.cfg.cookies).is_some();
    let facts = [
        ("目录", dir.display().to_string(), peach()),
        (
            "cookies",
            if cookies { "已就绪" } else { "未启用" }.to_string(),
            if cookies { yellow() } else { surface2() },
        ),
        (
            "搜索",
            format!("最多 {} 条", app.cfg.download_limit),
            lavender(),
        ),
    ];
    let mut cx = x;
    for (index, (label, value, color)) in facts.iter().enumerate() {
        let gap = if index > 0 { 3 } else { 0 };
        let label_text = format!("{label} ");
        let text = format!("{label_text}{value}");
        let text_w = text_width(&text);
        if cx + gap + text_w > x + width {
            break;
        }
        if index > 0 {
            canvas.put(cx, y, " · ", Style::new(surface1(), mantle()));
        }
        let tx = cx + gap;
        canvas.put(tx, y, &label_text, Style::new(overlay0(), mantle()));
        let value_w = width.saturating_sub(tx - x + text_width(&label_text));
        canvas.put(
            tx + text_width(&label_text),
            y,
            &truncate(value, value_w),
            Style::new(*color, mantle()).bold(),
        );
        cx = tx + text_w;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    canvas: &mut Canvas,
    app: &App,
    x: usize,
    top: usize,
    width: usize,
    height: usize,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    if width == 0 || height == 0 {
        return;
    }
    let show_formats = app.dl_formatting || !app.dl_formats.is_empty();
    canvas.fill(x, top, width, height, Style::new(txt(), mantle()));
    frame(canvas, x, top, width, height);
    let title = if show_formats {
        format!("{NOTE} B 站音乐下载 · 选择格式")
    } else {
        format!("{NOTE} B 站音乐下载")
    };
    canvas.put(
        x + 2,
        top,
        &truncate(&format!(" {title} "), width.saturating_sub(4)),
        Style::new(pink(), mantle()).bold(),
    );
    if width >= 84 {
        let tag = format!("{NOTE} yt-dlp");
        canvas.put(
            x + width - text_width(&tag) - 3,
            top,
            &tag,
            Style::new(surface2(), mantle()),
        );
    }
    let inner_x = x + 2;
    let inner_w = width.saturating_sub(4);
    if inner_w < 8 || height < 6 {
        return;
    }
    let bottom = top + height;
    let mut y = top + 1;

    draw_search(canvas, app, inner_x, y, inner_w, hover, hits);
    y += 1;

    // 状态行：左边小风车和状态，右边一撮常用键提示喵~
    if y < bottom {
        let (icon, status) = if app.dl_status.is_empty() {
            (SEARCH, "输入关键词或 BV 号，Enter 搜索喵".to_string())
        } else {
            let icon = if app.dl_searching || app.dl_formatting {
                spinner()
            } else if app.dl_busy {
                PLAY
            } else if app.dl_status.contains("完成") {
                HEART
            } else {
                NOTE
            };
            (icon, app.dl_status.clone())
        };
        let active = app.dl_searching || app.dl_busy || app.dl_formatting;
        let color = if active {
            peach()
        } else if app.dl_candidates.is_empty() && !show_formats {
            overlay0()
        } else {
            sub1()
        };
        let hint = if show_formats {
            "↑↓ 选择 · Enter 下载"
        } else if app.dl_editing {
            "Enter 搜索 · Esc 收起"
        } else if app.dl_candidates.is_empty() {
            ""
        } else {
            "i 输入 · Space 勾选"
        };
        let hint_w = text_width(hint);
        let reserved = if hint_w > 0 && hint_w + 6 < inner_w {
            hint_w + 2
        } else {
            0
        };
        if reserved > 0 {
            canvas.put(
                inner_x + inner_w - hint_w,
                y,
                hint,
                Style::new(overlay0(), mantle()),
            );
        }
        let icon_w = text_width(icon);
        canvas.put(
            inner_x,
            y,
            icon,
            Style::new(if active { pink() } else { color }, mantle()).bold(),
        );
        canvas.put(
            inner_x + icon_w + 1,
            y,
            &truncate(&status, inner_w.saturating_sub(icon_w + 1 + reserved)),
            Style::new(color, mantle()),
        );
    }
    y += 1;

    // 进度条或统计小字喵~
    if y < bottom {
        if app.dl_busy {
            let bar_w = inner_w.saturating_sub(13).max(2);
            let ratio = (app.dl_progress / 100.0).clamp(0.0, 1.0);
            let filled = (bar_w as f32 * ratio).round() as usize;
            for column in 0..bar_w {
                let (ch, color) = if column < filled {
                    ("━", rainbow(column as f64 / bar_w.max(1) as f64))
                } else {
                    ("─", surface0())
                };
                canvas.put(inner_x + column, y, ch, Style::new(color, mantle()));
            }
            canvas.put(
                inner_x + bar_w + 2,
                y,
                &format!("{:>3.0}%", app.dl_progress),
                Style::new(pink(), mantle()).bold(),
            );
        } else if show_formats {
            let text = format!(
                "{LIST} 将下载 {} 首 · 自动格式会挑最好的音质喵",
                app.dl_pending.len()
            );
            canvas.put(
                inner_x,
                y,
                &truncate(&text, inner_w),
                Style::new(sub0(), mantle()),
            );
        } else {
            draw_facts(canvas, inner_x, y, inner_w, app);
        }
    }
    y += 1;

    // 一条柔和的渐变分割线喵~
    if y < bottom.saturating_sub(1) {
        for column in 0..inner_w {
            let ratio = column as f64 / inner_w.max(1) as f64;
            canvas.put(
                inner_x + column,
                y,
                "─",
                Style::new(mix(surface0(), mauve(), ratio * 0.7), mantle()),
            );
        }
        y += 1;
    }

    // 列表标题和右侧计数喵~
    if y < bottom.saturating_sub(1) {
        let head = if show_formats {
            format!("{LIST} 可用格式")
        } else {
            format!("{LIST} 搜索结果")
        };
        canvas.put(inner_x, y, &head, Style::new(lavender(), mantle()).bold());
        let checked = app.dl_checked.iter().filter(|flag| **flag).count();
        let (right, color) = if show_formats {
            (format!("{} 首待下载", app.dl_pending.len()), surface2())
        } else if checked > 0 {
            (
                format!("已选 {checked} / {}", app.dl_candidates.len()),
                pink(),
            )
        } else {
            (format!("{} 个候选", app.dl_candidates.len()), surface2())
        };
        if text_width(&right) + text_width(&head) + 4 < inner_w {
            canvas.put(
                inner_x + inner_w - text_width(&right),
                y,
                &right,
                Style::new(color, mantle()).bold(),
            );
        }
        y += 1;
    }

    let hint_y = bottom.saturating_sub(2);
    let list_top = y;
    let rows = hint_y.saturating_sub(list_top);
    if show_formats {
        draw_formats(canvas, app, inner_x, inner_w, list_top, rows, hover, hits);
    } else {
        draw_candidates(canvas, app, inner_x, inner_w, list_top, rows, hover, hits);
    }
    if height >= 2 {
        let hint = if show_formats {
            "↑/↓ 选格式 · Enter 下载 · Esc 返回候选 · i 改搜索词"
        } else if app.dl_editing {
            "Enter 搜索 · Esc 收起输入 · ↑/↓ 翻候选"
        } else {
            "i/ 输入 · Space 勾选 · a 全选 · Enter 选格式 · Esc 返回歌曲页"
        };
        canvas.put(
            inner_x,
            hint_y,
            &truncate(hint, inner_w),
            Style::new(overlay0(), mantle()),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_candidates(
    canvas: &mut Canvas,
    app: &App,
    inner_x: usize,
    inner_w: usize,
    list_top: usize,
    rows: usize,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let total = app.dl_candidates.len();
    if total == 0 {
        draw_empty(canvas, app, inner_x, inner_w, list_top, rows);
        return;
    }
    if rows == 0 {
        return;
    }
    // 宽屏用两行卡片，窄屏退回单行，保证 Termux 小窗口也好看喵~
    let cards = rows >= 8 && inner_w >= 64;
    if cards {
        let visible = (rows / 2).max(1);
        let offset = app
            .dl_selected
            .saturating_sub(visible / 2)
            .min(total.saturating_sub(visible));
        for (row, candidate) in app
            .dl_candidates
            .iter()
            .skip(offset)
            .take(visible)
            .enumerate()
        {
            let index = offset + row;
            let y = list_top + row * 2;
            let selected = index == app.dl_selected;
            let row_hover = hover == Some(Hit::DownloadRow(index));
            let checked = app.dl_checked.get(index).copied().unwrap_or(false);
            let background = if app.transparent {
                mantle()
            } else if selected {
                surface0()
            } else if row_hover {
                mix(mantle(), surface0(), 0.55)
            } else if index.is_multiple_of(2) {
                mix(mantle(), surface0(), 0.2)
            } else {
                mantle()
            };
            canvas.fill(inner_x, y, inner_w, 2, Style::new(txt(), background));
            let marker = if selected {
                "▌"
            } else if row_hover {
                "▏"
            } else {
                " "
            };
            canvas.put(
                inner_x,
                y,
                marker,
                Style::new(if selected { pink() } else { mauve() }, background),
            );
            canvas.put(
                inner_x,
                y + 1,
                marker,
                Style::new(if selected { pink() } else { mauve() }, background),
            );
            hits.push((Hit::DownloadRow(index), Rect::new(inner_x, y, inner_w, 2)));
            let check_style = if checked {
                Style::new(pink(), background).bold()
            } else if hover == Some(Hit::DownloadCheck(index)) {
                Style::new(lavender(), background)
            } else {
                Style::new(overlay0(), background)
            };
            canvas.put(
                inner_x + 2,
                y,
                if checked { "[✓]" } else { "[ ]" },
                check_style,
            );
            hits.push((Hit::DownloadCheck(index), Rect::new(inner_x + 2, y, 3, 1)));
            canvas.put(
                inner_x + 6,
                y,
                &format!("{:02}", index + 1),
                Style::new(accent(index), background).bold(),
            );
            let duration = library::duration_text(candidate.duration);
            let duration_w = text_width(&duration);
            canvas.put(
                inner_x + inner_w - duration_w - 1,
                y,
                &duration,
                Style::new(if selected { pink() } else { surface2() }, background),
            );
            let title = if candidate.title == candidate.id {
                &candidate.id
            } else {
                &candidate.title
            };
            let title_w = inner_w.saturating_sub(11 + duration_w + 2);
            canvas.put(
                inner_x + 10,
                y,
                &truncate(title, title_w),
                Style::new(
                    if selected {
                        selected_fg()
                    } else if row_hover {
                        txt()
                    } else {
                        sub1()
                    },
                    background,
                )
                .bold(),
            );
            let uploader = if candidate.uploader.is_empty() {
                "未知 UP 主"
            } else {
                candidate.uploader.as_str()
            };
            let tag = if checked {
                "✓ 已选"
            } else if row_hover {
                "Enter 选格式"
            } else {
                ""
            };
            let tag_w = if tag.is_empty() {
                0
            } else {
                text_width(tag) + 2
            };
            if tag_w > 0 {
                canvas.put(
                    inner_x + inner_w - text_width(tag),
                    y + 1,
                    tag,
                    Style::new(if checked { pink() } else { overlay0() }, background),
                );
            }
            let line = format!("{uploader} · {}", candidate.id);
            canvas.put(
                inner_x + 10,
                y + 1,
                &truncate(&line, inner_w.saturating_sub(10 + tag_w)),
                Style::new(sub0(), background),
            );
        }
        return;
    }
    let offset = app
        .dl_selected
        .saturating_sub(rows / 2)
        .min(total.saturating_sub(rows));
    for (row, candidate) in app.dl_candidates.iter().skip(offset).take(rows).enumerate() {
        let index = offset + row;
        let y = list_top + row;
        let selected = index == app.dl_selected;
        let row_hover = hover == Some(Hit::DownloadRow(index));
        let checked = app.dl_checked.get(index).copied().unwrap_or(false);
        let background = if app.transparent {
            mantle()
        } else if selected {
            surface0()
        } else if row_hover {
            mix(mantle(), surface0(), 0.55)
        } else if index.is_multiple_of(2) {
            mix(mantle(), surface0(), 0.2)
        } else {
            mantle()
        };
        canvas.fill(inner_x, y, inner_w, 1, Style::new(txt(), background));
        canvas.put(
            inner_x,
            y,
            if selected {
                "▌"
            } else if row_hover {
                "▏"
            } else {
                " "
            },
            Style::new(if selected { pink() } else { mauve() }, background),
        );
        hits.push((Hit::DownloadRow(index), Rect::new(inner_x, y, inner_w, 1)));
        let check_style = if checked {
            Style::new(pink(), background).bold()
        } else if hover == Some(Hit::DownloadCheck(index)) {
            Style::new(lavender(), background)
        } else {
            Style::new(overlay0(), background)
        };
        canvas.put(
            inner_x + 2,
            y,
            if checked { "[✓]" } else { "[ ]" },
            check_style,
        );
        hits.push((Hit::DownloadCheck(index), Rect::new(inner_x + 2, y, 3, 1)));
        canvas.put(
            inner_x + 6,
            y,
            &format!("{:02}", index + 1),
            Style::new(accent(index), background).bold(),
        );
        let meta = format!(
            "{} · {}",
            truncate(&candidate.uploader, 12),
            library::duration_text(candidate.duration)
        );
        let meta_w = text_width(&meta);
        let title_w = inner_w.saturating_sub(10 + meta_w + 2);
        canvas.put(
            inner_x + 10,
            y,
            &truncate(&candidate.title, title_w),
            Style::new(if selected { selected_fg() } else { txt() }, background).bold(),
        );
        if meta_w + 12 < inner_w {
            canvas.put(
                inner_x + inner_w - meta_w,
                y,
                &meta,
                Style::new(surface2(), background),
            );
        }
    }
}

fn draw_empty(
    canvas: &mut Canvas,
    app: &App,
    inner_x: usize,
    inner_w: usize,
    list_top: usize,
    rows: usize,
) {
    if rows == 0 {
        return;
    }
    let (message, hint) = if app.dl_searching {
        (
            format!("{} 正在搜索 B 站…", spinner()),
            "结果马上就来喵~".to_string(),
        )
    } else if app.dl_busy {
        ("下载中…".to_string(), "切到别的页面也会继续喵~".to_string())
    } else if app.dl_formatting {
        (
            format!("{} 正在读取格式…", spinner()),
            "马上就好喵~".to_string(),
        )
    } else {
        (
            "还没有结果喵".to_string(),
            "在上面的搜索框输入关键词或 BV 号".to_string(),
        )
    };
    let art = ["  /\\_/\\  ", " ( o.o ) ", "  > ^ <  "];
    let show_art = rows >= 7 && inner_w >= 24;
    let block = if show_art { art.len() + 2 } else { 2 };
    let mut y = list_top + rows.saturating_sub(block) / 2;
    if show_art {
        for (row, line) in art.iter().enumerate() {
            let text = line.trim_end();
            let offset = inner_w.saturating_sub(text_width(text)) / 2;
            canvas.put(
                inner_x + offset,
                y + row,
                text,
                Style::new(accent(row), mantle()).bold(),
            );
        }
        y += art.len();
    }
    let text = truncate(&message, inner_w);
    let offset = inner_w.saturating_sub(text_width(&text)) / 2;
    canvas.put(
        inner_x + offset,
        y,
        &text,
        Style::new(pink(), mantle()).bold(),
    );
    if rows < 2 {
        return;
    }
    let hint = truncate(&hint, inner_w);
    let offset = inner_w.saturating_sub(text_width(&hint)) / 2;
    canvas.put(
        inner_x + offset,
        y + 1,
        &hint,
        Style::new(overlay0(), mantle()),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_formats(
    canvas: &mut Canvas,
    app: &App,
    inner_x: usize,
    inner_w: usize,
    list_top: usize,
    rows: usize,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    if rows == 0 {
        return;
    }
    if app.dl_formats.is_empty() {
        let text = if app.dl_formatting {
            format!("{} 正在读取格式表…", spinner())
        } else {
            "没有格式，按 Esc 返回候选喵".to_string()
        };
        canvas.put(
            inner_x,
            list_top,
            &truncate(&text, inner_w),
            Style::new(overlay0(), mantle()),
        );
        return;
    }
    // 表头用一块浅浅的底色，和下面的行分开喵~
    canvas.fill(inner_x, list_top, inner_w, 1, Style::new(txt(), surface0()));
    canvas.put(inner_x, list_top, "▍", Style::new(pink(), surface0()));
    let headers = [
        (1, "ID"),
        (12, "类型"),
        (18, "容器"),
        (23, "码率"),
        (31, "大小"),
        (40, "备注"),
    ];
    for (offset, label) in headers {
        if offset + text_width(label) <= inner_w {
            canvas.put(
                inner_x + offset,
                list_top,
                label,
                Style::new(overlay0(), surface0()).bold(),
            );
        }
    }
    if rows < 2 {
        return;
    }
    let visible = rows - 1;
    let offset = app
        .dl_format_selected
        .saturating_sub(visible / 2)
        .min(app.dl_formats.len().saturating_sub(visible));
    for (row, format) in app.dl_formats.iter().skip(offset).take(visible).enumerate() {
        let index = offset + row;
        let y = list_top + 1 + row;
        let selected = index == app.dl_format_selected;
        let row_hover = hover == Some(Hit::FormatRow(index));
        let background = if app.transparent {
            mantle()
        } else if selected {
            surface0()
        } else if row_hover {
            mix(mantle(), surface0(), 0.55)
        } else if index.is_multiple_of(2) {
            mix(mantle(), surface0(), 0.2)
        } else {
            mantle()
        };
        canvas.fill(inner_x, y, inner_w, 1, Style::new(txt(), background));
        canvas.put(
            inner_x,
            y,
            if selected {
                "▌"
            } else if row_hover {
                "▏"
            } else {
                " "
            },
            Style::new(if selected { pink() } else { mauve() }, background),
        );
        hits.push((Hit::FormatRow(index), Rect::new(inner_x, y, inner_w, 1)));
        let id = if format.id.is_empty() {
            "自动"
        } else {
            format.id.as_str()
        };
        canvas.put(
            inner_x + 1,
            y,
            &truncate(&format!("{id:<10}"), 10),
            Style::new(
                if format.id.is_empty() {
                    pink()
                } else if selected {
                    selected_fg()
                } else {
                    accent(index)
                },
                background,
            )
            .bold(),
        );
        let (kind, kind_color) = if format.video {
            ("视频", lavender())
        } else {
            ("音频", peach())
        };
        canvas.put(inner_x + 12, y, kind, Style::new(kind_color, background));
        canvas.put(
            inner_x + 18,
            y,
            &truncate(&format.ext, 4),
            Style::new(sub1(), background),
        );
        let bitrate = if format.abr > 0.0 {
            format!("{:.0}k", format.abr)
        } else if format.tbr > 0.0 {
            format!("{:.0}k", format.tbr)
        } else {
            "-".into()
        };
        canvas.put(
            inner_x + 23,
            y,
            &bitrate,
            Style::new(if selected { pink() } else { yellow() }, background),
        );
        let size = if format.size == 0 {
            "-".into()
        } else {
            let mb = format.size as f64 / 1024.0 / 1024.0;
            format!("{}{:.1}M", if format.size_approx { "~" } else { "" }, mb)
        };
        canvas.put(inner_x + 31, y, &size, Style::new(peach(), background));
        let note = if format.id.is_empty() {
            format!("{} · 推荐喵", format.note)
        } else {
            format.note.clone()
        };
        canvas.put(
            inner_x + 40,
            y,
            &truncate(&note, inner_w.saturating_sub(41)),
            Style::new(
                if format.id.is_empty() {
                    pink()
                } else {
                    surface2()
                },
                background,
            ),
        );
    }
}
