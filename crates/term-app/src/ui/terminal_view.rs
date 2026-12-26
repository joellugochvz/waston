use crate::theme::{
    ACCENT_BLUE, BG_ACTIVE, BG_CARD, BG_CHROME, BG_TERMINAL, BORDER_STRONG, BORDER_SUBTLE,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui::{self, Color32, CornerRadius, Event, FontId, Key, Pos2, Rect, Sense, Stroke, Vec2};
use term_core::{Rgb, SearchMatch, SessionId, TerminalSession, DEFAULT_BG};

pub enum TerminalViewAction {
    FocusPane(SessionId),
    SplitRight,
    SplitDown,
    ClosePane(SessionId),
}

#[derive(Default)]
pub struct TerminalViewState {
    pub selection_start: Option<(usize, usize)>,
    pub selection_end: Option<(usize, usize)>,
    pub last_grid_size: (u16, u16),
    pub pending_resize: Option<((u16, u16), std::time::Instant)>,
    pub search_open: bool,
    pub search_query: String,
    pub search_focus_requested: bool,
    pub search_matches: Vec<SearchMatch>,
    pub search_current: usize,
}

pub fn render_terminal_view(
    ui: &mut egui::Ui,
    session: &mut TerminalSession,
    view_state: &mut TerminalViewState,
    font_size: f32,
    accept_keyboard: bool,
    is_split_pane: bool,
) -> ((u16, u16), Option<TerminalViewAction>) {
    let mut action = None;
    let available = ui.available_rect_before_wrap();
    let pad_x = 12.0;
    let pad_y = 8.0;
    let ppp = ui.ctx().pixels_per_point().max(0.5);
    let snap_px = |v: f32| (v * ppp).round() / ppp;

    let inner_min_x = snap_px(available.min.x + pad_x);
    let inner_min_y = snap_px(available.min.y + pad_y);
    let inner = Rect::from_min_max(
        Pos2::new(inner_min_x, inner_min_y),
        Pos2::new(
            (available.max.x - pad_x).max(inner_min_x + 40.0),
            (available.max.y - pad_y).max(inner_min_y + 40.0),
        ),
    );

    // Fondo negro puro de la terminal
    ui.painter().rect_filled(available, CornerRadius::ZERO, BG_TERMINAL);

    let font_id = FontId::monospace(font_size);
    // Medir el avance real que aplica epaint (que redondea cada glifo a píxel físico)
    // para que las columnas del grid y el cursor coincidan exactamente sin deriva horizontal.
    let (cell_w, cell_h) = ui.fonts(|f| {
        let sample = f.layout_no_wrap("MM".to_owned(), font_id.clone(), TEXT_PRIMARY);
        let measured = sample
            .rows
            .first()
            .and_then(|row| {
                if row.glyphs.len() >= 2 {
                    Some(row.glyphs[1].pos.x - row.glyphs[0].pos.x)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| f.glyph_width(&font_id, 'M'));
        let w = snap_px(measured).max(6.0);
        let h = snap_px(f.row_height(&font_id) * 1.15).max(12.0);
        (w, h)
    });

    let is_minimized = ui.ctx().input(|i| i.viewport().minimized.unwrap_or(false));
    let screen_rect = ui.ctx().screen_rect();
    let viewport_valid = should_allow_terminal_resize(
        is_minimized,
        screen_rect.width(),
        screen_rect.height(),
        available.width(),
        available.height(),
    );

    // Inicializar last_grid_size con el tamaño real del emulador para evitar un resize redundante en el frame 1
    if view_state.last_grid_size == (0, 0) {
        if let Some(snap) = session.snapshot() {
            view_state.last_grid_size = (snap.cols as u16, snap.rows as u16);
        }
    }

    let (target_cols, target_rows) = if viewport_valid {
        (
            ((inner.width() / cell_w).floor() as u16).clamp(24, 320),
            ((inner.height() / cell_h).floor() as u16).clamp(6, 140),
        )
    } else {
        // Nunca redimensionar ConPTY cuando la ventana está minimizada o colapsada:
        // evita que Windows borre el contenido visible o desalinee el cursor de PowerShell/bash.
        view_state.pending_resize = None;
        let fallback = if view_state.last_grid_size != (0, 0) {
            view_state.last_grid_size
        } else {
            (120, 34)
        };
        return (fallback, None);
    };

    if view_state.last_grid_size != (target_cols, target_rows) {
        let now = std::time::Instant::now();
        match view_state.pending_resize {
            Some((size, since)) if size == (target_cols, target_rows) => {
                if since.elapsed() >= std::time::Duration::from_millis(140) {
                    session.resize(target_cols, target_rows);
                    view_state.last_grid_size = (target_cols, target_rows);
                    view_state.pending_resize = None;
                } else {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(35));
                }
            }
            _ => {
                view_state.pending_resize = Some(((target_cols, target_rows), now));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(145));
            }
        }
    } else {
        view_state.pending_resize = None;
    }

    let term_id = ui.id().with(("term_surface", session.id));
    let response = ui.interact(available, term_id, Sense::click_and_drag());

    if !accept_keyboard
        && (response.clicked() || response.drag_started() || response.secondary_clicked())
    {
        action = Some(TerminalViewAction::FocusPane(session.id));
    }

    // Menú contextual con clic derecho
    let has_selection = matches!(
        (view_state.selection_start, view_state.selection_end),
        (Some(a), Some(b)) if a != b
    );
    response.context_menu(|ui| {
        ui.set_min_width(205.0);
        if ui
            .add_enabled(has_selection, egui::Button::new("Copiar selección"))
            .clicked()
        {
            if let (Some(a), Some(b)) = (view_state.selection_start, view_state.selection_end) {
                let text = session.extract_selection(a, b);
                if !text.is_empty() {
                    ui.ctx().copy_text(text);
                }
            }
            ui.close_menu();
        }
        if ui.button("Limpiar consola").clicked() {
            let clear_cmd = if cfg!(windows) { "cls\r" } else { "clear\r" };
            session.write_input(clear_cmd.as_bytes());
            ui.close_menu();
        }
        if ui.button("Buscar en consola (Ctrl+F)").clicked() {
            view_state.search_open = true;
            view_state.search_focus_requested = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Dividir a la derecha (Ctrl+Shift+D)").clicked() {
            action = Some(TerminalViewAction::SplitRight);
            ui.close_menu();
        }
        if ui.button("Dividir abajo (Ctrl+Shift+E)").clicked() {
            action = Some(TerminalViewAction::SplitDown);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Cerrar panel").clicked() {
            action = Some(TerminalViewAction::ClosePane(session.id));
            ui.close_menu();
        }
    });

    // Mantener el foco en la terminal (con lock de Tab y flechas) para que pulsar Tab
    // para autocompletar en PowerShell/CMD/bash nunca salte el foco a otros cuadros de texto.
    if accept_keyboard {
        let clicked_terminal = response.clicked() || response.drag_started();
        let no_widget_focused = ui.ctx().memory(|m| m.focused().is_none());
        if clicked_terminal || (no_widget_focused && !view_state.search_open) {
            ui.ctx().memory_mut(|m| m.request_focus(term_id));
        }
        ui.ctx().memory_mut(|m| {
            m.set_focus_lock_filter(
                term_id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: false,
                },
            );
        });
    }

    // Selección con ratón
    let pos_to_cell = |pos: Pos2| -> (usize, usize) {
        let col = (((pos.x - inner.min.x) / cell_w).floor() as isize)
            .clamp(0, target_cols as isize - 1) as usize;
        let row = (((pos.y - inner.min.y) / cell_h).floor() as isize)
            .clamp(0, target_rows as isize - 1) as usize;
        (row, col)
    };

    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pos) = response.interact_pointer_pos() {
            let cell = pos_to_cell(pos);
            view_state.selection_start = Some(cell);
            view_state.selection_end = Some(cell);
        }
    } else if response.dragged_by(egui::PointerButton::Primary) {
        if let Some(pos) = response.interact_pointer_pos() {
            view_state.selection_end = Some(pos_to_cell(pos));
        }
    } else if response.clicked() {
        view_state.selection_start = None;
        view_state.selection_end = None;
    }

    // Rueda del ratón para scrollback
    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 2.0 {
            let lines = (scroll_y / 14.0).round() as i32;
            if lines != 0 {
                session.scroll_display(lines);
            }
        }
    }

    // Entrada de teclado cuando ningún otro campo de texto (buscador/filtro) tiene el foco
    let other_widget_focused = ui
        .ctx()
        .memory(|m| m.focused().is_some_and(|id| id != term_id));
    if accept_keyboard && !other_widget_focused {
        let events = ui.input(|i| i.events.clone());
        for ev in events {
            match ev {
                Event::Copy => {
                    if let (Some(a), Some(b)) =
                        (view_state.selection_start, view_state.selection_end)
                    {
                        let text = session.extract_selection(a, b);
                        if !text.is_empty() {
                            ui.ctx().copy_text(text);
                        }
                    }
                }
                Event::Paste(text) => {
                    if !text.is_empty() {
                        session.scroll_to_bottom();
                        session.write_input(text.as_bytes());
                    }
                }
                Event::Text(text) => {
                    if !text.is_empty() {
                        session.scroll_to_bottom();
                        session.write_input(text.as_bytes());
                    }
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    // Ctrl+Shift+C copiar selección
                    if modifiers.ctrl && modifiers.shift && key == Key::C {
                        if let (Some(a), Some(b)) =
                            (view_state.selection_start, view_state.selection_end)
                        {
                            let text = session.extract_selection(a, b);
                            if !text.is_empty() {
                                ui.ctx().copy_text(text);
                            }
                        }
                        continue;
                    }
                    // Evitar interceptar atajos globales de Waston
                    if modifiers.ctrl
                        && matches!(
                            key,
                            Key::T | Key::W | Key::B | Key::Tab | Key::F | Key::Comma
                        )
                    {
                        continue;
                    }
                    if modifiers.ctrl
                        && modifiers.shift
                        && matches!(key, Key::U | Key::V | Key::K | Key::D | Key::E)
                    {
                        continue;
                    }
                    if key == Key::F1 {
                        continue;
                    }
                    if let Some(seq) = encode_key_to_vt(key, modifiers) {
                        session.scroll_to_bottom();
                        session.write_input(&seq);
                    }
                }
                _ => {}
            }
        }
    }

    // Renderizado del grid ANSI/TrueColor
    let Some(snap) = session.snapshot() else {
        return ((target_cols, target_rows), action);
    };

    let painter = ui.painter_at(available);
    let sel_range = match (view_state.selection_start, view_state.selection_end) {
        (Some(a), Some(b)) if a != b => {
            if a <= b {
                Some((a, b))
            } else {
                Some((b, a))
            }
        }
        _ => None,
    };

    for row in 0..snap.rows {
        let y = inner.min.y + row as f32 * cell_h;
        let row_offset = row * snap.cols;

        // 1. Fondos por corrida contigua (reduce draw calls)
        let mut col = 0;
        while col < snap.cols {
            let cell = &snap.cells[row_offset + col];
            let selected = is_cell_selected(sel_range, row, col);
            let bg_col = if selected {
                Some(Color32::from_rgba_premultiplied(54, 110, 195, 160))
            } else if cell.bg != DEFAULT_BG {
                Some(rgb_to_c32(cell.bg))
            } else {
                None
            };

            if let Some(fill) = bg_col {
                let start_col = col;
                col += 1;
                while col < snap.cols {
                    let next_cell = &snap.cells[row_offset + col];
                    let next_sel = is_cell_selected(sel_range, row, col);
                    let next_fill = if next_sel {
                        Some(Color32::from_rgba_premultiplied(54, 110, 195, 160))
                    } else if next_cell.bg != DEFAULT_BG {
                        Some(rgb_to_c32(next_cell.bg))
                    } else {
                        None
                    };
                    if next_fill != Some(fill) {
                        break;
                    }
                    col += 1;
                }
                let rect = Rect::from_min_size(
                    Pos2::new(inner.min.x + start_col as f32 * cell_w, y),
                    Vec2::new((col - start_col) as f32 * cell_w, cell_h),
                );
                painter.rect_filled(rect, CornerRadius::ZERO, fill);
            } else {
                col += 1;
            }
        }

        // 2. Texto agrupado por color de primer plano contiguo (solo ASCII en lote;
        // los glifos no-ASCII se colocan por celda exacta para evitar deriva con fuentes fallback)
        let mut col = 0;
        while col < snap.cols {
            let cell = &snap.cells[row_offset + col];
            if cell.ch == ' ' && !cell.underline {
                col += 1;
                continue;
            }
            let start_col = col;
            let fg = rgb_to_c32(cell.fg);
            let underline = cell.underline;
            let is_ascii_run = cell.ch.is_ascii();
            let mut run = String::new();
            run.push(cell.ch);
            col += 1;

            if is_ascii_run {
                while col < snap.cols {
                    let next = &snap.cells[row_offset + col];
                    if !next.ch.is_ascii()
                        || rgb_to_c32(next.fg) != fg
                        || next.underline != underline
                    {
                        break;
                    }
                    run.push(next.ch);
                    col += 1;
                }
            }

            let trimmed_len = run.trim_end().len();
            if trimmed_len > 0 {
                let x = inner.min.x + start_col as f32 * cell_w;
                painter.text(
                    Pos2::new(x, y + cell_h * 0.5),
                    egui::Align2::LEFT_CENTER,
                    &run[..trimmed_len],
                    font_id.clone(),
                    fg,
                );
                if underline {
                    let u_w = run[..trimmed_len].chars().count() as f32 * cell_w;
                    painter.line_segment(
                        [Pos2::new(x, y + cell_h - 1.5), Pos2::new(x + u_w, y + cell_h - 1.5)],
                        Stroke::new(1.0_f32, fg),
                    );
                }
            }
        }
    }

    // Resaltado de coincidencias de búsqueda (Ctrl+F)
    if view_state.search_open {
        view_state.search_matches = session.search_text(&view_state.search_query);
        if view_state.search_matches.is_empty() {
            view_state.search_current = 0;
        } else if view_state.search_current >= view_state.search_matches.len() {
            view_state.search_current = view_state.search_matches.len() - 1;
        }
        for (idx, m) in view_state.search_matches.iter().enumerate() {
            let vis_row = m.abs_line + snap.display_offset as i32;
            if vis_row >= 0 && (vis_row as usize) < snap.rows {
                let y = inner.min.y + vis_row as f32 * cell_h;
                let x = inner.min.x + m.col_start as f32 * cell_w;
                let w = (m.col_end.saturating_sub(m.col_start)) as f32 * cell_w;
                let is_curr = idx == view_state.search_current;
                let fill = if is_curr {
                    Color32::from_rgba_premultiplied(240, 165, 35, 165)
                } else {
                    Color32::from_rgba_premultiplied(180, 130, 30, 85)
                };
                let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, cell_h));
                painter.rect_filled(rect, CornerRadius::same(2), fill);
                if is_curr {
                    painter.rect_stroke(
                        rect,
                        CornerRadius::same(2),
                        Stroke::new(1.0_f32, Color32::from_rgb(255, 200, 75)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }

    // Enlaces clicables con Ctrl+Hover / Ctrl+Clic
    let ctrl_held = ui.input(|i| i.modifiers.ctrl);
    if response.hovered() && ctrl_held {
        if let Some(pos) = ui.ctx().pointer_hover_pos() {
            let (h_row, h_col) = pos_to_cell(pos);
            if h_row < snap.rows {
                let row_offset = h_row * snap.cols;
                let row_text: String = snap.cells[row_offset..row_offset + snap.cols]
                    .iter()
                    .map(|c| c.ch)
                    .collect();
                if let Some((url, start_c, end_c)) = extract_url_at_col(&row_text, h_col) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    let y = inner.min.y + h_row as f32 * cell_h + cell_h - 1.5;
                    let x0 = inner.min.x + start_c as f32 * cell_w;
                    let x1 = inner.min.x + end_c as f32 * cell_w;
                    painter.line_segment(
                        [Pos2::new(x0, y), Pos2::new(x1, y)],
                        Stroke::new(1.3_f32, ACCENT_BLUE),
                    );
                    if response.clicked_by(egui::PointerButton::Primary) {
                        open_url_in_browser(&url);
                    }
                }
            }
        }
    }

    // Cursor de bloque nítido alineado exactamente a la celda activa
    if snap.cursor_visible {
        let cx = inner.min.x + snap.cursor_col as f32 * cell_w;
        let cy = inner.min.y + snap.cursor_row as f32 * cell_h;
        let cursor_rect = Rect::from_min_size(Pos2::new(cx, cy + 1.0), Vec2::new(cell_w.max(2.0), cell_h - 2.0));
        let cursor_color = if accept_keyboard {
            Color32::from_rgba_premultiplied(215, 222, 240, 175)
        } else {
            Color32::from_rgba_premultiplied(140, 146, 165, 95)
        };
        painter.rect_filled(cursor_rect, CornerRadius::same(1), cursor_color);
    }

    // Borde sutil para distinguir el panel activo cuando la pestaña está dividida
    if is_split_pane {
        let border_col = if accept_keyboard {
            Color32::from_rgba_premultiplied(77, 166, 255, 160)
        } else {
            BORDER_SUBTLE
        };
        painter.rect_stroke(
            available.shrink(0.5),
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, border_col),
            egui::StrokeKind::Inside,
        );
    }

    // Barra flotante de búsqueda (Ctrl+F) en la esquina superior derecha del panel
    if view_state.search_open {
        let bar_w = 326.0_f32.min((available.width() - 20.0).max(180.0));
        let bar_rect = Rect::from_min_size(
            Pos2::new(available.max.x - bar_w - 10.0, available.min.y + 8.0),
            Vec2::new(bar_w, 34.0),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
            egui::Frame::NONE
                .fill(BG_CHROME)
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let input_w = (bar_w - 148.0).max(76.0);
                        let edit_resp = ui.add_sized(
                            Vec2::new(input_w, 22.0),
                            egui::TextEdit::singleline(&mut view_state.search_query)
                                .hint_text("Buscar en consola…")
                                .font(FontId::proportional(11.8))
                                .frame(false),
                        );
                        if view_state.search_focus_requested {
                            edit_resp.request_focus();
                            view_state.search_focus_requested = false;
                        }
                        if edit_resp.changed() {
                            view_state.search_matches =
                                session.search_text(&view_state.search_query);
                            view_state.search_current =
                                view_state.search_matches.len().saturating_sub(1);
                            if let Some(m) = view_state.search_matches.get(view_state.search_current)
                            {
                                session.scroll_to_abs_line(m.abs_line);
                            }
                        }

                        let count_str = if view_state.search_query.trim().is_empty() {
                            String::new()
                        } else if view_state.search_matches.is_empty() {
                            "0/0".to_string()
                        } else {
                            format!(
                                "{}/{}",
                                view_state.search_current + 1,
                                view_state.search_matches.len()
                            )
                        };
                        ui.label(
                            egui::RichText::new(count_str)
                                .font(FontId::monospace(10.5))
                                .color(TEXT_MUTED),
                        );

                        let step_prev = ui
                            .add_sized(
                                Vec2::new(28.0, 22.0),
                                egui::Button::new(
                                    egui::RichText::new("Ant").size(10.5).color(TEXT_SECONDARY),
                                )
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                            || (edit_resp.has_focus()
                                && ui.input(|i| i.modifiers.shift && i.key_pressed(Key::Enter)));

                        let step_next = ui
                            .add_sized(
                                Vec2::new(28.0, 22.0),
                                egui::Button::new(
                                    egui::RichText::new("Sig").size(10.5).color(TEXT_SECONDARY),
                                )
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                            || (edit_resp.has_focus()
                                && ui.input(|i| !i.modifiers.shift && i.key_pressed(Key::Enter)));

                        let total = view_state.search_matches.len();
                        if total > 0 {
                            if step_prev {
                                view_state.search_current =
                                    (view_state.search_current + total - 1) % total;
                                let abs_line =
                                    view_state.search_matches[view_state.search_current].abs_line;
                                session.scroll_to_abs_line(abs_line);
                            } else if step_next {
                                view_state.search_current = (view_state.search_current + 1) % total;
                                let abs_line =
                                    view_state.search_matches[view_state.search_current].abs_line;
                                session.scroll_to_abs_line(abs_line);
                            }
                        }

                        if ui
                            .add_sized(
                                Vec2::new(22.0, 22.0),
                                egui::Button::new(
                                    egui::RichText::new("x").size(11.0).color(TEXT_SECONDARY),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            view_state.search_open = false;
                            view_state.search_matches.clear();
                            ui.ctx().memory_mut(|m| m.request_focus(term_id));
                        }
                    });
                });
        });
    }

    // Botón flotante "Ir al final" cuando el usuario hizo scroll hacia arriba
    if snap.display_offset > 0 {
        let pill_size = Vec2::new(124.0, 26.0);
        let pill_rect = Rect::from_center_size(
            Pos2::new(available.center().x, available.max.y - 24.0),
            pill_size,
        );
        let pill_resp = ui.interact(
            pill_rect,
            ui.id().with(("jump_bottom", session.id)),
            Sense::click(),
        );
        let fill = if pill_resp.hovered() { BG_ACTIVE } else { BG_CARD };
        painter.rect_filled(pill_rect, CornerRadius::same(13), fill);
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(13),
            Stroke::new(1.0_f32, if pill_resp.hovered() { ACCENT_BLUE } else { BORDER_STRONG }),
            egui::StrokeKind::Inside,
        );
        painter.text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Ir al final",
            FontId::proportional(11.5),
            TEXT_PRIMARY,
        );
        if pill_resp.clicked() {
            session.scroll_to_bottom();
        }
    }

    // Indicador discreto de actividad en curso (útil en descargas/comandos silenciosos como `irm ... | iex`)
    let status = session.status;
    if status == term_core::SessionStatus::Working {
        if let Some(elapsed) = session.busy_elapsed() {
            if elapsed.as_millis() >= 700 {
                let secs = elapsed.as_secs();
                let label = if secs >= 60 {
                    format!("Ejecutando… {}m {}s", secs / 60, secs % 60)
                } else {
                    format!("Ejecutando… {secs}s")
                };
                let pill_w = (label.len() as f32 * 6.5 + 34.0).clamp(124.0, 210.0);
                let pill_rect = Rect::from_min_size(
                    Pos2::new(available.max.x - pill_w - 14.0, available.max.y - 36.0),
                    Vec2::new(pill_w, 24.0),
                );
                let pill_resp = ui.interact(
                    pill_rect,
                    ui.id().with(("busy_pill", session.id)),
                    Sense::hover(),
                );
                painter.rect_filled(
                    pill_rect,
                    CornerRadius::same(12),
                    Color32::from_rgba_premultiplied(18, 18, 24, 235),
                );
                painter.rect_stroke(
                    pill_rect,
                    CornerRadius::same(12),
                    Stroke::new(1.0_f32, Color32::from_rgb(76, 56, 22)),
                    egui::StrokeKind::Inside,
                );
                let t = ui.input(|i| i.time);
                crate::theme::draw_spinner_arc(
                    &painter,
                    Pos2::new(pill_rect.min.x + 13.0, pill_rect.center().y),
                    4.8,
                    t,
                    crate::theme::STATUS_WORKING,
                );
                painter.text(
                    Pos2::new(pill_rect.min.x + 25.0, pill_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(11.0),
                    TEXT_PRIMARY,
                );
                pill_resp.on_hover_text("Comando en ejecución — pulsa Ctrl+C si deseas cancelarlo");
            }
        }
    } else if status == term_core::SessionStatus::Waiting {
        let pill_rect = Rect::from_min_size(
            Pos2::new(available.max.x - 168.0, available.max.y - 36.0),
            Vec2::new(154.0, 24.0),
        );
        painter.rect_filled(
            pill_rect,
            CornerRadius::same(12),
            Color32::from_rgba_premultiplied(16, 26, 36, 235),
        );
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(12),
            Stroke::new(1.0_f32, Color32::from_rgb(32, 82, 110)),
            egui::StrokeKind::Inside,
        );
        painter.circle_filled(
            Pos2::new(pill_rect.min.x + 13.0, pill_rect.center().y),
            3.5,
            crate::theme::STATUS_WAITING,
        );
        painter.text(
            Pos2::new(pill_rect.min.x + 24.0, pill_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Esperando respuesta…",
            FontId::proportional(11.0),
            TEXT_PRIMARY,
        );
    }

    ((target_cols, target_rows), action)
}

