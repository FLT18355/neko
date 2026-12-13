use crate::app::{App, Modal};
use crate::keymap::{self, ACTIONS};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub fn handle_key(app: &mut App, key: KeyEvent) {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.quit = true;
        return;
    }
    if app.modal.is_some() {
        handle_modal(app, key);
        return;
    }
    if app.view == "download" {
        handle_download_page(app, key);
        return;
    }
    if app.view == "stats" {
        handle_stats_page(app, key);
        return;
    }
    if app.lyrics_full && key.code == KeyCode::Esc {
        app.lyrics_full = false;
        app.notify("退出全屏歌词");
        return;
    }
    let Some(name) = keymap::key_name(key) else {
        return;
    };
    if let Some(action) = app.bindings.get(&name).copied() {
        app.run_action(action);
    }
}

fn handle_modal(app: &mut App, key: KeyEvent) {
    let Some(modal) = app.modal else {
        return;
    };
    if modal == Modal::Settings {
        match key.code {
            KeyCode::Esc => app.close_modal(),
            KeyCode::Tab | KeyCode::BackTab => app.toggle_settings_focus(),
            KeyCode::Up | KeyCode::Char('k') => {
                if app.settings_focus_left {
                    app.move_category(-1);
                } else {
                    app.move_setting(-1);
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if app.settings_focus_left {
                    app.move_category(1);
                } else {
                    app.move_setting(1);
                }
            }
            KeyCode::Left | KeyCode::Char('h') => {
                if app.settings_focus_left {
                    app.move_category(-1);
                } else {
                    let index = app.setting_selected;
                    app.adjust_setting(index, -1);
                }
            }
            KeyCode::Right | KeyCode::Char('l') => {
                if app.settings_focus_left {
                    app.move_category(1);
                } else {
                    let index = app.setting_selected;
                    app.adjust_setting(index, 1);
                }
            }
            KeyCode::Enter => {
                if app.settings_focus_left {
                    app.focus_settings_pane();
                } else {
                    let index = app.setting_selected;
                    app.activate_setting(index);
                }
            }
            KeyCode::Home => {
                if app.settings_focus_left {
                    app.select_category_edge(false);
                } else {
                    app.select_setting_edge(false);
                }
            }
            KeyCode::End => {
                if app.settings_focus_left {
                    app.select_category_edge(true);
                } else {
                    app.select_setting_edge(true);
                }
            }
            _ => {}
        }
        return;
    }
    if modal == Modal::Keybindings {
        handle_keybindings(app, key);
        return;
    }
    if modal == Modal::Directory {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Up | KeyCode::Char('k') => app.dir_move(-1),
            KeyCode::Down | KeyCode::Char('j') => app.dir_move(1),
            KeyCode::Char('a') => app.open_modal(Modal::DirAdd),
            KeyCode::Char('x') | KeyCode::Char('d') => {
                let index = app.dir_selected;
                app.remove_music_dir(index);
            }
            KeyCode::Char('r') | KeyCode::Enter => app.rescan(),
            _ => {}
        }
        return;
    }
    if modal == Modal::TrackMenu {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Up | KeyCode::Char('k') => app.track_menu_move(-1),
            KeyCode::Down | KeyCode::Char('j') => app.track_menu_move(1),
            KeyCode::Enter => app.run_track_menu(app.track_menu_selected),
            _ => {}
        }
        return;
    }
    if modal == Modal::DeleteTrack {
        match key.code {
            KeyCode::Enter | KeyCode::Char('y') => app.confirm_delete_track(),
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('q') => {
                app.pending_delete = None;
                app.close_modal();
            }
            _ => {}
        }
        return;
    }
    let editing = matches!(
        modal,
        Modal::Search
            | Modal::DirAdd
            | Modal::Seek
            | Modal::AddMusic
            | Modal::RenameTrack
            | Modal::CookiesPath
            | Modal::YtdlpPath
            | Modal::MoveFile
            | Modal::CopyFile
            | Modal::NewFolder
    );
    if editing {
        match key.code {
            KeyCode::Esc => app.cancel_modal(),
            KeyCode::Enter => app.submit_modal(),
            KeyCode::Left => app.input_left(),
            KeyCode::Right => app.input_right(),
            KeyCode::Home => app.input_home(),
            KeyCode::End => app.input_end(),
            KeyCode::Backspace => {
                app.input_backspace();
                if modal == Modal::Search {
                    app.sync_search();
                }
            }
            KeyCode::Delete => {
                app.input_delete();
                if modal == Modal::Search {
                    app.sync_search();
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.input_clear();
                if modal == Modal::Search {
                    app.sync_search();
                }
            }
            KeyCode::Char(ch)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                app.input_insert(ch);
                if modal == Modal::Search {
                    app.sync_search();
                }
            }
            _ => {}
        }
        return;
    }

    match modal {
        Modal::Equalizer => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Up | KeyCode::Char('k') => {
                app.eq_selected = app.eq_selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.eq_selected = (app.eq_selected + 1).min(crate::app::EQ_BANDS.len());
            }
            KeyCode::Left | KeyCode::Char('h') => {
                let row = app.eq_selected;
                app.adjust_eq(row, -1.0);
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let row = app.eq_selected;
                app.adjust_eq(row, 1.0);
            }
            KeyCode::Enter => {
                app.activate_eq_row();
            }
            KeyCode::Char('r') => app.reset_eq(),
            _ => {}
        },
        Modal::Browse => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Up | KeyCode::Char('k') => app.browse_move(-1),
            KeyCode::Down | KeyCode::Char('j') => app.browse_move(1),
            KeyCode::Left | KeyCode::Char('h') => app.browse_cycle(-1),
            KeyCode::Right | KeyCode::Char('l') => app.browse_cycle(1),
            KeyCode::Tab => app.browse_cycle(1),
            KeyCode::BackTab => app.browse_cycle(-1),
            KeyCode::Enter => app.select_browse_group(),
            KeyCode::Home => app.browse_selected = 0,
            KeyCode::End => {
                app.browse_selected = app.browse_groups.len().saturating_sub(1);
            }
            KeyCode::PageUp => app.browse_move(-10),
            KeyCode::PageDown => app.browse_move(10),
            _ => {}
        },
        Modal::AudioDevice => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Up | KeyCode::Char('k') => app.device_move(-1),
            KeyCode::Down | KeyCode::Char('j') => app.device_move(1),
            KeyCode::Enter => app.apply_device(),
            KeyCode::Char('r') => app.open_modal(Modal::AudioDevice),
            _ => {}
        },
        Modal::Queue => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Char('k') | KeyCode::Char('K')
                if key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::SHIFT) =>
            {
                app.queue_move(-1);
            }
            KeyCode::Char('j') | KeyCode::Char('J')
                if key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::SHIFT) =>
            {
                app.queue_move(1);
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                app.queue_selected = app.queue_selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                app.queue_selected =
                    (app.queue_selected + 1).min(app.session.len().saturating_sub(1));
            }
            KeyCode::Char('d') => app.queue_remove(),
            KeyCode::Char('x') => app.queue_clear(),
            KeyCode::Enter => app.play_queue_index(app.queue_selected),
            _ => {}
        },
        _ => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
            KeyCode::Char('?') if modal != Modal::Help => {
                app.close_modal();
                app.open_modal(Modal::Help);
            }
            KeyCode::Char('j') | KeyCode::Down => app.modal_scroll += 1,
            KeyCode::Char('k') | KeyCode::Up => {
                app.modal_scroll = app.modal_scroll.saturating_sub(1);
            }
            KeyCode::PageDown => app.modal_scroll += 10,
            KeyCode::PageUp => app.modal_scroll = app.modal_scroll.saturating_sub(10),
            _ => {}
        },
    }
}

