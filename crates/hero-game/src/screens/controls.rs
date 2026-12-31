//! Controls: every key and pointer gesture of the game in one place. Opened from the title menu
//! (조작) and from any screen with [`HELP_KEY`] (F1), so a player who never read `README.md` can
//! still find out how to play.
//!
//! Two columns: the action on the left, the keyboard keys and the mouse / touch gesture on the
//! right, separated by `/`. The list scrolls (arrows, PageUp/PageDown, wheel, drag) on canvases
//! too short for it; confirm, cancel or F1 again closes it.
//!
//! Keys are named as plain text; the constants they stand for live in
//! [`crate::quicksave`] (F5 / F6 / F9) and [`crate::screens::battle`] (Tab / Q / E), and the
//! tests of this screen keep the list honest.

use super::backdrop::draw_backdrop;
use crate::app::{Ctx, Enter, Screen, Transition};
use crate::gfx::{fill_rect, Align, FontId, TextStyle};
use crate::input::Dir;
use crate::ui::theme;
use crate::ui::window::{draw_small_arrow, draw_window};
use macroquad::prelude::*;

/// Opens this screen from anywhere (`F1`).
pub const HELP_KEY: KeyCode = KeyCode::F1;
/// Toggles the frame rate readout (`F3`).
pub const FPS_KEY: KeyCode = KeyCode::F3;
/// Toggles fullscreen (with `Alt` + `Enter`).
pub const FULLSCREEN_KEY: KeyCode = KeyCode::F11;

/// One line of the list: the action and the keys / gesture that do it.
pub struct Row {
    pub action: &'static str,
    pub input: &'static str,
}

pub struct Section {
    pub title: &'static str,
    pub rows: &'static [Row],
}

const fn row(action: &'static str, input: &'static str) -> Row {
    Row { action, input }
}

const ALWAYS: &[Row] = &[
    row("操作说明", "F1"),
    row("快速保存", "F5 / 对话、战斗、军营菜单的“快速保存”"),
    row("快速读取", "F9 / 对话、战斗、军营菜单的“快速读取”"),
    row("快速存档位 (1~4)", "F6 / 设置中的“快速存档位”"),
    row("全屏", "F11 · Alt+Enter"),
    row("显示帧率", "F3"),
];

const COMMON: &[Row] = &[
    row("确定", "Z · 回车 · 空格 / 点击或轻触"),
    row("取消 · 菜单", "X · Esc · 退格 / 鼠标右键"),
    row("浏览列表", "方向键 · WASD / 鼠标滚轮"),
    row("删除存档", "在存取档画面按 Delete"),
    row("存档管理", "在存取档画面按 T，可导入、导出或清空"),
];

const BATTLE: &[Row] = &[
    row("移动光标", "方向键 · WASD / 移动鼠标"),
    row(
        "移动地图",
        "Shift + 滚轮横移 / 屏幕边缘、拖拽、滚轮或右键拖拽",
    ),
    row("可行动的部队", "Tab · E 下一队 · Q 上一队"),
    row("加速演出", "长按 Z、回车或空格"),
];

const DRAMA: &[Row] = &[
    row("快进", "长按 Ctrl、Tab 或 X / 右上角按钮"),
    row("对话记录", "L · PageUp / 向上滚动或右上角按钮"),
    row("场景菜单", "短按 X / 鼠标右键"),
];

const ORIGINAL: &[Row] = &[
    row("打开目录", "回车 · Z / 点击"),
    row("上级目录", "Backspace · .."),
    row("按文字查找", "目录名的首字"),
    row("翻页", "PageUp · PageDown"),
    row("粘贴路径", "Ctrl+V · Cmd+V"),
];

/// The whole list, in the order it is shown.
pub const SECTIONS: &[Section] = &[
    Section {
        title: "全局",
        rows: ALWAYS,
    },
    Section {
        title: "通用",
        rows: COMMON,
    },
    Section {
        title: "战斗",
        rows: BATTLE,
    },
    Section {
        title: "对话与场景",
        rows: DRAMA,
    },
    Section {
        title: "原作数据（选择目录）",
        rows: ORIGINAL,
    },
];

