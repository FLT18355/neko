use super::*;
use crate::app::{App, Modal, SETTING_PULSE, TRACK_MENU};
use crate::keymap::ACTIONS;
use crate::library;

const DIGITS: [[&str; 5]; 10] = [
    ["██████", "██  ██", "██  ██", "██  ██", "██████"],
    ["  ██  ", "████  ", "  ██  ", "  ██  ", "██████"],
    ["██████", "    ██", "██████", "██    ", "██████"],
    ["██████", "    ██", "██████", "    ██", "██████"],
    ["██  ██", "██  ██", "██████", "    ██", "    ██"],
    ["██████", "██    ", "██████", "    ██", "██████"],
    ["██████", "██    ", "██████", "██  ██", "██████"],
    ["██████", "    ██", "    ██", "    ██", "    ██"],
    ["██████", "██  ██", "██████", "██  ██", "██████"],
    ["██████", "██  ██", "██████", "    ██", "██████"],
];

/// 每格 2 列宽的方块点阵，宽 47 列；每行等宽。
fn big_clock(stamp: &str) -> [String; 5] {
    let mut rows: [String; 5] = std::array::from_fn(|_| String::new());
    for (index, ch) in stamp.chars().enumerate() {
        if index > 0 {
            for row in &mut rows {
                row.push(' ');
            }
        }
        let slab = match ch.to_digit(10) {
            Some(digit) => DIGITS[digit as usize],
            None => ["  ", "██", "  ", "██", "  "],
        };
        for (row, part) in rows.iter_mut().zip(slab) {
            row.push_str(part);
        }
    }
    rows
}

