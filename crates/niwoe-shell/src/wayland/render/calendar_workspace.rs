impl NiwoeShell {
    pub(crate) fn draw_calendar_popup(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        debug!(
            "draw_calendar_popup: reason={:?} open={} configured={} calendar_dirty={} commit_expected={}",
            reason,
            self.calendar.open,
            self.surfaces.calendar.configured,
            self.calendar.dirty,
            self.calendar.open && self.surfaces.calendar.configured
        );
        if !self.calendar.open || !self.surfaces.calendar.configured {
            return;
        }

        let _scale = self.surfaces.calendar.enter();
        let surface_w = self.surfaces.calendar.width;
        let surface_h = self.surfaces.calendar.height;
        let card_w = CALENDAR_POPUP_WIDTH;
        let card_h = CALENDAR_POPUP_HEIGHT;

        // Render the card into its own temp buffer at card-natural size.
        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            self.paint_calendar_card(&mut painter, card_w, card_h);
        }
        if !self.present_popup_card(
            CardSurface::Calendar,
            "calendar popup",
            reason,
            &mut card_buf,
            (card_w, card_h),
            (surface_w, surface_h),
        ) {
            return;
        }
        self.calendar.dirty = false;
    }

    /// The card: the month with today marked, or the time when the date is
    /// not known.
    fn paint_calendar_card(&self, painter: &mut Painter<'_>, card_w: u32, card_h: u32) {
        crate::popup_card::draw_card_body(painter, &self.theme);
        let card = Rect {
            x: 0,
            y: 0,
            w: card_w as i32,
            h: card_h as i32,
        };

        let maybe_model = time::local_date().and_then(|date| {
            CalendarMonthModel::for_month(
                date.year,
                date.month,
                Some(date.day),
                self.calendar.display_policy.week_start,
            )
        });

        if let Some(model) = maybe_model {
            self.paint_calendar_month(painter, card, &model);
        } else {
            self.paint_calendar_clock(painter, card);
        }
    }

    /// Title, weekday row and the day grid.
    fn paint_calendar_month(
        &self,
        painter: &mut Painter<'_>,
        card: Rect,
        model: &CalendarMonthModel,
    ) {
        let labels = weekday_labels(self.calendar.display_policy.week_start);
        let header_text = format!("{} {}", month_name(model.month), model.year);
        crate::popup_card::draw_card_title(painter, &self.font, &self.theme, &header_text);
        let content = Rect {
            x: card.x + crate::popup_card::PAD_X,
            y: crate::popup_card::BODY_TOP,
            w: card.w - 2 * crate::popup_card::PAD_X,
            h: (card.h - crate::popup_card::BODY_TOP - crate::popup_card::PAD_BOTTOM).max(1),
        };
        let layout = niwoe_tokens::Calendar::DEFAULT;
        let weekday_y = content.y;
        let weekday_h = layout.weekday_height;
        self.paint_calendar_weekdays(painter, content, &labels);
        self.paint_calendar_days(
            painter,
            content,
            weekday_y + weekday_h + layout.weekday_gap,
            model,
        );
    }

    fn paint_calendar_weekdays(&self, painter: &mut Painter<'_>, content: Rect, labels: &[&str]) {
        let layout = niwoe_tokens::Calendar::DEFAULT;
        let weekday_y = content.y;
        let weekday_h = layout.weekday_height;
        for (col, label) in labels.iter().enumerate() {
            let col = col as i32;
            let cells_w = content.w - (layout.columns - 1) * layout.cell_gap;
            let x0 = content.x + (col * cells_w) / layout.columns + col * layout.cell_gap;
            let x1 = content.x + ((col + 1) * cells_w) / layout.columns + col * layout.cell_gap;
            painter.text_centered(
                &self.font,
                label,
                Rect {
                    x: x0,
                    y: weekday_y,
                    w: x1 - x0,
                    h: weekday_h,
                },
                crate::ui::tokens::glass_dim_from_config(&self.theme),
            );
        }
    }

    /// The day cells from `grid_y` down; today on an accent highlight.
    fn paint_calendar_days(
        &self,
        painter: &mut Painter<'_>,
        content: Rect,
        grid_y: i32,
        model: &CalendarMonthModel,
    ) {
        let layout = niwoe_tokens::Calendar::DEFAULT;
        let grid_h = (content.y + content.h) - grid_y;
        let cells_h = grid_h - (layout.rows - 1) * layout.cell_gap;
        let cells_w = content.w - (layout.columns - 1) * layout.cell_gap;
        for row in 0..layout.rows as usize {
            let row_i32 = row as i32;
            let y0 = grid_y + (row_i32 * cells_h) / layout.rows + row_i32 * layout.cell_gap;
            let y1 = grid_y + ((row_i32 + 1) * cells_h) / layout.rows + row_i32 * layout.cell_gap;
            for col in 0..layout.columns as usize {
                let idx = row * layout.columns as usize + col;
                let Some(day) = model.cells[idx] else {
                    continue;
                };
                let col_i32 = col as i32;
                let x0 =
                    content.x + (col_i32 * cells_w) / layout.columns + col_i32 * layout.cell_gap;
                let x1 = content.x
                    + ((col_i32 + 1) * cells_w) / layout.columns
                    + col_i32 * layout.cell_gap;
                let cell_rect = Rect {
                    x: x0,
                    y: y0,
                    w: x1 - x0,
                    h: y1 - y0,
                };
                let is_today = model.today_day == Some(day);
                let day_text = day.to_string();
                if is_today {
                    let inset = layout.today_inset;
                    let highlight = Rect {
                        x: cell_rect.x + inset,
                        y: cell_rect.y + inset,
                        w: (cell_rect.w - 2 * inset).max(0),
                        h: (cell_rect.h - 2 * inset).max(0),
                    };
                    if highlight.w > 0 && highlight.h > 0 {
                        painter.roundish_rect_with_radius(
                            highlight,
                            self.theme.colors.accent,
                            niwoe_tokens::Radius::DEFAULT.sm,
                        );
                    }
                    painter.text_centered(
                        &self.font,
                        &day_text,
                        cell_rect,
                        crate::ui::tokens::accent_foreground_from_config(&self.theme),
                    );
                } else {
                    painter.text_centered(
                        &self.font,
                        &day_text,
                        cell_rect,
                        crate::ui::tokens::glass_foreground_from_config(&self.theme),
                    );
                }
            }
        }
    }

    /// Without a date: the time, centered.
    fn paint_calendar_clock(&self, painter: &mut Painter<'_>, card: Rect) {
        let time_text = if self.bar.last_clock.is_empty() {
            time::formatted_time(self.appearance.clock)
        } else {
            self.bar.last_clock.clone()
        };
        let text_rect = Rect {
            x: card.x + 12,
            y: card.y + 16,
            w: card.w - 24,
            h: 28,
        };
        painter.text_centered(
            &self.font,
            &time_text,
            text_rect,
            crate::ui::tokens::glass_foreground_from_config(&self.theme),
        );
    }

    pub(crate) fn unmap_calendar_popup(&mut self, reason: CommitReason) {
        debug!(
            "unmap_calendar_popup: reason={:?} open={} configured={} surface=calendar attach_none=true commit=true",
            reason, self.calendar.open, self.surfaces.calendar.configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.calendar.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        // An unmapped layer surface starts over: no buffer until niri has
        // configured it again (see the open path).
        self.surfaces.calendar.configured = false;
        self.calendar.dirty = false;
    }

    pub(crate) fn draw_workspace_popup(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.workspace_popup.open || !self.surfaces.workspace.configured {
            return;
        }
        let _scale = self.surfaces.workspace.enter();
        let surface_w = self.surfaces.workspace.width;
        let surface_h = self.surfaces.workspace.height;
        let card_w = WORKSPACE_POPUP_WIDTH;
        let card_h = WORKSPACE_POPUP_HEIGHT;
        let active_workspace = self.panel_active_workspace() as u32;

        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            workspaces::draw_workspace_popup(
                &mut painter,
                &self.font,
                &self.theme,
                workspaces::WorkspacePopupInput {
                    active_workspace,
                    occupied: self.compositor.occupied_workspaces,
                    hovered_idx: self.workspace_popup.hover_idx,
                },
                &mut self.workspace_popup.state,
            );
        }
        if !self.present_popup_card(
            CardSurface::Workspace,
            "workspace popup",
            reason,
            &mut card_buf,
            (card_w, card_h),
            (surface_w, surface_h),
        ) {
            return;
        }
        self.workspace_popup.dirty = false;
    }

    pub(crate) fn unmap_workspace_popup(&mut self, reason: CommitReason) {
        debug!(
            "unmap_workspace_popup: reason={:?} open={} configured={} surface=workspace attach_none=true commit=true",
            reason, self.workspace_popup.open, self.surfaces.workspace.configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.workspace.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        // An unmapped layer surface starts over: no buffer until niri has
        // configured it again (see the open path).
        self.surfaces.workspace.configured = false;
        self.workspace_popup.dirty = false;
    }
}