/// The whole list, in the order it is shown.
pub fn sections() -> &'static [Section] {
    SECTIONS
}

/// Width of the action column.
const ACTION_COL: f32 = 100.0;
/// Border between the columns and the window edge.
const MARGIN: f32 = 10.0;
/// Room at the right of the key column for the scroll arrows.
const GUTTER: f32 = 10.0;
/// Height of the heading above the list.
const HEADER: f32 = 24.0;
/// Height of the closing hint below the list.
const FOOTER: f32 = 18.0;
/// Height of a line of the small font.
const LINE: f32 = 12.0;
/// Height of a section title line, gap included. Two lines tall (the title sits on the lower
/// one), so every line of the list is a whole number of [`LINE`]s and scrolling by whole lines
/// can bring any line fully into view.
const SECTION: f32 = 2.0 * LINE;

/// A laid-out line of the list.
enum Line {
    Section(usize),
    /// Index into the depth-first run of rows of [`sections`], and the wrapped right column.
    Row(usize, Vec<String>),
}

pub struct ControlsScreen {
    /// Laid out on the canvas when the screen is entered.
    lines: Vec<Line>,
    /// Height of each line of `lines`.
    heights: Vec<f32>,
    total: f32,
    scroll: f32,
    /// The list's rectangle on the canvas (clipping and hit tests).
    area: Rect,
    /// Opened over a running game (F1): the screen below stays visible.
    overlay: bool,
}

impl ControlsScreen {
    /// The screen as the title menu opens it: a normal screen with the backdrop.
    pub fn new() -> ControlsScreen {
        ControlsScreen {
            lines: Vec::new(),
            heights: Vec::new(),
            total: 0.0,
            scroll: 0.0,
            area: Rect::new(0.0, 0.0, 0.0, 0.0),
            overlay: false,
        }
    }

    /// The screen as F1 opens it: an overlay, so the game below keeps its state and stays
    /// visible behind it.
    pub fn overlay() -> ControlsScreen {
        ControlsScreen {
            overlay: true,
            ..ControlsScreen::new()
        }
    }

    fn layout(&mut self, ctx: &Ctx) {
        let canvas = ctx.gfx.size();
        let width = (canvas.x - MARGIN - ACTION_COL - MARGIN - GUTTER).max(40.0);
        self.lines.clear();
        self.heights.clear();
        self.total = 0.0;
        let mut row_index = 0;
        for (s, section) in sections().iter().enumerate() {
            self.lines.push(Line::Section(s));
            self.heights.push(SECTION);
            self.total += SECTION;
            for row in section.rows {
                let wrapped = ctx.gfx.wrap(row.input, FontId::Small, 1, width);
                let h = wrapped.len().max(1) as f32 * LINE;
                self.lines.push(Line::Row(row_index, wrapped));
                self.heights.push(h);
                self.total += h;
                row_index += 1;
            }
        }
        self.scroll = 0.0;
        self.area = Rect::new(
            MARGIN,
            HEADER,
            canvas.x - 2.0 * MARGIN,
            (canvas.y - FOOTER - HEADER).max(1.0),
        );
    }

    fn max_scroll(&self) -> f32 {
        // Whole lines, matching the scroll step and the whole-line drawing below: the list shows
        // the top `view` of its area, so that its last line ends on a line boundary.
        let view = ((self.area.h / LINE).floor() * LINE).max(LINE);
        (self.total - view).max(0.0)
    }

    /// The action of the `n`th row of the list (see [`sections`]).
    fn action_of(n: usize) -> &'static str {
        sections()
            .iter()
            .flat_map(|s| s.rows)
            .nth(n)
            .map_or("", |r| r.action)
    }
}