pub fn draw_full_lyrics(
    canvas: &mut Canvas,
    app: &App,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let width = canvas.width();
    let height = canvas.height();
    canvas.fill(0, 0, width, height, Style::new(txt(), base()));
    let state = &app.mpv.state;
    let Some(path) = state.path.as_ref() else {
        let art = ["   /\\_/\\   ", "  ( o.o )  ", "   > ^ <   "];
        let start = height.saturating_sub(art.len() + 4) / 2;
        for (row, line) in art.iter().enumerate() {
            let text = line.trim_end();
            let x = (width.saturating_sub(text_width(text))) / 2;
            canvas.put(x, start + row, text, Style::new(accent(row), base()).bold());
        }
        canvas.centered(
            start + art.len() + 1,
            "没有正在播放的曲目喵",
            Style::new(overlay0(), base()),
        );
        let back = "Ctrl+F 或 Esc 返回";
        canvas.centered(
            height.saturating_sub(2),
            back,
            Style::new(surface2(), base()),
        );
        let back_width = text_width(back);
        hits.push((
            Hit::LyricsFullBack,
            Rect::new(
                (width.saturating_sub(back_width)) / 2,
                height.saturating_sub(2),
                back_width,
                1,
            ),
        ));
        return;
    };
    let track = app.tracks.iter().find(|track| &track.path == path);
    let meta = track.map(|track| &track.meta);
    let title = state
        .metadata
        .get("title")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "未知曲目".into());
    let artist = state
        .metadata
        .get("artist")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| meta.map(|meta| meta.artist.clone()))
        .filter(|artist| !artist.is_empty())
        .unwrap_or_else(|| "未知歌手".into());
    let album = state
        .metadata
        .get("album")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| meta.map(|meta| meta.album.clone()))
        .filter(|album| !album.is_empty());
    let year = meta
        .map(|meta| meta.year)
        .filter(|year| *year > 0)
        .map(|year| year.to_string());
    let rating = app.rating_of(path);
    let favorite = app.cfg.is_favorite(path);

    // 顶部：渐变封面 + 标题卡，右边是播放状态喵~
    let header_rows = 4usize;
    let cover_w = 9usize;
    let cover_h = header_rows;
    draw_cover_block(canvas, path, 2, 1, cover_w, cover_h, false);
    let text_x = 2 + cover_w + 3;
    let right_info_w = 24usize;
    let title_w = width.saturating_sub(text_x + right_info_w + 4);
    canvas.put(
        text_x,
        1,
        &truncate(&title, title_w),
        Style::new(pink(), base()).bold(),
    );
    canvas.put(
        text_x,
        2,
        &truncate(&artist, title_w),
        Style::new(sub0(), base()).bold(),
    );
    let album_line = match (album, year) {
        (Some(album), Some(year)) => format!("{album} · {year}"),
        (Some(album), None) => album,
        (None, Some(year)) => year,
        (None, None) => String::new(),
    };
    canvas.put(
        text_x,
        3,
        &truncate(&album_line, title_w),
        Style::new(overlay0(), base()),
    );
    // 评分、收藏和音量做成小徽章
    let mut badge_x = text_x;
    if rating > 0 {
        let stars = format!("{} {rating}/5", "★".repeat(rating as usize));
        canvas.put(
            badge_x,
            4,
            &truncate(&stars, title_w),
            Style::new(yellow(), base()),
        );
        badge_x += text_width(&stars) + 2;
    }
    if favorite && title_w > 12 && badge_x + text_width("♥ 收藏") < text_x + title_w {
        canvas.put(badge_x, 4, "♥ 收藏", Style::new(maroon(), base()).bold());
    }

    let status = if state.pause {
        format!("{PAUSE} 已暂停")
    } else {
        format!("{PLAY} 正在播放")
    };
    let status_w = text_width(&status);
    let status_x = width.saturating_sub(status_w + 3);
    canvas.put(
        status_x,
        1,
        &status,
        Style::new(if state.pause { peach() } else { pink() }, base()).bold(),
    );
    let mode = format!("{REPEAT} {}", app.mode_label());
    let mode_x = width.saturating_sub(text_width(&mode) + 3);
    canvas.put(mode_x, 2, &mode, Style::new(mauve(), base()));
    let volume = format!("{VOL} {:.0}%", state.volume);
    let volume_x = width.saturating_sub(text_width(&volume) + 3);
    canvas.put(volume_x, 3, &volume, Style::new(sub1(), base()));

    // 第四行右边挂一排状态小徽章：变速、A-B、睡眠、电台喵~
    let mut badge_right = width.saturating_sub(3);
    let mut badges: Vec<(String, Style)> = Vec::new();
    if (state.speed - 1.0).abs() > 0.001 {
        badges.push((
            format!("{:.2}x", state.speed),
            Style::new(lavender(), base()),
        ));
    }
    if let Some(a) = app.a_point {
        let text = match app.b_point {
            Some(b) => format!(
                "A-B {}→{}",
                library::duration_text(a),
                library::duration_text(b)
            ),
            None => format!("A {}", library::duration_text(a)),
        };
        badges.push((text, Style::new(peach(), base())));
    }
    if app.sleep_minutes > 0 {
        badges.push((
            format!("{CLOCK} {}m", app.sleep_minutes),
            Style::new(accent(3), base()),
        ));
    }
    if app.radio_at.is_some() {
        badges.push(("电台".to_string(), Style::new(accent(4), base())));
    }
    for (text, style) in badges.into_iter().rev() {
        let w = text_width(&text);
        if badge_right < w + 1 {
            break;
        }
        badge_right -= w;
        canvas.put(badge_right, 4, &text, style);
        badge_right = badge_right.saturating_sub(2);
    }

    // 渐变分隔线
    for column in 2..width.saturating_sub(2) {
        let ratio = column as f64 / width.max(1) as f64;
        canvas.put(
            column,
            5,
            "─",
            Style::new(mix(surface0(), rainbow(ratio), 0.45), base()),
        );
    }

    // 底部：进度条、时间、控制按钮。
    let bar_y = height.saturating_sub(4);
    let info_y = height.saturating_sub(3);
    let controls_y = height.saturating_sub(2);
    let body_bottom = bar_y.saturating_sub(1);

    // 左栏歌词
    let left_x = 2usize;
    let left_width = ((width * 58) / 100).clamp(28, width.saturating_sub(26));
    let head = 7usize;
    let area = body_bottom.saturating_sub(head);
    if let Some((index, lines)) = app.current_lyric() {
        if area > 0 {
            let (start, end) = crate::lyrics::window(index, lines.len(), area);
            let count = end.saturating_sub(start);
            let y0 = head + area.saturating_sub(count) / 2;
            // 最左侧一条细细的歌词进度轨道，一眼知道唱到全曲哪里喵~
            if area >= 6 {
                let total = lines.len().max(1);
                let filled = (((index + 1) as f64 / total as f64) * area as f64).round() as usize;
                for offset in 0..area {
                    let on = offset < filled;
                    canvas.put(
                        0,
                        head + offset,
                        "│",
                        Style::new(
                            if on {
                                mix(mauve(), pink(), offset as f64 / area as f64)
                            } else {
                                surface0()
                            },
                            base(),
                        ),
                    );
                }
                let marker = filled.saturating_sub(1).min(area - 1);
                canvas.put(0, head + marker, "◆", Style::new(pink(), base()).bold());
            }
            for (line_index, (_, text)) in lines.iter().enumerate().skip(start).take(count) {
                let y = y0 + line_index - start;
                let distance = line_index.abs_diff(index);
                let content = if line_index == index {
                    format!("{} {}", NOTE, text)
                } else {
                    text.clone()
                };
                let content = truncate(&content, left_width);
                let x = left_x + left_width.saturating_sub(text_width(&content)) / 2;
                if line_index == index {
                    // 当前行铺一条柔和的粉色底，左右各留一点呼吸空间喵~
                    let band_x = left_x + 1;
                    let band_w = left_width.saturating_sub(2);
                    canvas.fill(
                        band_x,
                        y,
                        band_w,
                        1,
                        Style::new(txt(), mix(base(), pink(), 0.14)),
                    );
                }
                let style = if line_index == index {
                    Style::new(pink(), mix(base(), pink(), 0.14)).bold()
                } else if line_index < index {
                    let fade = 0.18 + 0.5 / (distance as f64 + 1.0);
                    Style::new(mix(surface2(), sub0(), fade), base())
                } else {
                    let fade = 0.12 + 0.4 / (distance as f64 + 1.0);
                    Style::new(mix(overlay0(), sub1(), fade), base())
                };
                canvas.put(x, y, &content, style);
            }
        }
    } else {
        let message = truncate("没有找到同名的 .lrc 喵", left_width);
        let x = left_x + left_width.saturating_sub(text_width(&message)) / 2;
        canvas.put(x, head + area / 2, &message, Style::new(overlay0(), base()));
        let hint = truncate("按 i 看曲目详情，Ctrl+F 返回", left_width);
        let x = left_x + left_width.saturating_sub(text_width(&hint)) / 2;
        if area > 2 {
            canvas.put(
                x,
                head + area / 2 + 1,
                &hint,
                Style::new(surface2(), base()),
            );
        }
    }

    // 右栏：点阵时钟 + 频谱，中间用渐变竖线隔开喵~
    let right_x = left_x + left_width + 2;
    let right_width = width.saturating_sub(right_x + 2);
    let divider_x = left_x + left_width + 1;
    for row in 5..body_bottom {
        let ratio = row as f64 / height.max(1) as f64;
        canvas.put(
            divider_x,
            row,
            "│",
            Style::new(mix(surface0(), mauve(), 0.35 + ratio * 0.2), base()),
        );
    }
    if right_width > 0 {
        let clock_top = head;
        let rows = big_clock(&crate::clock::now());
        let clock_width = text_width(&rows[0]);
        let clock_y = clock_top + 1;
        let clock_fits = right_width >= clock_width && clock_y + 5 < bar_y;
        let divider_y;
        if clock_fits {
            let clock_x = right_x + (right_width - clock_width) / 2;
            for (row, text) in rows.iter().enumerate() {
                let color = mix(peach(), pink(), row as f64 / 4.0);
                canvas.put(
                    clock_x,
                    clock_y + row,
                    text,
                    Style::new(color, base()).bold(),
                );
            }
            let queue = match (state.playlist_pos, state.playlist_count) {
                (Some(position), Some(count)) => format!("{LIST} {}/{}", position + 1, count),
                _ => format!("{LIST} —"),
            };
            let info_y = clock_y + 6;
            if info_y < bar_y {
                let info = format!(
                    "{} · {queue} · {VOL} {:.0}%",
                    crate::clock::short_date(),
                    state.volume
                );
                let info = truncate(&info, right_width);
                let x = right_x + (right_width - text_width(&info)) / 2;
                canvas.put(x, info_y, &info, Style::new(surface2(), base()));
                divider_y = info_y + 1;
            } else {
                divider_y = clock_y + 5;
            }
        } else {
            let compact = truncate(&format!("{} {}", CLOCK, crate::clock::now()), right_width);
            let x = right_x + (right_width - text_width(&compact)) / 2;
            canvas.put(
                x,
                clock_top + 1,
                &compact,
                Style::new(peach(), base()).bold(),
            );
            divider_y = clock_top + 3;
        }
        let divider_y = divider_y.min(body_bottom.saturating_sub(2));
        canvas.put(divider_x, divider_y, "├", Style::new(surface1(), base()));
        for column in right_x..right_x + right_width {
            canvas.put(
                column,
                divider_y,
                "─",
                Style::new(mix(surface0(), mauve(), 0.4), base()),
            );
        }
        let cava_top = divider_y + 1;
        let cava_height = body_bottom.saturating_sub(cava_top);
        if right_width >= 6 && cava_height >= 2 {
            draw_cava(canvas, app, right_x, cava_top, right_width, cava_height);
        }
    }

    // 进度条：已播放部分渐变，进度头用小圆点喵~
    let time = state.time_pos.unwrap_or(0.0);
    let duration = state
        .duration
        .or_else(|| meta.map(|meta| meta.duration))
        .unwrap_or(0.0);
    let ratio = if duration > 0.0 {
        (time / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar_x = 2usize;
    let bar_width = width.saturating_sub(4);
    let filled = (bar_width as f64 * ratio).round() as usize;
    for column in 0..bar_width {
        let local = column as f64 / bar_width.max(1) as f64;
        let (ch, color) = if column < filled {
            ("━", mix(mauve(), pink(), local))
        } else {
            ("─", surface0())
        };
        canvas.put(bar_x + column, bar_y, ch, Style::new(color, base()));
    }
    if filled > 0 && filled < bar_width {
        canvas.put(
            bar_x + filled,
            bar_y,
            "●",
            Style::new(pink(), base()).bold(),
        );
    }
    hits.push((Hit::Progress, Rect::new(bar_x, bar_y, bar_width.max(1), 1)));

    // A-B 循环的 A / B 点在进度条上钉个小标签，循环范围一眼看得见喵~
    if duration > 0.0 {
        for (point, label) in [(app.a_point, "A"), (app.b_point, "B")] {
            let Some(point) = point else { continue };
            let column = (bar_width as f64 * (point / duration).clamp(0.0, 1.0)).round() as usize;
            let column = column.min(bar_width.saturating_sub(1));
            canvas.put(
                bar_x + column,
                bar_y,
                label,
                Style::new(peach(), base()).bold(),
            );
        }
    }

    let time_label = if app.remaining {
        format!("-{}", library::duration_text((duration - time).max(0.0)))
    } else {
        library::duration_text(time)
    };
    let stamp = format!("{time_label} / {}", library::track_duration(duration));
    canvas.put(bar_x, info_y, &stamp, Style::new(sub1(), base()));
    hits.push((Hit::Time, Rect::new(bar_x, info_y, text_width(&stamp), 1)));

    // 中间小信息条
    let center = format!(
        "{} {} · {} 声道 · {:.0}%",
        app.mode_label(),
        state
            .audio
            .as_ref()
            .map(|audio| format!("{:.1} kHz", audio.samplerate as f64 / 1000.0))
            .unwrap_or_else(|| "—".into()),
        state
            .audio
            .as_ref()
            .map(|audio| audio.channels)
            .unwrap_or(0),
        state.volume
    );
    // 太窄时中间信息条会让位，先把时间和提示留清楚喵~
    if width >= 90 {
        let center = truncate(&center, width.saturating_sub(48));
        let center_x = (width.saturating_sub(text_width(&center))) / 2;
        canvas.put(center_x, info_y, &center, Style::new(surface2(), base()));
    }

    let hint = if width < 110 {
        "Ctrl+F / Esc 返回"
    } else if state.pause {
        "空格继续 · u 队列 · i 详情 · Ctrl+F 返回"
    } else {
        "空格暂停 · n / p 切歌 · u 队列 · i 详情 · Ctrl+F 返回"
    };
    let hint_width = text_width(hint);
    let hint_x = width.saturating_sub(hint_width + 2);
    canvas.put(
        hint_x,
        info_y,
        hint,
        Style::new(
            if hover == Some(Hit::LyricsFullBack) {
                pink()
            } else {
                surface2()
            },
            base(),
        ),
    );
    hits.push((
        Hit::LyricsFullBack,
        Rect::new(hint_x, info_y, hint_width, 1),
    ));

    // 底部可点击控制条喵~
    let controls: [(String, Hit); 8] = [
        (PREV.to_string(), Hit::Prev),
        (
            if state.pause { PLAY } else { PAUSE }.to_string(),
            Hit::PlayPause,
        ),
        (NEXT.to_string(), Hit::Next),
        (
            if state.mute { MUTE } else { VOL }.to_string(),
            Hit::MuteButton,
        ),
        (
            if favorite { HEART } else { HEART_O }.to_string(),
            Hit::Favorite,
        ),
        (REPEAT.to_string(), Hit::Mode),
        (RANDOM.to_string(), Hit::Shuffle),
        (LIST.to_string(), Hit::Queue),
    ];
    let cell = 3usize;
    let total = controls.len() * cell;
    let mut control_x = (width.saturating_sub(total)) / 2;
    for (index, (icon, hit)) in controls.iter().enumerate() {
        let is_playing = index == 1;
        let hovered = hover == Some(*hit);
        if hovered {
            canvas.fill(
                control_x,
                controls_y,
                cell,
                1,
                Style::new(txt(), mix(base(), surface0(), 0.8)),
            );
        }
        let color = if hovered || is_playing {
            pink()
        } else if index >= 4 {
            sub1()
        } else {
            sub0()
        };
        canvas.put(
            control_x + 1,
            controls_y,
            icon,
            Style::new(
                color,
                if hovered {
                    mix(base(), surface0(), 0.8)
                } else {
                    base()
                },
            )
            .bold(),
        );
        hits.push((*hit, Rect::new(control_x, controls_y, cell, 1)));
        control_x += cell;
    }
}

/// 频谱条：每列取一个频段，底部对齐，顶端用八分块补齐。
fn draw_cava(canvas: &mut Canvas, app: &App, x: usize, y: usize, width: usize, height: usize) {
    const BLOCKS: [&str; 9] = ["", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    let bars = width / 2; // 每两根柱子留一列空隙，才看得出一根根
    // 先铺一条很淡的底部基线
    for column in 0..width {
        canvas.put(
            x + column,
            y + height - 1,
            "▁",
            Style::new(surface0(), base()),
        );
    }
    for bar in 0..bars {
        let column = bar * 2;
        let band = bar * crate::viz::BANDS / bars.max(1);
        let level = f64::from(app.viz[band.min(crate::viz::BANDS - 1)]);
        let eighths = (level * (height * 8) as f64).round() as usize;
        let full = (eighths / 8).min(height);
        let rest = eighths % 8;
        let hue = rainbow(bar as f64 / bars.max(1) as f64 * 0.65);
        for row in 0..full {
            let color = mix(hue, peach(), row as f64 / height.max(1) as f64 * 0.6);
            canvas.put(
                x + column,
                y + height - 1 - row,
                "█",
                Style::new(color, base()),
            );
        }
        if rest > 0 && full < height {
            let color = mix(hue, peach(), full as f64 / height.max(1) as f64 * 0.6);
            canvas.put(
                x + column,
                y + height - 1 - full,
                BLOCKS[rest],
                Style::new(color, base()),
            );
        }
        // 顶端点一颗小亮点，像夜空里的星星
        if rest == 0 && full > 0 && full < height {
            canvas.put(
                x + column,
                y + height - 1 - full,
                "╻",
                Style::new(mix(hue, txt(), 0.5), base()),
            );
        }
        // 峰值帽：比柱顶高一点点，再慢慢落下来，很有直播频谱的味道喵~
        let peak = f64::from(app.viz_peak[band.min(crate::viz::BANDS - 1)]);
        let peak_row = ((peak * height as f64).round() as usize).min(height.saturating_sub(1));
        if peak > level + 0.02 && peak_row > 0 {
            canvas.put(
                x + column,
                y + height - 1 - peak_row,
                "▔",
                Style::new(mix(hue, txt(), 0.65), base()),
            );
        }
    }
}

pub fn draw_modal(
    canvas: &mut Canvas,
    app: &App,
    modal: Modal,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    // 弹窗后面压暗，让面板浮起来；透明模式跳过。
    canvas.dim(0.34);
    match modal {
        Modal::Help => draw_help(canvas, app, hover, hits),
        Modal::Queue => draw_queue(canvas, app, hover, hits),
        Modal::Info => draw_info(canvas, app, hover, hits),
        Modal::Search => draw_input(
            canvas,
            app,
            "搜索曲目",
            "关键词",
            "Enter 应用 · Esc 取消",
            hover,
            hits,
        ),
        Modal::Directory => draw_dirs(canvas, app, hover, hits),
        Modal::DirAdd => draw_input(
            canvas,
            app,
            "添加音乐目录",
            "目录路径（Ctrl+U 清空）",
            "Enter 添加 · Esc 取消",
            hover,
            hits,
        ),
        Modal::Seek => draw_input(
            canvas,
            app,
            "跳转时间",
            "秒 / 分:秒 / ±秒",
            "Enter 跳转 · 例 1:23 或 -15 · Esc 取消",
            hover,
            hits,
        ),
        Modal::Settings => draw_settings(canvas, app, hover, hits),
        Modal::Equalizer => draw_equalizer(canvas, app, hover, hits),
        Modal::AudioDevice => draw_devices(canvas, app, hover, hits),
        Modal::Keybindings => draw_keybindings(canvas, app, hover, hits),
        Modal::Browse => draw_browse(canvas, app, hover, hits),
        Modal::AddMusic => draw_input(
            canvas,
            app,
            "添加音乐",
            "音频文件或目录路径",
            "Enter 复制到音乐目录 · 目录会递归找音频 · Esc 取消",
            hover,
            hits,
        ),
        Modal::RenameTrack => draw_input(
            canvas,
            app,
            "重命名曲目",
            "新文件名（扩展名自动保留）",
            "Enter 保存 · 同时写入标题标签 · Esc 取消",
            hover,
            hits,
        ),
        Modal::MoveFile => draw_input(
            canvas,
            app,
            "移动曲目",
            "目标文件夹路径（Enter 直接移到音乐根目录）",
            "Enter 移动 · 留空用第一个音乐目录 · Esc 取消",
            hover,
            hits,
        ),
        Modal::CopyFile => draw_input(
            canvas,
            app,
            "复制曲目",
            "目标文件夹路径（Enter 直接复制到音乐根目录）",
            "Enter 复制 · 留空用第一个音乐目录 · Esc 取消",
            hover,
            hits,
        ),
        Modal::NewFolder => draw_input(
            canvas,
            app,
            "新建文件夹",
            "文件夹名字（建在当前目录）",
            "Enter 创建 · 会放进当前文件夹 · Esc 取消",
            hover,
            hits,
        ),
        Modal::TrackMenu => draw_track_menu(canvas, app, hover, hits),
        Modal::DeleteTrack => draw_delete(canvas, app, hover, hits),
        Modal::CookiesPath => draw_input(
            canvas,
            app,
            "cookies 文件",
            "路径（留空表示不发送）",
            "Enter 保存 · 例如 ~/cookies.txt · Esc 返回设置",
            hover,
            hits,
        ),
        Modal::YtdlpPath => draw_input(
            canvas,
            app,
            "yt-dlp 路径",
            "可执行文件路径（留空用 PATH）",
            "Enter 保存 · 例如 /usr/bin/yt-dlp · Esc 返回设置",
            hover,
            hits,
        ),
    }
}

fn frame(
    canvas: &mut Canvas,
    width: usize,
    height: usize,
    title: &str,
    hits: &mut Vec<(Hit, Rect)>,
) -> (usize, usize, usize, usize) {
    let screen_width = canvas.width();
    let screen_height = canvas.height();
    let width = width.min(screen_width.saturating_sub(6)).max(10);
    let height = height.min(screen_height.saturating_sub(8)).max(5);
    let x = (screen_width - width) / 2;
    // 打开时从下方滑入，关闭时滑回去。
    let lift = ((1.0 - ease_out(canvas.anim())) * 6.0).round() as usize;
    let y = ((screen_height - height) / 2 + lift).min(screen_height - height);
    canvas.fill(x + 2, y + 1, width, height, Style::new(txt(), crust()));
    canvas.fill(x, y, width, height, Style::new(txt(), mantle()));
    canvas.border(x, y, width, height, title, Style::new(surface1(), mantle()));
    canvas.put(
        x + 2,
        y,
        &format!(" {title} "),
        Style::new(pink(), mantle()).bold(),
    );
    hits.push((Hit::ModalPanel, Rect::new(x, y, width, height)));
    (x, y, width, height)
}

fn ease_out(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    1.0 - (1.0 - progress).powi(3)
}

fn modal_button(
    canvas: &mut Canvas,
    x: usize,
    y: usize,
    limit: usize,
    button: ModalButton,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) -> usize {
    let text = format!(" {} ", button.label());
    let width = text_width(&text);
    if x + width > limit {
        return x;
    }
    let hit = Hit::ModalButton(button);
    let active = hover == Some(hit);
    canvas.put(
        x,
        y,
        &text,
        if active {
            Style::new(pink(), surface1()).bold()
        } else {
            Style::new(sub1(), surface0())
        },
    );
    hits.push((hit, Rect::new(x, y, width, 1)));
    x + width + 1
}

fn draw_help(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let mut entries: Vec<(String, String)> = crate::keymap::ACTIONS
        .iter()
        .map(|action| (app.key_for(*action), action.label().to_string()))
        .collect();
    entries.extend(
        [
            ("j / k", "弹窗内滚动"),
            ("Enter", "确认 / 打开"),
            ("Esc", "关闭弹窗或清除筛选"),
            ("鼠标", "悬停高亮 / 单击选择"),
            ("双击", "播放曲目"),
            ("滚轮", "滚动列表与弹窗"),
            ("音量条", "点击或拖动调音量"),
            ("时间", "点击切换已播放 / 剩余"),
        ]
        .map(|(key, text)| (key.to_string(), text.to_string())),
    );
    let columns = if canvas.width() >= 100 { 3 } else { 2 };
    let rows = entries.len().div_ceil(columns);
    let width = if columns == 3 { 118 } else { 84 };
    let height = (rows + 5).min(canvas.height().saturating_sub(2)).max(5);
    let (x, y, width, height) = frame(canvas, width, height, "快捷键", hits);
    let column_width = (width - 4) / columns;
    let visible = height.saturating_sub(4).max(1);
    let visible_count = visible * columns;
    let offset = app
        .modal_scroll
        .min(entries.len().saturating_sub(visible_count));
    for (index, (key, description)) in entries.iter().skip(offset).take(visible_count).enumerate() {
        let (column, row) = (index / visible, index % visible);
        let tx = x + 2 + column * column_width;
        let ty = y + 2 + row;
        if ty >= y + height - 2 {
            break;
        }
        canvas.put(
            tx,
            ty,
            &format!("{:<12}", truncate(key, 11)),
            Style::new(accent(index), mantle()).bold(),
        );
        canvas.put(
            tx + 13,
            ty,
            &truncate(description, column_width.saturating_sub(14)),
            Style::new(sub1(), mantle()),
        );
    }
    canvas.put(
        x + 2,
        y + height - 2,
        "j/k 滚动",
        Style::new(overlay0(), mantle()),
    );
    let _ = modal_button(
        canvas,
        x + width.saturating_sub(12),
        y + height - 2,
        x + width - 2,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn draw_queue(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let width = canvas.width().saturating_sub(8).clamp(40, 78);
    let height = canvas.height().saturating_sub(4).clamp(8, 26);
    let total: f64 = app.session.iter().map(|track| track.meta.duration).sum();
    let title = format!(
        "播放队列 · {} 首 · {}",
        app.session.len(),
        library::human_duration(total)
    );
    let (x, y, width, height) = frame(canvas, width, height, &title, hits);
    let rows = height.saturating_sub(4);
    if app.session.is_empty() {
        canvas.put(
            x + 2,
            y + 2,
            "队列是空的喵，先挑一首播放",
            Style::new(overlay0(), mantle()),
        );
    } else {
        let offset = app
            .queue_selected
            .saturating_sub(rows / 2)
            .min(app.session.len().saturating_sub(rows));
        let current = app.current_path();
        for (row, track) in app.session.iter().skip(offset).take(rows).enumerate() {
            let index = offset + row;
            let row_y = y + 2 + row;
            let playing = current.as_ref() == Some(&track.path);
            let row_hover = hover == Some(Hit::QueueRow(index));
            let selected = index == app.queue_selected;
            if selected || row_hover {
                canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), surface0()));
            } else if playing && !app.transparent {
                // 正在播放的行铺一层很淡的粉色，扫一眼就能找到喵~
                canvas.fill(
                    x + 1,
                    row_y,
                    width - 2,
                    1,
                    Style::new(txt(), mix(mantle(), pink(), 0.10)),
                );
            }
            let background = if selected || row_hover {
                surface0()
            } else if playing && !app.transparent {
                mix(mantle(), pink(), 0.10)
            } else {
                mantle()
            };
            // 左侧高亮条
            canvas.put(
                x + 1,
                row_y,
                if playing {
                    "▌"
                } else if selected {
                    "▏"
                } else {
                    " "
                },
                Style::new(if playing { pink() } else { mauve() }, background),
            );
            let number_style = if playing {
                Style::new(pink(), background).bold()
            } else if selected {
                Style::new(selected_fg(), background).bold()
            } else {
                Style::new(overlay0(), background)
            };
            canvas.put(x + 2, row_y, &format!("{:>3}", index + 1), number_style);
            let meter = if playing && !app.mpv.state.pause {
                const STEP: [&str; 4] = ["▁", "▃", "▅", "▇"];
                STEP[(app.cache.total_seconds * 4.0) as usize % STEP.len()]
            } else if playing {
                NOTE
            } else {
                " "
            };
            canvas.put(x + 6, row_y, meter, Style::new(pink(), background).bold());

            let time = library::track_duration(track.meta.duration);
            let time_w = text_width(&time).max(5);
            let artist_w = if width >= 56 { 16 } else { 0 };
            let title_w = width.saturating_sub(10 + artist_w + time_w + 3);
            let title_style = if playing {
                Style::new(pink(), background).bold()
            } else if selected || row_hover {
                Style::new(selected_fg(), background).bold()
            } else {
                Style::new(txt(), background)
            };
            canvas.put(x + 8, row_y, &truncate(&track.title, title_w), title_style);
            if artist_w > 0 {
                let artist = &track.meta.artist;
                if !artist.is_empty() && artist != "未知歌手" {
                    canvas.put(
                        x + 8 + title_w + 2,
                        row_y,
                        &truncate(artist, artist_w),
                        Style::new(if playing { sub1() } else { overlay0() }, background),
                    );
                }
            }
            canvas.put(
                x + width - time_w - 2,
                row_y,
                &time,
                Style::new(if playing { pink() } else { surface2() }, background),
            );
            hits.push((Hit::QueueRow(index), Rect::new(x + 1, row_y, width - 2, 1)));
        }
        // 队列太长时在右侧画一条小滚动条喵~
        if app.session.len() > rows {
            let thumb = (rows * rows / app.session.len()).max(1);
            let max_offset = app.session.len() - rows;
            let thumb_top = offset * (rows - thumb) / max_offset.max(1);
            for row in 0..rows {
                let active = row >= thumb_top && row < thumb_top + thumb;
                canvas.put(
                    x + width - 2,
                    y + 2 + row,
                    if active { "▐" } else { "│" },
                    Style::new(
                        if active {
                            rainbow(row as f64 / rows.max(1) as f64)
                        } else {
                            surface0()
                        },
                        mantle(),
                    ),
                );
            }
        }
    }
    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::MoveUp,
        hover,
        hits,
    );
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::MoveDown,
        hover,
        hits,
    );
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Remove,
        hover,
        hits,
    );
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Clear,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Close,
        hover,
        hits,
    );
}