/// 下载页的键盘：编辑时输入文字，收起焦点后方向键翻候选喵~
/// 统计页是全屏页面，Esc 返回，j/k 滚动榜单喵~
fn handle_stats_page(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q') => app.leave_stats(),
        KeyCode::Up | KeyCode::Char('k') => {
            app.stats_scroll = app.stats_scroll.saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => app.stats_scroll += 1,
        KeyCode::Char('x') => {
            app.clear_stats();
            app.stats_scroll = 0;
        }
        _ => {
            if let Some(action) =
                keymap::key_name(key).and_then(|name| app.bindings.get(&name).copied())
            {
                app.run_action(action);
            }
        }
    }
}

fn handle_download_page(app: &mut App, key: KeyEvent) {
    let show_formats = app.dl_formatting || !app.dl_formats.is_empty();
    if app.dl_editing {
        match key.code {
            KeyCode::Esc => app.dl_editing = false,
            KeyCode::Enter => {
                if app.input.trim().is_empty() {
                    app.notify("输入关键词、BV 号或链接喵");
                } else {
                    app.dl_editing = false;
                    app.start_download_search();
                }
            }
            KeyCode::Left => app.input_left(),
            KeyCode::Right => app.input_right(),
            KeyCode::Home => app.input_home(),
            KeyCode::End => app.input_end(),
            KeyCode::Backspace => app.input_backspace(),
            KeyCode::Delete => app.input_delete(),
            KeyCode::Up => {
                app.dl_editing = false;
                if show_formats {
                    app.format_move(-1);
                } else {
                    app.download_move(-1);
                }
            }
            KeyCode::Down => {
                app.dl_editing = false;
                if show_formats {
                    app.format_move(1);
                } else {
                    app.download_move(1);
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.input_clear();
            }
            KeyCode::Char(ch)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                app.input_insert(ch);
            }
            _ => {}
        }
        return;
    }

    if show_formats {
        match key.code {
            KeyCode::Esc | KeyCode::Char('s') => app.back_from_formats(),
            KeyCode::Up | KeyCode::Char('k') => app.format_move(-1),
            KeyCode::Down | KeyCode::Char('j') => app.format_move(1),
            KeyCode::Home => app.dl_format_selected = 0,
            KeyCode::End => {
                app.dl_format_selected = app.dl_formats.len().saturating_sub(1);
            }
            KeyCode::Enter => app.confirm_format_download(),
            KeyCode::Char('i') | KeyCode::Char('/') => app.dl_editing = true,
            KeyCode::Char('q') => app.quit = true,
            _ => {}
        }
        return;
    }

    match key.code {
        KeyCode::Esc => app.leave_download(),
        KeyCode::Up | KeyCode::Char('k') => app.download_move(-1),
        KeyCode::Down | KeyCode::Char('j') => app.download_move(1),
        KeyCode::Home => app.dl_selected = 0,
        KeyCode::End => {
            app.dl_selected = app.dl_candidates.len().saturating_sub(1);
        }
        KeyCode::Char(' ') => {
            if !app.dl_candidates.is_empty() {
                app.toggle_download_check();
            }
        }
        KeyCode::Char('a') => app.toggle_all_download_checks(),
        KeyCode::Enter => {
            if app.dl_candidates.is_empty() {
                app.dl_editing = true;
            } else {
                app.download_selected();
            }
        }
        KeyCode::Char('i') | KeyCode::Char('/') | KeyCode::Char('d') => app.dl_editing = true,
        KeyCode::Char('q') => app.quit = true,
        KeyCode::Tab => app.cycle_view(),
        _ => {}
    }
}

fn handle_keybindings(app: &mut App, key: KeyEvent) {
    if app.capture_key {
        if key.code == KeyCode::Esc {
            app.capture_key = false;
            app.notify("已取消改键");
            return;
        }
        let Some(name) = keymap::key_name(key) else {
            return;
        };
        let action = ACTIONS[app.keybind_selected.min(ACTIONS.len() - 1)];
        app.set_binding(action, name);
        app.capture_key = false;
        return;
    }
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => app.close_modal(),
        KeyCode::Up | KeyCode::Char('k') => {
            app.keybind_selected = app.keybind_selected.saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.keybind_selected = (app.keybind_selected + 1).min(ACTIONS.len() - 1);
        }
        KeyCode::PageUp => app.keybind_selected = app.keybind_selected.saturating_sub(10),
        KeyCode::PageDown => {
            app.keybind_selected = (app.keybind_selected + 10).min(ACTIONS.len() - 1);
        }
        KeyCode::Char('r') => {
            let action = ACTIONS[app.keybind_selected];
            app.reset_binding(action);
        }
        KeyCode::Enter => {
            app.begin_capture_binding();
        }
        _ => {}
    }
}