/// `offset` moved to the nearest whole line and clamped to `max`. The list draws only lines
/// fully inside its area (text is not clipped), so a fractional offset would make rows vanish
/// instead of sliding.
fn snap_to_line(offset: f32, max: f32) -> f32 {
    ((offset / LINE).round() * LINE).clamp(0.0, max)
}

impl Default for ControlsScreen {
    fn default() -> Self {
        ControlsScreen::new()
    }
}

impl Screen for ControlsScreen {
    fn name(&self) -> &'static str {
        "controls"
    }

    fn is_overlay(&self) -> bool {
        self.overlay
    }

    fn on_enter(&mut self, ctx: &mut Ctx, _how: Enter) {
        self.layout(ctx);
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        let max_scroll = self.max_scroll();
        // Whole lines, like the arrow step: the list draws only lines fully inside its area.
        let page = ((self.area.h / LINE).floor() * LINE).max(LINE);
        let mut step = 0.0;
        match ctx.input.nav() {
            Some(Dir::Up) => step -= LINE,
            Some(Dir::Down) => step += LINE,
            _ => {}
        }
        if ctx.input.key_pressed(KeyCode::PageUp) {
            step -= page;
        }
        if ctx.input.key_pressed(KeyCode::PageDown) {
            step += page;
        }
        if ctx.input.hovering(self.area) {
            step += ctx.input.wheel() as f32 * 3.0 * LINE;
        }
        if let Some(d) = ctx.input.drag() {
            if self.area.contains(d.origin) {
                step -= d.delta.y;
            }
        }
        self.scroll = snap_to_line(self.scroll + step, max_scroll);
        // F1 also closes it (the same key opens it from any screen).
        if ctx.input.confirm() || ctx.input.cancel() || ctx.input.key_pressed(HELP_KEY) {
            return Transition::Pop;
        }
        Transition::None
    }

    fn draw(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        let canvas = gfx.size();
        if self.overlay {
            fill_rect(gfx.screen(), Color::new(0.0, 0.0, 0.02, 0.72));
        } else {
            draw_backdrop(canvas, ctx.time);
        }
        let frame = Rect::new(
            MARGIN - 6.0,
            2.0,
            canvas.x - 2.0 * (MARGIN - 6.0),
            canvas.y - 4.0,
        );
        draw_window(frame);
        gfx.text_aligned(
            "操作指南",
            frame.x,
            frame.y + 5.0,
            frame.w,
            Align::Center,
            TextStyle::main(theme::TEXT_ACCENT).shadow(theme::TEXT_SHADOW),
        );

        let text_x = MARGIN + ACTION_COL;
        let section_style = TextStyle::small(theme::TEXT_ACCENT).shadow(theme::TEXT_SHADOW);
        let key_style = TextStyle::small(theme::TEXT);
        let action_style = TextStyle::small(theme::TEXT_DIM);
        let mut y = self.area.y - self.scroll;
        for (i, line) in self.lines.iter().enumerate() {
            let h = self.heights[i];
            // Only lines fully inside the list area are drawn: text is not clipped by anything
            // below this, so a half-scrolled line would spill over the heading or the hint.
            let visible = y >= self.area.y - 0.5 && y + h <= self.area.bottom() + 0.5;
            match line {
                Line::Section(s) => {
                    if visible {
                        // On the lower of its two lines: the upper one is the gap above it.
                        gfx.text(
                            &format!("[{}]", sections()[*s].title),
                            MARGIN,
                            y + LINE,
                            section_style,
                        );
                    }
                }
                Line::Row(n, wrapped) => {
                    if visible {
                        let action = Self::action_of(*n);
                        // Centre the action against its (possibly several) key lines.
                        gfx.text(action, MARGIN, y + (h - LINE) / 2.0, action_style);
                        gfx.text_lines(wrapped, text_x, y, key_style);
                    }
                }
            }
            y += h;
        }
        // Arrows drawn as shapes: the small font may have no triangle glyphs.
        let arrow_x = frame.right() - 8.0;
        if self.scroll > 0.0 {
            draw_small_arrow(arrow_x, self.area.y - 5.0, false, theme::TEXT_ACCENT);
        }
        if self.scroll < self.max_scroll() {
            draw_small_arrow(arrow_x, self.area.bottom() + 4.0, true, theme::TEXT_ACCENT);
        }
        gfx.text_aligned(
            "Z · X · F1 · 点击关闭　方向键或滚轮翻页",
            frame.x,
            canvas.y - FOOTER + 2.0,
            frame.w,
            Align::Center,
            TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every section has rows, every row names both an action and keys, and the keys the game
    /// binds are in the list (F1, F5, F6, F9, F3, F11, Tab / Q / E, PageUp, Delete, T).
    #[test]
    fn the_list_covers_every_binding() {
        let sections = sections();
        assert!(!sections.is_empty());
        let all: Vec<&Row> = sections.iter().flat_map(|s| s.rows.iter()).collect();
        assert!(all
            .iter()
            .all(|r| !r.action.is_empty() && !r.input.is_empty()));
        let text: String = all.iter().map(|r| r.input).collect::<Vec<_>>().join(" ");
        for key in [
            "F1",
            "F3",
            "F5",
            "F6",
            "F9",
            "F11",
            "Alt+Enter",
            "Tab",
            "Q",
            "E",
            "PageUp",
            "Delete",
            "在存取档画面按 T",
            "Esc",
            "Backspace",
            "WASD",
            "Ctrl",
        ] {
            assert!(text.contains(key), "{key} missing from the list: {text}");
        }
        // The constants and the list agree.
        assert_eq!(HELP_KEY, KeyCode::F1);
        assert_eq!(FPS_KEY, KeyCode::F3);
        assert_eq!(FULLSCREEN_KEY, KeyCode::F11);
        assert_eq!(crate::quicksave::SAVE_KEY, KeyCode::F5);
        assert_eq!(crate::quicksave::SLOT_KEY, KeyCode::F6);
        assert_eq!(crate::quicksave::LOAD_KEY, KeyCode::F9);
    }

    /// The list is longer than the space under its heading on the default canvas, so it
    /// scrolls; and `action_of` walks the rows in the same order `layout` numbers them.
    #[test]
    fn the_list_is_numbered_in_the_drawn_order() {
        let rows: Vec<&Row> = sections().iter().flat_map(|s| s.rows.iter()).collect();
        for (n, row) in rows.iter().enumerate() {
            assert_eq!(ControlsScreen::action_of(n), row.action);
        }
        assert_eq!(ControlsScreen::action_of(rows.len()), "");
        let area = crate::gfx::DEFAULT_CANVAS.y - FOOTER - HEADER;
        let sections_h = sections().len() as f32 * SECTION;
        assert!(
            rows.len() as f32 * LINE + sections_h > area,
            "the list fits without scrolling; the scroll code is untested"
        );
    }

    /// The scroll limit lands on a line boundary that leaves the view filled: the last line of
    /// the list ends exactly on the bottom of the area, so nothing is left permanently hidden.
    #[test]
    fn scrolling_moves_in_whole_lines() {
        let area = Rect::new(0.0, 24.0, 480.0, 200.0);
        let mut screen = ControlsScreen {
            lines: Vec::new(),
            heights: Vec::new(),
            total: 0.0,
            scroll: 0.0,
            area,
            overlay: false,
        };
        // 200 is not a whole number of 12-pixel lines, and rows wrap to different heights.
        screen.total = 272.0;
        let view = (area.h / LINE).floor() * LINE;
        let max = screen.max_scroll();
        assert_eq!(view, 192.0);
        assert_eq!(max, 80.0);
        assert_eq!(screen.total - max, view, "the last line stays visible");
        assert_eq!(snap_to_line(13.0, max), 12.0);
        assert_eq!(snap_to_line(-5.0, max), 0.0);
        assert_eq!(snap_to_line(1e6, max), max);
    }
}