/// 把字节数变成好读的大小喵~
fn human_size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < 3 {
        value /= 1024.0;
        unit += 1;
    }
    match unit {
        0 => format!("{bytes} B"),
        1 => format!("{value:.0} KB"),
        _ => format!("{value:.1} MB"),
    }
}

/// 根据路径生成一个稳定的色相种子，同一首歌的封面颜色不会乱跳喵~
fn cover_seed(path: &std::path::Path) -> usize {
    path.to_string_lossy().bytes().fold(0usize, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as usize)
    })
}

fn draw_cover_block(
    canvas: &mut Canvas,
    path: &std::path::Path,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    transparent: bool,
) {
    let seed = cover_seed(path);
    let from = accent(seed);
    let to = accent(seed + 2);
    for row in 0..height {
        for column in 0..width {
            let ratio =
                (column as f64 / width.max(1) as f64 + row as f64 / height.max(1) as f64) / 2.0;
            let color = mix(from, to, ratio);
            let background = if transparent { mantle() } else { color };
            canvas.put(x + column, y + row, "█", Style::new(color, background));
        }
    }
    if height >= 3 && width >= 5 {
        let color = mix(from, to, 0.5);
        canvas.put(
            x + (width - 1) / 2,
            y + height / 2,
            NOTE,
            Style::new(ink_on(color), color).bold(),
        );
    }
}