fn is_cell_selected(
    range: Option<((usize, usize), (usize, usize))>,
    row: usize,
    col: usize,
) -> bool {
    let Some(((r0, c0), (r1, c1))) = range else {
        return false;
    };
    if row < r0 || row > r1 {
        return false;
    }
    if r0 == r1 {
        col >= c0 && col <= c1
    } else if row == r0 {
        col >= c0
    } else if row == r1 {
        col <= c1
    } else {
        true
    }
}

fn rgb_to_c32(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

fn encode_key_to_vt(key: Key, mods: egui::Modifiers) -> Option<Vec<u8>> {
    if mods.ctrl && !mods.alt {
        let ctrl_byte = match key {
            Key::A => Some(0x01),
            Key::C => Some(0x03),
            Key::D => Some(0x04),
            Key::E => Some(0x05),
            Key::F => Some(0x06),
            Key::G => Some(0x07),
            Key::H => Some(0x08),
            Key::K => Some(0x0B),
            Key::L => Some(0x0C),
            Key::N => Some(0x0E),
            Key::P => Some(0x10),
            Key::R => Some(0x12),
            Key::U => Some(0x15),
            Key::V => Some(0x16),
            Key::Z => Some(0x1A),
            _ => None,
        };
        if let Some(b) = ctrl_byte {
            return Some(vec![b]);
        }
    }

    match key {
        Key::Enter => Some(b"\r".to_vec()),
        Key::Backspace => Some(vec![0x7F]),
        Key::Tab => {
            if mods.shift {
                Some(b"\x1b[Z".to_vec())
            } else {
                Some(b"\t".to_vec())
            }
        }
        Key::Escape => Some(vec![0x1B]),
        Key::ArrowUp => Some(b"\x1b[A".to_vec()),
        Key::ArrowDown => Some(b"\x1b[B".to_vec()),
        Key::ArrowRight => Some(b"\x1b[C".to_vec()),
        Key::ArrowLeft => Some(b"\x1b[D".to_vec()),
        Key::Home => Some(b"\x1b[H".to_vec()),
        Key::End => Some(b"\x1b[F".to_vec()),
        Key::PageUp => Some(b"\x1b[5~".to_vec()),
        Key::PageDown => Some(b"\x1b[6~".to_vec()),
        Key::Delete => Some(b"\x1b[3~".to_vec()),
        Key::Insert => Some(b"\x1b[2~".to_vec()),
        _ => None,
    }
}

pub(crate) fn should_allow_terminal_resize(
    is_minimized: bool,
    screen_w: f32,
    screen_h: f32,
    avail_w: f32,
    avail_h: f32,
) -> bool {
    !is_minimized
        && screen_w >= 320.0
        && screen_h >= 200.0
        && avail_w >= 180.0
        && avail_h >= 90.0
}

pub(crate) fn extract_url_at_col(line: &str, col: usize) -> Option<(String, usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    if col >= chars.len() || chars[col].is_whitespace() {
        return None;
    }
    let is_url_char = |c: char| !c.is_whitespace() && !matches!(c, '"' | '\'' | '<' | '>' | '`' | '[' | ']' | '{' | '}');
    let mut start = col;
    while start > 0 && is_url_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = col + 1;
    while end < chars.len() && is_url_char(chars[end]) {
        end += 1;
    }
    while end > start && matches!(chars[end - 1], '.' | ',' | ';' | ':' | ')' | '!' | '?') {
        end -= 1;
    }
    let candidate: String = chars[start..end].iter().collect();
    if let Some(scheme_pos) = candidate
        .find("https://")
        .or_else(|| candidate.find("http://"))
    {
        let scheme_chars = candidate[..scheme_pos].chars().count();
        let url = candidate[scheme_pos..].to_string();
        if url.len() > "http://a".len() {
            return Some((url, start + scheme_chars, end));
        }
    }
    None
}

fn open_url_in_browser(url: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_url_at_col, should_allow_terminal_resize};

    #[test]
    fn blocks_conpty_resize_when_minimized_or_collapsed() {
        // Minimizada en Windows: nunca redimensionar
        assert!(!should_allow_terminal_resize(true, 1360.0, 820.0, 1080.0, 760.0));
        // Ventana colapsada a 0x0 durante transición de minimizado
        assert!(!should_allow_terminal_resize(false, 0.0, 0.0, 0.0, 0.0));
        assert!(!should_allow_terminal_resize(false, 160.0, 40.0, 120.0, 20.0));
        // Ventana normal activa: sí permite resize
        assert!(should_allow_terminal_resize(false, 1360.0, 820.0, 960.0, 760.0));
    }

    #[test]
    fn extracts_clickable_url_at_hovered_column() {
        let line = "Abre https://github.com/joellugochvz/waston/releases, gracias";
        let found = extract_url_at_col(line, 12).expect("debe detectar URL");
        assert_eq!(found.0, "https://github.com/joellugochvz/waston/releases");
        assert_eq!(found.1, 5);
        assert!(extract_url_at_col(line, 1).is_none());
    }
}