fn draw_info(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let width = canvas.width().saturating_sub(10).clamp(58, 96);
    let height = canvas.height().saturating_sub(4).clamp(16, 26);
    let (x, y, width, height) = frame(canvas, width, height, "曲目详情", hits);
    let state = &app.mpv.state;
    let Some(path) = state.path.as_ref() else {
        canvas.put(
            x + 2,
            y + 2,
            "没有正在播放的曲目喵",
            Style::new(overlay0(), mantle()),
        );
        let _ = modal_button(
            canvas,
            x + 2,
            y + height - 2,
            x + width - 2,
            ModalButton::Close,
            hover,
            hits,
        );
        return;
    };
    let track = app.tracks.iter().find(|track| &track.path == path);
    let title = state
        .metadata
        .get("title")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "未知曲目".into());
    let meta = track.map(|track| &track.meta);
    let artist = state
        .metadata
        .get("artist")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| meta.map(|meta| meta.artist.clone()))
        .unwrap_or_else(|| "未知歌手".into());
    let album = state
        .metadata
        .get("album")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| meta.map(|meta| meta.album.clone()))
        .unwrap_or_default();
    let year = state
        .metadata
        .get("date")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| {
            meta.map(|meta| meta.year.to_string())
                .filter(|year| year != "0")
        })
        .unwrap_or_else(|| "—".into());
    let genre = state
        .metadata
        .get("genre")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| meta.map(|meta| meta.genre.clone()))
        .unwrap_or_else(|| "—".into());

    // 左边一块渐变大封面喵~
    let cover_w = (width * 30 / 100).clamp(16, 26);
    let cover_h = height.saturating_sub(10).clamp(6, 10);
    draw_cover_block(
        canvas,
        path,
        x + 2,
        y + 2,
        cover_w,
        cover_h,
        app.transparent,
    );

    let plays = app.plays_of(path);
    let rating = app.rating_of(path);
    let favorite = app.cfg.is_favorite(path);
    let left_x = x + 2;
    let left_w = cover_w;
    let mut left_y = y + cover_h + 3;
    let heart = if favorite {
        "♥ 已收藏"
    } else {
        "♡ 未收藏"
    };
    canvas.put(
        left_x,
        left_y,
        &truncate(heart, left_w),
        Style::new(if favorite { maroon() } else { overlay0() }, mantle()).bold(),
    );
    left_y += 1;
    let stars = format!(
        "{}{} {rating}/5",
        "★".repeat(rating as usize),
        "☆".repeat((5 - rating) as usize)
    );
    canvas.put(
        left_x,
        left_y,
        &truncate(&stars, left_w),
        Style::new(if rating > 0 { yellow() } else { overlay0() }, mantle()),
    );
    left_y += 1;
    canvas.put(
        left_x,
        left_y,
        &truncate(&format!("播放 {plays} 次"), left_w),
        Style::new(sub1(), mantle()),
    );

    // 右边：标题、歌手、专辑和进度条。
    let rx = x + cover_w + 5;
    let rw = (x + width - 2).saturating_sub(rx);
    canvas.put(
        rx,
        y + 2,
        &truncate(&title, rw),
        Style::new(pink(), mantle()).bold(),
    );
    canvas.put(
        rx,
        y + 3,
        &truncate(&artist, rw),
        Style::new(txt(), mantle()).bold(),
    );
    let album_line = if album.is_empty() {
        year.clone()
    } else if year == "—" {
        album.clone()
    } else {
        format!("{album} · {year}")
    };
    canvas.put(
        rx,
        y + 4,
        &truncate(&album_line, rw),
        Style::new(overlay0(), mantle()),
    );

    let position = state.time_pos.unwrap_or(0.0);
    // mpv 还没加载完时退回标签里的时长，详情页不会显示 00:00 喵~
    let duration = state
        .duration
        .or_else(|| meta.map(|meta| meta.duration))
        .unwrap_or(0.0);
    let ratio = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let time_text = format!(
        "{} / {}",
        library::duration_text(position),
        library::duration_text(duration)
    );
    let time_w = text_width(&time_text);
    let bar_w = rw.saturating_sub(time_w + 2);
    for column in 0..bar_w {
        let filled = (column as f64 + 0.5) / bar_w.max(1) as f64 <= ratio;
        canvas.put(
            rx + column,
            y + 6,
            if filled { "━" } else { "─" },
            Style::new(if filled { pink() } else { surface1() }, mantle()),
        );
    }
    canvas.put(
        rx + bar_w + 1,
        y + 6,
        &time_text,
        Style::new(sub1(), mantle()),
    );

    for column in rx..x + width - 2 {
        canvas.put(column, y + 7, "─", Style::new(surface0(), mantle()));
    }

    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_uppercase();
    let size_bytes = std::fs::metadata(path).map(|info| info.len()).unwrap_or(0);
    let bitrate = state
        .bitrate
        .filter(|rate| *rate > 0.0)
        .map(|rate| rate / 1000.0)
        .or_else(|| {
            // 没有实时码率就用文件大小和时长估一个，显示出来更完整~
            if size_bytes > 0 && duration > 0.0 {
                Some(size_bytes as f64 * 8.0 / duration / 1000.0)
            } else {
                None
            }
        })
        .map(|rate| format!("{:.0} kbps", rate))
        .unwrap_or_else(|| "—".into());
    let sample = state
        .audio
        .as_ref()
        .map(|audio| format!("{:.1} kHz", audio.samplerate as f64 / 1000.0))
        .unwrap_or_else(|| "—".into());
    let channels = state
        .audio
        .as_ref()
        .map(|audio| audio.channels.to_string())
        .unwrap_or_else(|| "—".into());
    let size = if size_bytes > 0 {
        human_size(size_bytes)
    } else {
        "—".into()
    };
    let track_no = meta
        .map(|meta| meta.track)
        .filter(|number| *number > 0)
        .map(|number| number.to_string())
        .unwrap_or_else(|| "—".into());
    let folder = {
        let rel = app.relative_folder(path);
        if rel.is_empty() {
            "根目录".to_string()
        } else {
            rel
        }
    };
    let queue = match (state.playlist_pos, state.playlist_count) {
        (Some(position), Some(count)) => format!("{} / {count}", position + 1),
        _ => "—".into(),
    };
    let recent = app
        .cache
        .recent
        .iter()
        .position(|item| item == &path.to_string_lossy())
        .map(|position| format!("第 {} 位", position + 1))
        .unwrap_or_else(|| "—".into());

    let codec = state
        .audio
        .as_ref()
        .map(|audio| audio.format.clone())
        .unwrap_or_else(|| "—".into());
    let duration_text = library::track_duration(duration);
    let fields = [
        ("格式", ext.as_str(), "编码", codec.as_str()),
        ("码率", bitrate.as_str(), "采样率", sample.as_str()),
        ("声道", channels.as_str(), "时长", duration_text.as_str()),
        ("大小", size.as_str(), "年份", year.as_str()),
        ("流派", genre.as_str(), "音轨", track_no.as_str()),
        ("文件夹", folder.as_str(), "队列", queue.as_str()),
        ("最近", recent.as_str(), "评分", stars.as_str()),
    ];
    let col_w = rw / 2;
    let label_w = 8;
    let mut row_y = y + 9;
    for (label_a, value_a, label_b, value_b) in fields {
        if row_y + 1 >= y + height - 3 {
            break;
        }
        canvas.put(rx, row_y, label_a, Style::new(overlay0(), mantle()));
        canvas.put(
            rx + label_w - 2,
            row_y,
            &truncate(value_a, col_w.saturating_sub(label_w + 2)),
            Style::new(sub1(), mantle()).bold(),
        );
        canvas.put(rx + col_w, row_y, label_b, Style::new(overlay0(), mantle()));
        canvas.put(
            rx + col_w + label_w - 2,
            row_y,
            &truncate(value_b, col_w.saturating_sub(label_w + 2)),
            Style::new(sub1(), mantle()).bold(),
        );
        row_y += 1;
    }

    if row_y + 1 < y + height - 2 {
        canvas.put(
            rx,
            row_y + 1,
            &truncate(&format!("路径  {}", path.display()), rw),
            Style::new(surface2(), mantle()),
        );
    }

    // 底栏提示喵~
    let hint = "R 评分 · f 收藏 · Esc 关闭";
    let hint_w = text_width(hint);
    if x + width.saturating_sub(2) > hint_w {
        canvas.put(
            x + width - hint_w - 2,
            y + height - 2,
            hint,
            Style::new(surface2(), mantle()),
        );
    }
    let _ = modal_button(
        canvas,
        x + 2,
        y + height - 2,
        x + width - 2,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn draw_input(
    canvas: &mut Canvas,
    app: &App,
    title: &str,
    label: &str,
    hint: &str,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let width = 70;
    let height = 9;
    let (x, y, width, height) = frame(canvas, width, height, title, hits);
    canvas.put(x + 2, y + 2, label, Style::new(overlay0(), mantle()));
    canvas.fill(
        x + 2,
        y + 3,
        width.saturating_sub(4),
        1,
        Style::new(txt(), surface0()),
    );
    let available = width.saturating_sub(6).max(1);
    let chars: Vec<char> = app.input.chars().collect();
    let cursor = app.input_cursor.min(chars.len());
    let char_width = |ch: char| UnicodeWidthChar::width(ch).unwrap_or(0);
    // 光标始终留在可见区域内；长文本从光标左侧开始裁。
    let mut start = 0usize;
    while start < cursor {
        let used: usize = chars[start..cursor].iter().map(|ch| char_width(*ch)).sum();
        if used <= available.saturating_sub(1) {
            break;
        }
        start += 1;
    }
    let mut text = String::new();
    let mut used = 0usize;
    for ch in &chars[start..] {
        let w = char_width(*ch);
        if used + w > available {
            break;
        }
        text.push(*ch);
        used += w;
    }
    canvas.put(x + 2, y + 3, &text, Style::new(txt(), surface0()));
    let cursor_offset: usize = chars[start..cursor].iter().map(|ch| char_width(*ch)).sum();
    canvas.put(
        x + 2 + cursor_offset.min(available),
        y + 3,
        "▌",
        Style::new(pink(), surface0()).bold(),
    );
    if height >= 9 {
        canvas.put(
            x + 2,
            y + 5,
            &truncate(hint, width.saturating_sub(4)),
            Style::new(overlay0(), mantle()),
        );
    }
    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Confirm,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Cancel,
        hover,
        hits,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_download_page(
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
    let title = if show_formats {
        format!("{NOTE} B 站音乐下载 · 选择格式")
    } else {
        format!("{NOTE} B 站音乐下载")
    };
    canvas.border(
        x,
        top,
        width,
        height,
        &title,
        Style::new(surface1(), mantle()),
    );
    canvas.put(
        x + 2,
        top,
        &truncate(&format!(" {title} "), width.saturating_sub(4)),
        Style::new(pink(), mantle()).bold(),
    );

    let inner_x = x + 2;
    let inner_w = width.saturating_sub(4);
    let mut y = top + 2;
    if y + 1 >= top + height {
        return;
    }

    // 搜索框：点击整行聚焦，右侧的小标签提示 Enter 搜索喵~
    let label = format!("{} 搜索", SEARCH);
    let label_w = text_width(&label);
    canvas.put(inner_x, y, &label, Style::new(mauve(), mantle()).bold());
    let field_x = inner_x + label_w + 2;
    let field_w = inner_w.saturating_sub(label_w + 2);
    if field_w > 4 {
        let field_style = Style::new(
            if app.dl_editing { txt() } else { sub0() },
            if app.dl_editing {
                surface0()
            } else {
                surface1()
            },
        );
        canvas.fill(field_x, y, field_w, 1, field_style);
        let available = field_w.saturating_sub(3).max(1);
        let chars: Vec<char> = app.input.chars().collect();
        let cursor = app.input_cursor.min(chars.len());
        let char_width = |ch: char| UnicodeWidthChar::width(ch).unwrap_or(0);
        let mut start = 0usize;
        while start < cursor {
            let used: usize = chars[start..cursor].iter().map(|ch| char_width(*ch)).sum();
            if used <= available.saturating_sub(1) {
                break;
            }
            start += 1;
        }
        let mut text = String::new();
        let mut used = 0usize;
        for ch in &chars[start..] {
            let w = char_width(*ch);
            if used + w > available {
                break;
            }
            text.push(*ch);
            used += w;
        }
        let placeholder = text.is_empty() && !app.dl_editing;
        if placeholder {
            canvas.put(
                field_x + 1,
                y,
                &truncate("关键词 / BV / av / 链接", field_w.saturating_sub(2)),
                Style::new(overlay0(), surface1()),
            );
        } else {
            canvas.put(
                field_x + 1,
                y,
                &text,
                Style::new(txt(), field_style.bg).bold(),
            );
        }
        if app.dl_editing {
            let cursor_offset: usize = chars[start..cursor].iter().map(|ch| char_width(*ch)).sum();
            canvas.put(
                field_x + 1 + cursor_offset.min(available),
                y,
                "▌",
                Style::new(pink(), surface0()).bold(),
            );
        }
        hits.push((Hit::DownloadInput, Rect::new(inner_x, y, inner_w, 1)));
        let button = " 搜索 Enter ";
        let button_w = text_width(button);
        if field_w > button_w + 2 {
            canvas.put(
                field_x + field_w - button_w,
                y,
                button,
                Style::new(
                    if hover == Some(Hit::DownloadSearch) {
                        pink()
                    } else {
                        peach()
                    },
                    surface0(),
                ),
            );
            hits.push((
                Hit::DownloadSearch,
                Rect::new(field_x + field_w - button_w, y, button_w, 1),
            ));
        }
    }
    y += 1;

    let status = if app.dl_status.is_empty() {
        "输入关键词或 BV 号，Enter 搜索喵"
    } else {
        app.dl_status.as_str()
    };
    let status_color = if app.dl_searching || app.dl_busy || app.dl_formatting {
        peach()
    } else if app.dl_candidates.is_empty() && !show_formats {
        overlay0()
    } else {
        sub1()
    };
    if y < top + height {
        canvas.put(
            inner_x,
            y,
            &truncate(status, inner_w),
            Style::new(status_color, mantle()),
        );
    }
    y += 1;

    if y < top + height {
        if app.dl_busy {
            let bar_width = inner_w.saturating_sub(10);
            let ratio = (app.dl_progress / 100.0).clamp(0.0, 1.0);
            let filled = (bar_width as f32 * ratio).round() as usize;
            for column in 0..bar_width {
                let (ch, color) = if column < filled {
                    ("━", rainbow(column as f64 / bar_width.max(1) as f64))
                } else {
                    ("─", surface1())
                };
                canvas.put(inner_x + column, y, ch, Style::new(color, mantle()));
            }
            canvas.put(
                inner_x + bar_width + 2,
                y,
                &format!("{:>3.0}%", app.dl_progress),
                Style::new(peach(), mantle()).bold(),
            );
        } else if show_formats {
            canvas.put(
                inner_x,
                y,
                &truncate(
                    &format!(
                        "将下载 {} 首 · 选中 id 会作为 -f 参数",
                        app.dl_pending.len()
                    ),
                    inner_w,
                ),
                Style::new(surface2(), mantle()),
            );
        } else {
            canvas.put(
                inner_x,
                y,
                &truncate(
                    &format!(
                        "共 {} 个候选 · 下载目录 {}",
                        app.dl_candidates.len(),
                        app.roots()
                            .into_iter()
                            .next()
                            .unwrap_or_else(crate::config::default_music_dir)
                            .display()
                    ),
                    inner_w,
                ),
                Style::new(surface2(), mantle()),
            );
        }
    }
    y += 1;

    let list_top = y + 1;
    let list_bottom = top + height.saturating_sub(2);
    let rows = list_bottom.saturating_sub(list_top);
    if show_formats {
        draw_download_formats(canvas, app, inner_x, inner_w, list_top, rows, hover, hits);
    } else {
        draw_download_candidates(canvas, app, inner_x, inner_w, list_top, rows, hover, hits);
    }

    let hint = if show_formats {
        "↑/↓ 选格式 · Enter 下载 · Esc 返回候选 · i 改搜索词"
    } else if app.dl_editing {
        "Enter 搜索 · Esc 收起输入 · ↑/↓ 翻候选"
    } else {
        "i/ 输入 · Space 勾选 · a 全选 · Enter 选格式 · Esc 返回歌曲页"
    };
    if top + height >= 2 {
        canvas.put(
            inner_x,
            top + height - 1,
            &truncate(hint, inner_w),
            Style::new(overlay0(), mantle()),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_download_candidates(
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
        let message = if app.dl_searching {
            "搜索中… 结果会出现在这里"
        } else if app.dl_busy {
            "下载中… 可以切到别的页面，下载会继续"
        } else {
            "还没有结果 · 在上面的搜索框输入关键词或 BV 号"
        };
        if rows > 0 {
            canvas.put(
                inner_x,
                list_top,
                &truncate(message, inner_w),
                Style::new(overlay0(), mantle()),
            );
        }
        return;
    }
    if rows == 0 {
        return;
    }
    let offset = app
        .dl_selected
        .saturating_sub(rows / 2)
        .min(total.saturating_sub(rows));
    for (row, candidate) in app.dl_candidates.iter().skip(offset).take(rows).enumerate() {
        let index = offset + row;
        let row_y = list_top + row;
        let selected = index == app.dl_selected;
        let row_hover = hover == Some(Hit::DownloadRow(index));
        let background = if app.transparent {
            mantle()
        } else if selected {
            surface0()
        } else if row_hover {
            mix(mantle(), surface0(), 0.5)
        } else if index.is_multiple_of(2) {
            mix(mantle(), surface0(), 0.22)
        } else {
            mantle()
        };
        if !app.transparent {
            canvas.fill(
                inner_x - 1,
                row_y,
                inner_w + 1,
                1,
                Style::new(txt(), background),
            );
        }
        canvas.put(
            inner_x - 1,
            row_y,
            if selected {
                "▌"
            } else if row_hover {
                "▏"
            } else {
                " "
            },
            Style::new(if selected { pink() } else { mauve() }, background),
        );
        hits.push((
            Hit::DownloadRow(index),
            Rect::new(inner_x - 1, row_y, inner_w + 1, 1),
        ));
        let checked = app.dl_checked.get(index).copied().unwrap_or(false);
        let check_style = if checked {
            Style::new(pink(), background).bold()
        } else if hover == Some(Hit::DownloadCheck(index)) {
            Style::new(lavender(), background)
        } else {
            Style::new(overlay0(), background)
        };
        canvas.put(
            inner_x + 1,
            row_y,
            if checked { "[✓]" } else { "[ ]" },
            check_style,
        );
        hits.push((
            Hit::DownloadCheck(index),
            Rect::new(inner_x + 1, row_y, 3, 1),
        ));
        canvas.put(
            inner_x + 5,
            row_y,
            &format!("{:>2}", index + 1),
            Style::new(accent(index), background).bold(),
        );
        canvas.put(
            inner_x + 8,
            row_y,
            &truncate(&candidate.id, 14),
            Style::new(
                if selected || row_hover {
                    lavender()
                } else {
                    surface2()
                },
                background,
            ),
        );
        let meta = if candidate.duration > 0.0 {
            format!(
                "{} · {}",
                truncate(&candidate.uploader, 16),
                library::duration_text(candidate.duration)
            )
        } else {
            truncate(&candidate.uploader, 20)
        };
        let meta_width = text_width(&meta);
        let title_width = inner_w.saturating_sub(24 + meta_width + 3);
        let title = if candidate.title == candidate.id {
            ""
        } else {
            candidate.title.as_str()
        };
        canvas.put(
            inner_x + 23,
            row_y,
            &truncate(title, title_width),
            Style::new(
                if selected || row_hover {
                    selected_fg()
                } else {
                    txt()
                },
                background,
            )
            .bold(),
        );
        if meta_width + 12 < inner_w {
            canvas.put(
                inner_x + inner_w - meta_width - 1,
                row_y,
                &meta,
                Style::new(surface2(), background),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_download_formats(
    canvas: &mut Canvas,
    app: &App,
    inner_x: usize,
    inner_w: usize,
    list_top: usize,
    rows: usize,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    if app.dl_formats.is_empty() {
        if rows > 0 {
            canvas.put(
                inner_x,
                list_top,
                if app.dl_formatting {
                    "读取格式中…"
                } else {
                    "没有格式，按 Esc 返回候选"
                },
                Style::new(overlay0(), mantle()),
            );
        }
        return;
    }
    if rows == 0 {
        return;
    }
    let header_y = list_top;
    canvas.put(
        inner_x + 1,
        header_y,
        "ID",
        Style::new(surface2(), mantle()),
    );
    canvas.put(
        inner_x + 12,
        header_y,
        "类型",
        Style::new(surface2(), mantle()),
    );
    canvas.put(
        inner_x + 18,
        header_y,
        "容器",
        Style::new(surface2(), mantle()),
    );
    canvas.put(
        inner_x + 23,
        header_y,
        "码率",
        Style::new(surface2(), mantle()),
    );
    canvas.put(
        inner_x + 31,
        header_y,
        "大小",
        Style::new(surface2(), mantle()),
    );
    canvas.put(
        inner_x + 40,
        header_y,
        "备注",
        Style::new(surface2(), mantle()),
    );
    let rows = rows.saturating_sub(1);
    let offset = app
        .dl_format_selected
        .saturating_sub(rows / 2)
        .min(app.dl_formats.len().saturating_sub(rows));
    for (row, format) in app.dl_formats.iter().skip(offset).take(rows).enumerate() {
        let index = offset + row;
        let row_y = list_top + 1 + row;
        let selected = index == app.dl_format_selected;
        let row_hover = hover == Some(Hit::FormatRow(index));
        let background = if app.transparent {
            mantle()
        } else if selected {
            surface0()
        } else if row_hover {
            mix(mantle(), surface0(), 0.5)
        } else if index.is_multiple_of(2) {
            mix(mantle(), surface0(), 0.22)
        } else {
            mantle()
        };
        if !app.transparent {
            canvas.fill(
                inner_x - 1,
                row_y,
                inner_w + 1,
                1,
                Style::new(txt(), background),
            );
        }
        canvas.put(
            inner_x - 1,
            row_y,
            if selected {
                "▌"
            } else if row_hover {
                "▏"
            } else {
                " "
            },
            Style::new(if selected { pink() } else { mauve() }, background),
        );
        hits.push((
            Hit::FormatRow(index),
            Rect::new(inner_x - 1, row_y, inner_w + 1, 1),
        ));
        let id = if format.id.is_empty() {
            "自动"
        } else {
            format.id.as_str()
        };
        canvas.put(
            inner_x + 1,
            row_y,
            &format!("{id:<10}"),
            Style::new(
                if format.id.is_empty() {
                    pink()
                } else {
                    accent(index)
                },
                background,
            ),
        );
        let kind = if format.video { "视频" } else { "音频" };
        canvas.put(inner_x + 12, row_y, kind, Style::new(sub1(), background));
        canvas.put(
            inner_x + 18,
            row_y,
            &truncate(&format.ext, 4),
            Style::new(lavender(), background),
        );
        let abr = if format.abr > 0.0 {
            format!("{:.0}k", format.abr)
        } else if format.tbr > 0.0 {
            format!("{:.0}k", format.tbr)
        } else {
            "-".into()
        };
        canvas.put(inner_x + 23, row_y, &abr, Style::new(peach(), background));
        let size = if format.size == 0 {
            "-".into()
        } else {
            let mb = format.size as f64 / 1024.0 / 1024.0;
            format!("{}{:.1}M", if format.size_approx { "~" } else { "" }, mb)
        };
        canvas.put(inner_x + 31, row_y, &size, Style::new(yellow(), background));
        canvas.put(
            inner_x + 40,
            row_y,
            &truncate(&format.note, inner_w.saturating_sub(41)),
            Style::new(surface2(), background),
        );
    }
}

fn draw_track_menu(
    canvas: &mut Canvas,
    app: &App,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let width = 38;
    let height = TRACK_MENU.len() + 3;
    let (x, y, width, _height) = frame(canvas, width, height, "曲目操作", hits);
    for (index, (label, hint)) in TRACK_MENU.iter().enumerate() {
        let row_y = y + 2 + index;
        let selected = app.track_menu_selected == index;
        let row_hover = hover == Some(Hit::TrackMenuRow(index));
        let background = if selected {
            surface0()
        } else if row_hover {
            mix(mantle(), surface0(), 0.5)
        } else {
            mantle()
        };
        if selected || row_hover {
            canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), background));
        }
        canvas.put(
            x + 2,
            row_y,
            if selected { "▸" } else { " " },
            Style::new(pink(), background),
        );
        canvas.put(
            x + 4,
            row_y,
            label,
            Style::new(
                if selected || row_hover {
                    selected_fg()
                } else {
                    txt()
                },
                background,
            )
            .bold(),
        );
        let hint_width = text_width(hint);
        canvas.put(
            x + width - hint_width - 2,
            row_y,
            hint,
            Style::new(overlay0(), background),
        );
        hits.push((
            Hit::TrackMenuRow(index),
            Rect::new(x + 1, row_y, width - 2, 1),
        ));
    }
}

fn draw_delete(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let width = 68;
    let height = 10;
    let (x, y, width, height) = frame(canvas, width, height, "删除音乐", hits);
    canvas.put(
        x + 2,
        y + 2,
        "确定要删除这个文件吗喵？",
        Style::new(pink(), mantle()).bold(),
    );
    let (name, parent) = app
        .pending_delete
        .as_ref()
        .map(|path| {
            (
                path.file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string()),
                path.parent()
                    .map(|parent| parent.display().to_string())
                    .unwrap_or_default(),
            )
        })
        .unwrap_or_default();
    canvas.put(
        x + 2,
        y + 4,
        &truncate(&name, width.saturating_sub(4)),
        Style::new(txt(), mantle()).bold(),
    );
    canvas.put(
        x + 2,
        y + 5,
        &truncate(&parent, width.saturating_sub(4)),
        Style::new(overlay0(), mantle()),
    );
    canvas.put(
        x + 2,
        y + 6,
        "会从磁盘删除，不能撤销。",
        Style::new(maroon(), mantle()),
    );
    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Confirm,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Cancel,
        hover,
        hits,
    );
}

fn draw_dirs(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let dirs = app.dir_list();
    let width = 88;
    let height = canvas.height().saturating_sub(4).clamp(8, 24);
    let (x, y, width, height) = frame(canvas, width, height, "音乐目录", hits);
    let rows = height.saturating_sub(4);
    if dirs.is_empty() {
        canvas.put(
            x + 2,
            y + 2,
            "还没有目录喵，按 a 添加一个",
            Style::new(overlay0(), mantle()),
        );
    } else {
        let offset = app
            .dir_selected
            .saturating_sub(rows / 2)
            .min(dirs.len().saturating_sub(rows));
        for (row, dir) in dirs.iter().skip(offset).take(rows).enumerate() {
            let index = offset + row;
            let selected = index == app.dir_selected;
            let row_hover = hover == Some(Hit::ModalRow(index));
            let row_y = y + 2 + row;
            let background = if selected {
                surface0()
            } else if row_hover {
                mix(mantle(), surface0(), 0.5)
            } else {
                mantle()
            };
            if selected || row_hover {
                canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), background));
            }
            canvas.put(
                x + 2,
                row_y,
                &format!("{:>2}", index + 1),
                Style::new(accent(index), background).bold(),
            );
            let marker = if index == 0 { HEART } else { " " };
            canvas.put(x + 5, row_y, marker, Style::new(pink(), background));
            canvas.put(
                x + 7,
                row_y,
                &truncate(dir, width.saturating_sub(9)),
                Style::new(if selected { selected_fg() } else { txt() }, background),
            );
            hits.push((Hit::ModalRow(index), Rect::new(x + 1, row_y, width - 2, 1)));
        }
    }
    canvas.put(
        x + 2,
        y + height - 2,
        "↑/↓ 选择 · a 添加 · x 移除 · r 重新扫描",
        Style::new(overlay0(), mantle()),
    );
    let _ = modal_button(
        canvas,
        x + width.saturating_sub(12),
        y + height - 2,
        x + width - 2,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn draw_browse(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let width = 66;
    let height = canvas.height().saturating_sub(6).clamp(10, 26);
    let (x, y, width, height) = frame(canvas, width, height, "浏览曲库", hits);

    let tabs = [("专辑", "album"), ("歌手", "artist"), ("流派", "genre")];
    let mut tab_x = x + 2;
    for (index, (label, kind)) in tabs.into_iter().enumerate() {
        let active = app.browse == kind;
        let hovered = hover == Some(Hit::BrowseTab(index));
        let style = if active {
            Style::new(ink_on(pink()), pink()).bold()
        } else if hovered {
            Style::new(selected_fg(), surface0()).bold()
        } else {
            Style::new(sub1(), mantle())
        };
        let text = format!(" {label} ");
        canvas.put(tab_x, y + 1, &text, style);
        hits.push((
            Hit::BrowseTab(index),
            Rect::new(tab_x, y + 1, text_width(&text), 1),
        ));
        tab_x += text_width(&text) + 1;
    }
    canvas.put(
        x + width - 12,
        y + 1,
        &format!("{} 项", app.browse_groups.len()),
        Style::new(overlay0(), mantle()),
    );

    let rows = height.saturating_sub(5);
    if app.browse_groups.is_empty() {
        canvas.put(
            x + 2,
            y + 3,
            "曲库是空的喵，按 o 换个目录",
            Style::new(overlay0(), mantle()),
        );
    } else {
        let offset = app
            .browse_selected
            .saturating_sub(rows / 2)
            .min(app.browse_groups.len().saturating_sub(rows));
        for (row, group) in app.browse_groups.iter().skip(offset).take(rows).enumerate() {
            let index = offset + row;
            let selected = index == app.browse_selected;
            let row_hover = hover == Some(Hit::ModalRow(index));
            let row_y = y + 3 + row;
            let background = if selected {
                surface1()
            } else if row_hover {
                mix(mantle(), surface0(), 0.55)
            } else {
                mantle()
            };
            if selected || row_hover {
                canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), background));
            }
            canvas.put(
                x + 2,
                row_y,
                &format!(
                    "{:>3}  {}",
                    index + 1,
                    truncate(&group.label, width.saturating_sub(22))
                ),
                if selected || row_hover {
                    Style::new(pink(), background).bold()
                } else {
                    Style::new(txt(), background)
                },
            );
            canvas.put(
                x + width - 18,
                row_y,
                &format!(
                    "{} 首 {}",
                    group.count,
                    library::duration_text(group.duration)
                ),
                Style::new(overlay0(), background),
            );
            hits.push((Hit::ModalRow(index), Rect::new(x + 1, row_y, width - 2, 1)));
        }
    }

    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Open,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn draw_equalizer(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let width = 66;
    let height = app.cfg.eq_gains.len() + 6;
    let (x, y, width, height) = frame(canvas, width, height, "10 段均衡器", hits);
    let bar_x = x + 13;
    let bar_width = 28usize;
    let center = bar_width / 2;
    for row in 0..=app.cfg.eq_gains.len() {
        let row_y = y + 2 + row;
        if row_y >= y + height - 2 {
            break;
        }
        let selected = row == app.eq_selected;
        let row_hover = hover == Some(Hit::EqualizerRow(row));
        let background = if selected {
            surface1()
        } else if row_hover {
            mix(mantle(), surface0(), 0.55)
        } else {
            mantle()
        };
        if selected || row_hover {
            canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), background));
        }
        hits.push((
            Hit::EqualizerRow(row),
            Rect::new(x + 1, row_y, width - 2, 1),
        ));
        let (label, gain) = if row == 0 {
            ("总开关".to_string(), None)
        } else {
            (
                format!("{:>5} Hz", crate::app::EQ_BANDS[row - 1] as u32),
                Some(app.cfg.eq_gains[row - 1]),
            )
        };
        canvas.put(
            x + 2,
            row_y,
            &label,
            if selected {
                Style::new(pink(), background).bold()
            } else {
                Style::new(sub1(), background)
            },
        );
        match gain {
            Some(gain) => {
                let cells = ((bar_width / 2) as f64 * gain.abs() / 12.0).round() as usize;
                for column in 0..bar_width {
                    let distance = column.abs_diff(center);
                    let (ch, color) = if distance == 0 {
                        ("┼", surface2())
                    } else if gain >= 0.0 && column > center && distance <= cells {
                        ("━", peach())
                    } else if gain < 0.0 && column < center && distance <= cells {
                        ("━", lavender())
                    } else {
                        ("─", surface0())
                    };
                    canvas.put(bar_x + column, row_y, ch, Style::new(color, background));
                }
                canvas.put(
                    x + width - 19,
                    row_y,
                    &format!("{gain:+5.0} dB"),
                    Style::new(txt(), background),
                );
                let left_hit = Hit::EqualizerLeft(row);
                let right_hit = Hit::EqualizerRight(row);
                canvas.put(
                    x + width - 9,
                    row_y,
                    "‹",
                    if hover == Some(left_hit) {
                        Style::new(pink(), surface0()).bold()
                    } else {
                        Style::new(overlay0(), background)
                    },
                );
                canvas.put(
                    x + width - 6,
                    row_y,
                    "›",
                    if hover == Some(right_hit) {
                        Style::new(pink(), surface0()).bold()
                    } else {
                        Style::new(overlay0(), background)
                    },
                );
                hits.push((left_hit, Rect::new(x + width - 9, row_y, 1, 1)));
                hits.push((right_hit, Rect::new(x + width - 6, row_y, 1, 1)));
            }
            None => {
                canvas.put(
                    bar_x,
                    row_y,
                    if app.cfg.eq_on { "开启" } else { "关闭" },
                    Style::new(if app.cfg.eq_on { peach() } else { overlay0() }, background),
                );
            }
        }
    }
    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Reset,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn draw_devices(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let width = 72;
    let height = canvas.height().saturating_sub(4).clamp(8, 24);
    let (x, y, width, height) = frame(canvas, width, height, "音频输出设备", hits);
    let rows = height.saturating_sub(4);
    if app.devices.is_empty() {
        canvas.put(
            x + 2,
            y + 2,
            "没有读到音频设备 · 按 r 重试",
            Style::new(overlay0(), mantle()),
        );
    } else {
        let offset = app
            .device_selected
            .saturating_sub(rows / 2)
            .min(app.devices.len().saturating_sub(rows));
        for (row, (name, description)) in app.devices.iter().skip(offset).take(rows).enumerate() {
            let index = offset + row;
            let selected = index == app.device_selected;
            let row_hover = hover == Some(Hit::ModalRow(index));
            let row_y = y + 2 + row;
            if selected || row_hover {
                canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), surface0()));
            }
            let current = *name == app.cfg.audio_device;
            canvas.put(
                x + 2,
                row_y,
                if current { "●" } else { " " },
                Style::new(peach(), if selected { surface0() } else { mantle() }),
            );
            canvas.put(
                x + 4,
                row_y,
                &truncate(description, width.saturating_sub(20)),
                if selected || row_hover {
                    Style::new(pink(), surface0()).bold()
                } else {
                    Style::new(txt(), mantle())
                },
            );
            canvas.put(
                x + width - 14,
                row_y,
                &truncate(name, 12),
                Style::new(overlay0(), if selected { surface0() } else { mantle() }),
            );
            hits.push((Hit::ModalRow(index), Rect::new(x + 1, row_y, width - 2, 1)));
        }
    }
    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Apply,
        hover,
        hits,
    );
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Refresh,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Close,
        hover,
        hits,
    );
}

pub(crate) fn draw_stats_page(
    canvas: &mut Canvas,
    app: &App,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let width = canvas.width();
    let height = canvas.height();
    canvas.fill(0, 0, width, height, Style::new(txt(), base()));

    // 左上角返回按钮喵~
    let back = "‹ 返回";
    let back_style = if hover == Some(Hit::StatsBack) {
        Style::new(base(), pink()).bold()
    } else {
        Style::new(pink(), base()).bold()
    };
    canvas.put(2, 1, back, back_style);
    hits.push((Hit::StatsBack, Rect::new(2, 1, text_width(back), 1)));

    // 右上角清空按钮，清空前会弹确认~（其实就是再按一次 x 啦）
    let clear = "x 清空";
    let clear_x = width.saturating_sub(text_width(clear) + 3);
    let clear_style = if hover == Some(Hit::StatsClear) {
        Style::new(base(), pink()).bold()
    } else {
        Style::new(overlay0(), base()).bold()
    };
    canvas.put(clear_x, 1, clear, clear_style);
    hits.push((Hit::StatsClear, Rect::new(clear_x, 1, text_width(clear), 1)));

    canvas.centered(1, "收 听 统 计", Style::new(sub1(), base()).bold());

    // 总时长艺术字，用彩虹渐变一行一个颜色，亮晶晶的喵~
    let seconds = app.cache.total_seconds.max(0.0);
    let total = seconds as u64;
    let stamp = format!(
        "{:02}:{:02}:{:02}",
        (total / 3600).min(99),
        total % 3600 / 60,
        total % 60
    );
    let art = big_clock(&stamp);
    let art_top = 3usize;
    for (row, line) in art.iter().enumerate() {
        let x = width.saturating_sub(text_width(line)) / 2;
        let color = if row == 4 {
            pink()
        } else {
            rainbow(0.12 + row as f64 * 0.09)
        };
        let style = Style::new(color, base()).bold();
        if art_top + row < height {
            canvas.put(x, art_top + row, line, style);
        }
    }
    if art_top + 5 < height {
        let caption = format!("累计收听 · {}", library::human_duration(seconds));
        canvas.centered(art_top + 5, &caption, Style::new(overlay0(), base()));
    }

    // 三张小卡片：总播放 / 曲目 / 平均每首喵~
    let plays: u64 = app.cache.plays.values().sum();
    let tracks = app.cache.plays.len().max(app.cache.listen_seconds.len());
    let average = if tracks == 0 {
        0.0
    } else {
        seconds / tracks as f64
    };
    let cards = [
        ("总播放", format!("{plays} 次")),
        ("曲目", format!("{tracks} 首")),
        ("平均每首", library::human_duration(average)),
    ];
    let card_top = art_top + 7;
    let gap = 2usize;
    let margin = 6usize;
    let card_w = width.saturating_sub(margin * 2 + gap * (cards.len() - 1)) / cards.len();
    if card_top + 3 < height && card_w >= 12 {
        for (index, (label, value)) in cards.iter().enumerate() {
            let x = margin + index * (card_w + gap);
            canvas.fill(x, card_top, card_w, 3, Style::new(txt(), mantle()));
            canvas.border(x, card_top, card_w, 3, "", Style::new(surface1(), mantle()));
            canvas.put(x + 2, card_top + 1, label, Style::new(overlay0(), mantle()));
            let value_x = x + card_w.saturating_sub(text_width(value) + 2);
            canvas.put(
                value_x,
                card_top + 1,
                value,
                Style::new(accent(index), mantle()).bold(),
            );
        }
    }

    // 最常播放榜，带小方块条形图喵~
    let top_y = card_top + 4;
    if top_y + 1 < height {
        canvas.put(4, top_y, "最常播放", Style::new(pink(), base()).bold());
        let line_from = 4 + text_width("最常播放") + 2;
        for column in line_from..width.saturating_sub(4) {
            canvas.put(column, top_y, "─", Style::new(surface0(), base()));
        }
    }

    let top = app.stats_top(40);
    let list_top = top_y + 1;
    let list_bottom = height.saturating_sub(2);
    let rows = list_bottom.saturating_sub(list_top);
    if rows == 0 {
        return;
    }
    if top.is_empty() {
        canvas.put(
            4,
            list_top,
            "还没有收听记录喵，先放一首吧~",
            Style::new(overlay0(), base()),
        );
        return;
    }

    let offset = app.stats_scroll.min(top.len().saturating_sub(rows));
    let max_plays = top
        .iter()
        .map(|(_, plays, _)| *plays)
        .max()
        .unwrap_or(1)
        .max(1);
    let bar_width = width.saturating_sub(58).clamp(6, 30);
    for (row, (title, plays, seconds)) in top.iter().skip(offset).take(rows).enumerate() {
        let index = offset + row;
        let y = list_top + row;
        let rank_style = match index {
            0 => Style::new(yellow(), base()).bold(),
            1 => Style::new(sub1(), base()).bold(),
            2 => Style::new(peach(), base()).bold(),
            _ => Style::new(overlay0(), base()),
        };
        canvas.put(4, y, &format!("{:>2}", index + 1), rank_style);
        canvas.put(
            7,
            y,
            &truncate(title, width.saturating_sub(bar_width + 30)),
            if index == 0 {
                Style::new(txt(), base()).bold()
            } else {
                Style::new(sub1(), base())
            },
        );
        let filled = ((*plays as f64 / max_plays as f64) * bar_width as f64).round() as usize;
        let bar_x = width.saturating_sub(bar_width + 22);
        let color = if index == 0 { pink() } else { accent(index) };
        for column in 0..bar_width {
            let ch = if column < filled { "█" } else { "░" };
            let style = if column < filled {
                Style::new(color, base())
            } else {
                Style::new(surface1(), base())
            };
            canvas.put(bar_x + column, y, ch, style);
        }
        canvas.put(
            bar_x + bar_width + 1,
            y,
            &format!("{plays} 次 · {}", library::human_duration(*seconds)),
            Style::new(overlay0(), base()),
        );
    }

    let hint = "Esc 返回 · j/k 滚动 · x 清空统计";
    if height >= 2 {
        canvas.centered(height - 1, hint, Style::new(surface2(), base()));
    }
}

fn draw_keybindings(
    canvas: &mut Canvas,
    app: &App,
    hover: Option<Hit>,
    hits: &mut Vec<(Hit, Rect)>,
) {
    let width = 78;
    let height = canvas.height().saturating_sub(4).clamp(10, 28);
    let (x, y, width, height) = frame(canvas, width, height, "自定义快捷键", hits);
    let rows = height.saturating_sub(4);
    let offset = app
        .keybind_selected
        .saturating_sub(rows / 2)
        .min(ACTIONS.len().saturating_sub(rows));
    for row in 0..rows {
        let index = offset + row;
        let Some(action) = ACTIONS.get(index) else {
            break;
        };
        let row_y = y + 2 + row;
        let selected = index == app.keybind_selected;
        let row_hover = hover == Some(Hit::ModalRow(index));
        let background = if selected {
            surface1()
        } else if row_hover {
            mix(mantle(), surface0(), 0.55)
        } else {
            mantle()
        };
        if selected || row_hover {
            canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), background));
        }
        canvas.put(
            x + 2,
            row_y,
            &truncate(action.label(), width.saturating_sub(26)),
            if selected || row_hover {
                Style::new(pink(), background).bold()
            } else {
                Style::new(sub1(), background)
            },
        );
        let key = if selected && app.capture_key {
            "按下新键…".to_string()
        } else {
            truncate(&app.key_for(*action), 18)
        };
        canvas.put(
            x + width - 21,
            row_y,
            &key,
            Style::new(lavender(), background).bold(),
        );
        hits.push((Hit::ModalRow(index), Rect::new(x + 1, row_y, width - 2, 1)));
    }
    let limit = x + width - 2;
    let mut button_x = x + 2;
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Capture,
        hover,
        hits,
    );
    button_x = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Reset,
        hover,
        hits,
    );
    let _ = modal_button(
        canvas,
        button_x,
        y + height - 2,
        limit,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn draw_settings(canvas: &mut Canvas, app: &App, hover: Option<Hit>, hits: &mut Vec<(Hit, Rect)>) {
    let rows = app.settings_rows();
    let width = 78;
    let height = (rows.len() + 5)
        .min(canvas.height().saturating_sub(2))
        .max(5);
    let (x, y, width, height) = frame(canvas, width, height, "设置", hits);
    let visible = height.saturating_sub(4);
    let offset = app
        .setting_selected
        .saturating_sub(visible / 2)
        .min(rows.len().saturating_sub(visible));
    for (index, (label, value)) in rows.iter().enumerate().skip(offset).take(visible) {
        let row_y = y + 2 + (index - offset);
        let selected = app.setting_selected == index;
        let row_hover = hover == Some(Hit::SettingRow(index));
        let pulse = app
            .setting_pulse
            .filter(|(pulse_index, _)| *pulse_index == index)
            .map(|(_, at)| {
                1.0 - (at.elapsed().as_secs_f32() / SETTING_PULSE.as_secs_f32()).min(1.0)
            })
            .unwrap_or(0.0);
        let background = if selected {
            mix(surface1(), accent(index), pulse as f64 * 0.35)
        } else if row_hover {
            surface0()
        } else if pulse > 0.0 {
            mix(mantle(), surface0(), pulse as f64)
        } else {
            mantle()
        };
        if selected || row_hover || pulse > 0.0 {
            canvas.fill(x + 1, row_y, width - 2, 1, Style::new(txt(), background));
        }
        hits.push((
            Hit::SettingRow(index),
            Rect::new(x + 1, row_y, width - 2, 1),
        ));
        let label_style = if selected {
            Style::new(pink(), background).bold()
        } else {
            Style::new(accent(index), background)
        };
        canvas.put(x + 2, row_y, label, label_style);
        let arrows_width = 8;
        let value_width = width.saturating_sub(label_width() + arrows_width + 4);
        canvas.put(
            x + 16,
            row_y,
            &truncate(value, value_width),
            Style::new(txt(), background),
        );
        if index + 2 >= rows.len() {
            canvas.put(
                x + width - 7,
                row_y,
                "—",
                Style::new(surface2(), background),
            );
            continue;
        }
        let left_hover = hover == Some(Hit::SettingLeft(index));
        let right_hover = hover == Some(Hit::SettingRight(index));
        let left_style = if left_hover {
            Style::new(pink(), surface0()).bold()
        } else {
            Style::new(overlay0(), background)
        };
        let right_style = if right_hover {
            Style::new(pink(), surface0()).bold()
        } else {
            Style::new(overlay0(), background)
        };
        canvas.put(x + width - 7, row_y, "‹", left_style);
        canvas.put(x + width - 4, row_y, "›", right_style);
        hits.push((
            Hit::SettingLeft(index),
            Rect::new(x + width - 7, row_y, 1, 1),
        ));
        hits.push((
            Hit::SettingRight(index),
            Rect::new(x + width - 4, row_y, 1, 1),
        ));
    }
    canvas.put(
        x + 2,
        y + height - 2,
        "↑/↓ 选择 · ←/→ 调整 · 双击修改",
        Style::new(overlay0(), mantle()),
    );
    let _ = modal_button(
        canvas,
        x + width.saturating_sub(12),
        y + height - 2,
        x + width - 2,
        ModalButton::Close,
        hover,
        hits,
    );
}

fn label_width() -> usize {
    12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_rows_are_uniform_width() {
        let rows = big_clock("13:33:17");
        let width = text_width(&rows[0]);
        assert_eq!(width, 47);
        assert!(rows.iter().all(|row| text_width(row) == width));
    }
}
