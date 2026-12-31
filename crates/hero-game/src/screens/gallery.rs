//! UI gallery — the frontend's visual test bench.
//!
//! Started with `eiketsuden --gallery` natively or `index.html#gallery` on the web. Only the
//! fonts and UI sounds are loaded (no data pack is needed); portraits, sprites, icons and music
//! are requested from the pack directory as usual, so with a pack present they show the real
//! media and without one they show their fallbacks — both are worth looking at.
//!
//! Pages (Tab / Shift+Tab, PageUp / PageDown, keys 1–5 or tapping a tab):
//!
//! 1. **글꼴** — Galmuri11 12 px and Galmuri9 10 px with Hangul, Hanja and Latin, integer sizes,
//!    the Korean word wrap (←/→ changes the wrap width) and the canvas scale.
//! 2. **창·메뉴** — window styles, highlights, cursors, a scrolling menu with disabled and
//!    adjustable items and tooltips, icons, animated sprites, images and portrait boxes.
//! 3. **대화** — message box pages with typewriter text, name tab and portrait; choice box
//!    (`C`), yes/no confirmation (`Y`), next sample (`N`).
//! 4. **게이지·숫자** — HP/MP/EXP/morale gauges, number and time formatting, toast (`T`) and
//!    banner (`B`).
//! 5. **화면** — opens the real screens (title, settings, credits, error, game over,
//!    the game itself) and exercises the audio manager.
//!
//! `V` switches the canvas between the presentation profiles screens must lay out on
//! ([`CANVAS_SIZES`]: the default and smallest allowed 480×270, 640×480 and the largest allowed,
//! 1280×800), so the widgets and the real screens can be checked without a pack that declares
//! another canvas.
//! Loading the game (화면 → 게임 시작) sets the pack's own canvas again.

use super::backdrop::draw_backdrop;
use super::credits::CreditsScreen;
use super::error::ErrorScreen;
use super::gameover::GameOverScreen;
use super::loading::{LoadingScreen, Target};
use super::settings::SettingsScreen;
use crate::app::{Ctx, Enter, Screen, Transition};
use crate::assets::AssetState;
use crate::audio::{bgm, sfx};
use crate::flow::Flow;
use crate::gfx::{fill_rect, Align, Fit, FontId, TextStyle, DEFAULT_CANVAS};
use crate::platform::unix_now;
use crate::settings::{cycle, TextSpeed};
use crate::ui::bars::{draw_gauge, draw_gauge_labeled, GaugeKind};
use crate::ui::dialog::{ChoiceBox, ChoiceEvent, ConfirmDialog, ConfirmEvent};
use crate::ui::format;
use crate::ui::menu::{Menu, MenuEvent, MenuItem};
use crate::ui::message::{MessageBox, MessageEvent};
use crate::ui::theme;
use crate::ui::toast::Banner;
use crate::ui::tooltip::{draw_tooltip, HoverTimer};
use crate::ui::window::{
    content_rect, draw_arrow_cursor, draw_divider, draw_highlight, draw_icon, draw_image,
    draw_portrait, draw_side_arrow, draw_small_arrow, draw_sprite, draw_window, draw_window_ex,
    inset, WindowStyle,
};
use macroquad::prelude::*;

const TABS: [&str; 5] = ["字体", "窗口与菜单", "对话", "数值与进度条", "画面"];
const TAB_H: f32 = 18.0;
/// Top of the page area below the tab bar.
const TOP: f32 = TAB_H + 5.0;

const PAGE_FONTS: usize = 0;
const PAGE_WIDGETS: usize = 1;
const PAGE_DIALOGUE: usize = 2;
const PAGE_GAUGES: usize = 3;
const PAGE_SCREENS: usize = 4;

const HANGUL: &str = "新英杰传 · 刘备 关羽 张飞 曹操";
const HANJA: &str = "劉備 關羽 張飛 諸葛亮 曹操 · 英傑傳 · 三國志";
const LATIN: &str = "ABC xyz 0123456789 ,.!?%()[]:; 1,200/1,500";

const WRAP_SAMPLE: &str = "黄巾军起，烽火遍地。涿县的一位年轻人放下编织的草席，提起了长剑。文字会在空格处换行，过长的词语会按字拆分。\n手动换行会保留。";
const WRAP_MIN: f32 = 96.0;
const WRAP_MAX: f32 = 440.0;

/// Canvas sizes `V` cycles through: the default (also the smallest a pack may declare), the
/// original's VGA screen and the largest a pack may declare.
pub const CANVAS_SIZES: [Vec2; 3] = [
    DEFAULT_CANVAS,
    Vec2::new(640.0, 480.0),
    Vec2::new(1280.0, 800.0),
];

/// Dialogue samples: speaker, portrait key, text. All text is original to this project.
const DIALOGUE: [(Option<&str>, Option<&str>, &str); 3] = [
    (
        Some("刘备"),
        Some("liu_bei"),
        "贼寇肆虐，官军却坐视不理。若有志同道合之士，我愿与之共举义旗！对话将逐字显示，按确定键或点击翻页，长按可加速。",
    ),
    (
        None,
        None,
        "这是没有人物名和头像的旁白框。长句自动换行，超过三行会转到下一页。",
    ),
    (
        Some("关羽"),
        None,
        "大哥之志，亦是我之志。（仅显示名牌的对白。）",
    ),
];

/// The demo menu of the widgets page: label, detail, enabled, adjustable, tooltip.
const DEMO_ITEMS: [(&str, &str, bool, bool, &str); 12] = [
    ("攻击", "", true, false, "攻击相邻敌军。"),
    (
        "计策",
        "策略 6",
        true,
        false,
        "使用计策。右侧为消耗的策略值。",
    ),
    ("道具", "3 件", true, false, "使用所持道具。"),
    ("待命", "", true, false, "结束本回合行动。"),
    ("撤退", "", false, false, "不可选择，确认时会响起提示音。"),
    ("音量", "", true, true, "按 ←/→ 或 ◀ ▶ 调整数值。"),
    ("文字速度", "", true, true, "调整方法与设置界面相同。"),
    (
        "装备",
        "",
        true,
        false,
        "长列表可用滚轮、拖拽或方向键滚动。",
    ),
    ("属性", "", true, false, "光标超出可视范围时将自动滚动。"),
    ("战况", "", true, false, "下方闪烁的箭头表示还有更多项目。"),
    ("部队列表", "", true, false, "鼠标悬停后显示提示。"),
    ("结束回合", "", true, false, "这是最后一项。"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScreenItem {
    Title,
    Settings,
    Credits,
    Error,
    GameOver,
    StartGame,
    MusicTitle,
    MusicBattle,
    MusicStop,
    Jingle,
    Effect,
    Quit,
}

impl ScreenItem {
    fn label(self) -> &'static str {
        match self {
            ScreenItem::Title => "标题画面",
            ScreenItem::Settings => "设置（浮窗）",
            ScreenItem::Credits => "制作名单",
            ScreenItem::Error => "错误画面",
            ScreenItem::GameOver => "游戏结束",
            ScreenItem::StartGame => "加载数据包并开始游戏",
            ScreenItem::MusicTitle => "背景音乐 · 标题",
            ScreenItem::MusicBattle => "背景音乐 · 战斗（交叉淡化）",
            ScreenItem::MusicStop => "停止音乐（淡出）",
            ScreenItem::Jingle => "音效 · 胜利（单次）",
            ScreenItem::Effect => "音效 · 升级",
            ScreenItem::Quit => "退出游戏",
        }
    }
}

/// Small clickable button with a keyboard shortcut (gallery only).
struct Button {
    rect: Rect,
    label: &'static str,
    key: KeyCode,
}

impl Button {
    const fn new(x: f32, y: f32, w: f32, label: &'static str, key: KeyCode) -> Button {
        Button {
            rect: Rect { x, y, w, h: 18.0 },
            label,
            key,
        }
    }

    /// Pressed this frame (tap or shortcut key). Consumes the input when it fires so widgets
    /// updated later in the frame do not react to the same click.
    fn pressed(&self, ctx: &mut Ctx) -> bool {
        let hit = ctx.input.tapped(self.rect) || ctx.input.key_pressed(self.key);
        if hit {
            ctx.input.consume();
            ctx.sfx(sfx::CONFIRM);
        }
        hit
    }

    fn draw(&self, ctx: &Ctx) {
        draw_window_ex(self.rect, WindowStyle::Panel, 1.0);
        if ctx.input.hovering(self.rect) {
            draw_highlight(inset(self.rect, 3.0), true, ctx.time);
        }
        ctx.gfx.text_aligned(
            self.label,
            self.rect.x,
            self.rect.y + 3.0,
            self.rect.w,
            Align::Center,
            TextStyle::small(theme::TEXT).shadow(theme::TEXT_SHADOW),
        );
    }
}

const DIALOGUE_BUTTONS: [Button; 3] = [
    Button::new(8.0, TOP + 2.0, 92.0, "分支选项 [C]", KeyCode::C),
    Button::new(104.0, TOP + 2.0, 92.0, "是或否 [Y]", KeyCode::Y),
    Button::new(200.0, TOP + 2.0, 92.0, "下个示例 [N]", KeyCode::N),
];
const GAUGE_BUTTONS: [Button; 2] = [
    Button::new(250.0, 196.0, 106.0, "短提示 [T]", KeyCode::T),
    Button::new(362.0, 196.0, 106.0, "横幅 [B]", KeyCode::B),
];

enum Modal {
    None,
    Choice(ChoiceBox),
    Confirm(ConfirmDialog),
}

pub struct GalleryScreen {
    page: usize,
    // Fonts page.
    wrap_width: f32,
    wrapped: Vec<String>,
    // Widgets page.
    demo_menu: Menu,
    volume: u8,
    text_speed: TextSpeed,
    hover: HoverTimer,
    // Dialogue page.
    sample: usize,
    message: Option<MessageBox>,
    modal: Modal,
    result: String,
    // Gauges page.
    banner: Option<Banner>,
    toasts_shown: u32,
    // Screens page.
    screen_items: Vec<ScreenItem>,
    screens_menu: Menu,
}

impl GalleryScreen {
    pub fn new() -> GalleryScreen {
        let mut screen_items = vec![
            ScreenItem::Title,
            ScreenItem::Settings,
            ScreenItem::Credits,
            ScreenItem::Error,
            ScreenItem::GameOver,
            ScreenItem::StartGame,
            ScreenItem::MusicTitle,
            ScreenItem::MusicBattle,
            ScreenItem::MusicStop,
            ScreenItem::Jingle,
            ScreenItem::Effect,
        ];
        if crate::platform::can_quit() {
            screen_items.push(ScreenItem::Quit);
        }
        let screens_menu = Menu::new(
            screen_items
                .iter()
                .map(|s| MenuItem::new(s.label()))
                .collect(),
        )
        .at(8.0, TOP + 2.0, 212.0)
        .rows(14)
        .cancellable(false);
        GalleryScreen {
            page: PAGE_FONTS,
            wrap_width: 300.0,
            wrapped: Vec::new(),
            demo_menu: Menu::new(Vec::new()),
            volume: 70,
            text_speed: TextSpeed::Normal,
            hover: HoverTimer::default(),
            sample: 0,
            message: None,
            modal: Modal::None,
            result: "—".into(),
            banner: None,
            toasts_shown: 0,
            screen_items,
            screens_menu,
        }
    }

    /// Tab `i` of the bar across the top of a `canvas_w` wide canvas.
    fn tab_rect(canvas_w: f32, i: usize) -> Rect {
        let w = canvas_w / TABS.len() as f32;
        Rect::new((i as f32 * w).round(), 0.0, w.round(), TAB_H)
    }

    /// Widest wrap width the fonts page allows on the current canvas.
    fn wrap_max(ctx: &Ctx) -> f32 {
        WRAP_MAX.min(ctx.gfx.size().x - 40.0).max(WRAP_MIN)
    }

    /// `V`: switch to the next canvas size of [`CANVAS_SIZES`] and lay the pages out again.
    fn cycle_canvas(&mut self, ctx: &mut Ctx) {
        let current = ctx.gfx.size();
        let i = CANVAS_SIZES.iter().position(|s| *s == current);
        let next = CANVAS_SIZES[i.map_or(0, |i| (i + 1) % CANVAS_SIZES.len())];
        ctx.gfx.canvas.set_size(next);
        self.wrap_width = self.wrap_width.min(Self::wrap_max(ctx));
        self.rewrap(ctx);
        self.modal = Modal::None;
        self.start_sample(ctx);
        ctx.input.consume();
        ctx.sfx(sfx::CURSOR);
        ctx.toast(format!("画布 {}×{}", next.x, next.y));
    }

    fn rewrap(&mut self, ctx: &Ctx) {
        self.wrapped = ctx.gfx.wrap(WRAP_SAMPLE, FontId::Main, 1, self.wrap_width);
    }

    fn demo_items(&self) -> Vec<MenuItem> {
        DEMO_ITEMS
            .iter()
            .enumerate()
            .map(|(i, (label, detail, enabled, adjustable, _))| {
                let mut item = MenuItem::new(*label).enabled(*enabled);
                let detail = match i {
                    5 => format::percent(self.volume),
                    6 => self.text_speed.label().to_string(),
                    _ => detail.to_string(),
                };
                if !detail.is_empty() {
                    item = item.detail(detail);
                }
                if *adjustable {
                    item = item.adjustable();
                }
                item
            })
            .collect()
    }

    fn start_sample(&mut self, ctx: &Ctx) {
        let (speaker, portrait, text) = DIALOGUE[self.sample % DIALOGUE.len()];
        self.message = Some(MessageBox::new(&ctx.gfx, speaker, portrait, text));
    }

    /// Tab switching: returns `true` when the page changed.
    fn switch_page(&mut self, ctx: &mut Ctx) -> bool {
        let input = &ctx.input;
        let n = TABS.len();
        let mut target = None;
        let shift = input.key_down(KeyCode::LeftShift) || input.key_down(KeyCode::RightShift);
        if input.key_pressed(KeyCode::Tab) {
            target = Some(if shift {
                (self.page + n - 1) % n
            } else {
                (self.page + 1) % n
            });
        } else if input.key_pressed(KeyCode::PageDown) {
            target = Some((self.page + 1) % n);
        } else if input.key_pressed(KeyCode::PageUp) {
            target = Some((self.page + n - 1) % n);
        }
        let digits = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
        ];
        for (i, key) in digits.iter().enumerate().take(n) {
            if input.key_pressed(*key) {
                target = Some(i);
            }
        }
        if let Some(p) = input.tap() {
            let canvas_w = ctx.gfx.size().x;
            if let Some(i) = (0..n).find(|&i| Self::tab_rect(canvas_w, i).contains(p)) {
                target = Some(i);
            }
        }
        match target {
            Some(t) if t != self.page => {
                self.page = t;
                self.modal = Modal::None;
                ctx.input.consume();
                ctx.sfx(sfx::CURSOR);
                true
            }
            Some(_) => {
                ctx.input.consume();
                false
            }
            None => false,
        }
    }

    fn update_fonts(&mut self, ctx: &mut Ctx) {
        let delta = match ctx.input.nav() {
            Some(crate::input::Dir::Left) => -8.0,
            Some(crate::input::Dir::Right) => 8.0,
            _ => 0.0,
        };
        if delta != 0.0 {
            self.wrap_width = (self.wrap_width + delta).clamp(WRAP_MIN, Self::wrap_max(ctx));
            self.rewrap(ctx);
            ctx.sfx(sfx::CURSOR);
        }
    }

    fn update_widgets(&mut self, ctx: &mut Ctx) {
        match self.demo_menu.update(ctx) {
            MenuEvent::Selected(i) => ctx.toast(format!("已选“{}”", DEMO_ITEMS[i].0)),
            MenuEvent::Adjust(5, d) => {
                self.volume = (i32::from(self.volume) + d * 10).clamp(0, 100) as u8;
                let items = self.demo_items();
                self.demo_menu.set_items(items);
            }
            MenuEvent::Adjust(_, d) => {
                self.text_speed = cycle(&TextSpeed::ALL, self.text_speed, d);
                let items = self.demo_items();
                self.demo_menu.set_items(items);
            }
            MenuEvent::Cancelled => ctx.toast("取消（X / Esc / 右键）"),
            MenuEvent::Moved(_) | MenuEvent::None => {}
        }
        let hovered = ctx
            .input
            .pointer()
            .and_then(|p| self.demo_menu.row_at(p))
            .map(|i| i as u64);
        self.hover.update(hovered, ctx.dt);
    }

    fn update_dialogue(&mut self, ctx: &mut Ctx) {
        match &mut self.modal {
            Modal::Choice(choice) => {
                match choice.update(ctx) {
                    ChoiceEvent::Chosen(i) => {
                        self.result = format!("第 {} 项", i + 1);
                        self.modal = Modal::None;
                    }
                    ChoiceEvent::Cancelled => {
                        self.result = "已取消选择".into();
                        self.modal = Modal::None;
                    }
                    ChoiceEvent::None => {}
                }
                return;
            }
            Modal::Confirm(dialog) => {
                match dialog.update(ctx) {
                    ConfirmEvent::Yes => {
                        self.result = "是".into();
                        self.modal = Modal::None;
                    }
                    ConfirmEvent::No => {
                        self.result = "否".into();
                        self.modal = Modal::None;
                    }
                    ConfirmEvent::None => {}
                }
                return;
            }
            Modal::None => {}
        }
        if DIALOGUE_BUTTONS[0].pressed(ctx) {
            let bottom = MessageBox::box_rect(ctx.gfx.size(), true).y - 22.0;
            let choice = ChoiceBox::new(
                &ctx.gfx,
                Some("前往何处？"),
                &["向北方关隘进军", "在村中招兵", "暂且歇息"],
                Some(2),
            )
            .with_bottom(bottom);
            self.modal = Modal::Choice(choice);
            return;
        }
        if DIALOGUE_BUTTONS[1].pressed(ctx) {
            self.modal = Modal::Confirm(ConfirmDialog::new(&ctx.gfx, "确定要出战吗？"));
            return;
        }
        if DIALOGUE_BUTTONS[2].pressed(ctx) {
            self.sample += 1;
            self.start_sample(ctx);
            return;
        }
        if let Some(message) = self.message.as_mut() {
            if message.update(ctx) == MessageEvent::Finished {
                self.sample += 1;
                self.start_sample(ctx);
            }
        }
    }

    fn update_gauges(&mut self, ctx: &mut Ctx) {
        if let Some(banner) = self.banner.as_mut() {
            if banner.update(ctx.dt) {
                self.banner = None;
            } else if ctx.input.confirm() {
                banner.dismiss();
                ctx.input.consume();
            }
        }
        if GAUGE_BUTTONS[0].pressed(ctx) {
            self.toasts_shown += 1;
            ctx.toast(format!(
                "提示 {}　通知会短暂显示在所有界面上方。",
                self.toasts_shown
            ));
        }
        if GAUGE_BUTTONS[1].pressed(ctx) {
            self.banner = Some(Banner::new("第一章", Some("涿县义兵"), 2.6));
        }
    }

    fn update_screens(&mut self, ctx: &mut Ctx) -> Transition {
        let MenuEvent::Selected(i) = self.screens_menu.update(ctx) else {
            return Transition::None;
        };
        match self.screen_items[i] {
            ScreenItem::Title => Transition::Flow(Flow::Title),
            ScreenItem::Settings => Transition::push(SettingsScreen::new()),
            ScreenItem::Credits => Transition::push(CreditsScreen::new()),
            ScreenItem::Error => Transition::push(ErrorScreen::recoverable(
                "错误界面示例",
                vec![
                    "错误界面由标题、详情（可换行和滚动）及菜单组成。".into(),
                    "technical detail: example error text for bug reports".into(),
                ],
            )),
            ScreenItem::GameOver => Transition::push(GameOverScreen::new()),
            ScreenItem::StartGame => Transition::replace(LoadingScreen::new(Target::Game)),
            ScreenItem::MusicTitle => {
                ctx.audio.play_bgm(bgm::TITLE);
                Transition::None
            }
            ScreenItem::MusicBattle => {
                ctx.audio.play_bgm(bgm::BATTLE);
                Transition::None
            }
            ScreenItem::MusicStop => {
                ctx.audio.stop_bgm();
                Transition::None
            }
            ScreenItem::Jingle => {
                ctx.audio.play_jingle(bgm::VICTORY);
                Transition::None
            }
            ScreenItem::Effect => {
                ctx.sfx(sfx::LEVELUP);
                Transition::None
            }
            ScreenItem::Quit => Transition::Quit,
        }
    }

    // ----- drawing ---------------------------------------------------------------------------

    fn draw_tabs(&self, ctx: &Ctx) {
        let canvas_w = ctx.gfx.size().x;
        fill_rect(
            Rect::new(0.0, 0.0, canvas_w, TAB_H + 1.0),
            theme::BORDER_OUTER,
        );
        for (i, label) in TABS.iter().enumerate() {
            let r = Self::tab_rect(canvas_w, i);
            let active = i == self.page;
            let style = if active {
                WindowStyle::Normal
            } else {
                WindowStyle::Panel
            };
            draw_window_ex(r, style, 1.0);
            let color = if active {
                theme::TEXT_ACCENT
            } else if ctx.input.hovering(r) {
                theme::TEXT
            } else {
                theme::TEXT_DIM
            };
            ctx.gfx.text_aligned(
                &format!("{} {label}", i + 1),
                r.x,
                r.y + 1.0,
                r.w,
                Align::Center,
                TextStyle::main(color).shadow(theme::TEXT_SHADOW),
            );
        }
    }

    fn draw_fonts(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        let label = TextStyle::small(theme::TEXT_DIM);
        let main = TextStyle::main(theme::TEXT).shadow(theme::TEXT_SHADOW);
        let small = TextStyle::small(theme::TEXT).shadow(theme::TEXT_SHADOW);
        let canvas = gfx.size();

        let r = Rect::new(8.0, TOP, canvas.x - 16.0, 146.0);
        draw_window(r);
        let x = r.x + 10.0;
        let mut y = r.y + 6.0;
        gfx.text("正文字体 · 12 像素（正文与对白）", x, y, label);
        y += 12.0;
        for line in [HANGUL, HANJA, LATIN] {
            gfx.text(line, x, y, main);
            y += 16.0;
        }
        y += 2.0;
        gfx.text("小号字体 · 10 像素（数字与说明）", x, y, label);
        y += 12.0;
        for line in [HANGUL, HANJA, LATIN] {
            gfx.text(line, x, y, small);
            y += 12.0;
        }
        // Size ×2 sample, right-aligned beside the (shorter) Galmuri9 lines.
        let big = TextStyle::main(theme::TEXT_ACCENT)
            .size(2)
            .shadow(theme::TEXT_SHADOW);
        gfx.text_aligned(
            "三国志英杰传",
            r.x,
            r.y + 82.0,
            r.w - 12.0,
            Align::Right,
            big,
        );
        gfx.text_aligned(
            "Galmuri11 ×2 (24px)",
            r.x,
            r.y + 116.0,
            r.w - 12.0,
            Align::Right,
            TextStyle::small(theme::TEXT_DIM),
        );

        // Word wrap demo with a guide at the wrap width.
        let w = Rect::new(
            8.0,
            r.bottom() + 5.0,
            canvas.x - 16.0,
            canvas.y - r.bottom() - 26.0,
        );
        draw_window_ex(w, WindowStyle::Panel, 1.0);
        let c = content_rect(w);
        gfx.text(
            &format!("自动换行 · 宽 {} 像素（←/→ 调整）", self.wrap_width),
            c.x + 2.0,
            c.y - 2.0,
            label,
        );
        let tx = c.x + 2.0;
        let guide_x = tx + self.wrap_width;
        fill_rect(
            Rect::new(guide_x, c.y + 10.0, 1.0, c.h - 10.0),
            theme::TEXT_BAD.with_alpha(0.6),
        );
        let max_lines = ((c.h - 10.0) / 16.0) as usize;
        let shown = &self.wrapped[..self.wrapped.len().min(max_lines)];
        gfx.text_lines(shown, tx, c.y + 10.0, main);
        if self.wrapped.len() > max_lines {
            draw_small_arrow(w.right() - 10.0, w.bottom() - 7.0, true, theme::TEXT_ACCENT);
        }

        // Status line: canvas, scale and font state.
        let status = if gfx.fonts.missing().is_empty() {
            format!(
                "画布 {}×{}（V 切换） 缩放 {} 窗口 {}×{} 渲染 {}×{} 字体正常",
                canvas.x,
                canvas.y,
                gfx.scale(),
                screen_width(),
                screen_height(),
                canvas.x * gfx.scale() as f32,
                canvas.y * gfx.scale() as f32
            )
        } else {
            format!("字体缺失，使用备用字体 {}", gfx.fonts.missing().join(", "))
        };
        let color = if gfx.fonts.missing().is_empty() {
            theme::TEXT_DIM
        } else {
            theme::TEXT_BAD
        };
        gfx.text(&status, 10.0, canvas.y - 15.0, TextStyle::small(color));
    }

    fn draw_widgets(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        let label = TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW);
        let main = TextStyle::main(theme::TEXT).shadow(theme::TEXT_SHADOW);
        let canvas = gfx.size();

        // Left column: window styles, highlight, cursors, divider.
        let a = Rect::new(8.0, TOP, 144.0, 44.0);
        draw_window(a);
        gfx.text("默认窗口", a.x + 10.0, a.y + 6.0, main);
        gfx.text("WindowStyle::Normal", a.x + 10.0, a.y + 24.0, label);
        let b = Rect::new(8.0, a.bottom() + 6.0, 144.0, 44.0);
        draw_window_ex(b, WindowStyle::Panel, 1.0);
        gfx.text("面板", b.x + 10.0, b.y + 6.0, main);
        gfx.text("WindowStyle::Panel", b.x + 10.0, b.y + 24.0, label);
        let c = Rect::new(8.0, b.bottom() + 6.0, 144.0, 60.0);
        draw_window(c);
        let row1 = Rect::new(c.x + 5.0, c.y + 6.0, c.w - 10.0, 16.0);
        draw_highlight(row1, true, ctx.time);
        draw_arrow_cursor(row1.x + 8.0, row1.y + 8.0, ctx.time);
        gfx.text("可选", row1.x + 12.0, row1.y, main);
        let row2 = Rect::new(c.x + 5.0, row1.bottom() + 2.0, c.w - 10.0, 16.0);
        draw_highlight(row2, false, ctx.time);
        gfx.text("不可选", row2.x + 12.0, row2.y, main);
        draw_divider(c.x + 6.0, row2.bottom() + 4.0, c.w - 12.0);
        let ay = row2.bottom() + 12.0;
        draw_side_arrow(c.x + 14.0, ay, false, theme::CURSOR_ARROW);
        draw_side_arrow(c.x + 24.0, ay, true, theme::CURSOR_ARROW);
        draw_small_arrow(c.x + 38.0, ay, false, theme::TEXT_ACCENT);
        draw_small_arrow(c.x + 48.0, ay, true, theme::TEXT_ACCENT);
        let d = Rect::new(8.0, c.bottom() + 6.0, 144.0, canvas.y - c.bottom() - 14.0);
        draw_window_ex(d, WindowStyle::Panel, 1.0);
        gfx.text("16×16 图标", d.x + 8.0, d.y + 5.0, label);
        for (i, key) in ["gold", "hp", "mp", "atk", "def", "move", "exp"]
            .iter()
            .enumerate()
        {
            draw_icon(ctx, key, vec2(d.x + 8.0 + i as f32 * 18.0, d.y + 20.0));
        }

        // Middle: the demo menu.
        self.demo_menu.draw(ctx);
        let m = self.demo_menu.rect();
        gfx.text(
            "滚轮、拖拽、方向键移动，点击选择",
            m.x + 2.0,
            m.bottom() + 4.0,
            label,
        );

        // Right column: sprites, image, portraits.
        let right = canvas.x - 162.0;
        let s = Rect::new(right, TOP, 154.0, 50.0);
        draw_window_ex(s, WindowStyle::Panel, 1.0);
        gfx.text("部队行走动画", s.x + 8.0, s.y + 5.0, label);
        let walk = ((ctx.time * 4.0) as u32) % 4;
        for (i, key) in [
            "units/short_infantry_player",
            "units/archer_ally",
            "units/light_cavalry_enemy",
            "units/sorcerer_player",
        ]
        .iter()
        .enumerate()
        {
            let facing = (i as u32) % 4;
            // The frame size of the pack's sheets (24×24 in the base pack), cut and shrunk as the
            // camp does (frames taller than 32 pixels by a whole factor), so they fit the slots.
            let pos = vec2(s.x + 12.0 + i as f32 * 34.0, s.y + 24.0);
            let texture = ctx.media.texture(key);
            let frame = texture.as_ref().map_or(vec2(16.0, 16.0), |t| {
                crate::ui::art::unit_frame_size(t.width(), t.height())
            });
            let divisor = crate::ui::art::unit_icon_divisor(frame.y);
            match texture {
                Some(t) if divisor > 1.0 => draw_texture_ex(
                    &t,
                    pos.x,
                    pos.y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some((frame / divisor).round()),
                        source: Some(Rect::new(
                            facing as f32 * frame.x,
                            walk as f32 * frame.y,
                            frame.x,
                            frame.y,
                        )),
                        ..Default::default()
                    },
                ),
                _ => draw_sprite(ctx, key, frame, (facing, walk), pos, false),
            }
        }
        let img = Rect::new(right, s.bottom() + 6.0, 154.0, 64.0);
        draw_window_ex(img, WindowStyle::Panel, 1.0);
        draw_image(ctx, "bg/palace", inset(img, 4.0), Fit::Cover);
        gfx.text("bg/palace (Cover)", img.x + 6.0, img.bottom() - 16.0, label);
        let p1 = Rect::new(right, img.bottom() + 6.0, 64.0, 80.0);
        draw_portrait(ctx, Some("liu_bei"), p1);
        let p2 = Rect::new(p1.right() + 8.0, p1.y, 64.0, 80.0);
        draw_portrait(ctx, None, p2);
        gfx.text("头像 64×80，缺失时显示剪影", p1.x, p1.bottom() + 1.0, label);

        // Tooltip for the hovered menu row.
        if self.hover.visible() {
            if let (Some(id), Some(p)) = (self.hover.target(), ctx.input.pointer()) {
                if let Some(item) = DEMO_ITEMS.get(id as usize) {
                    draw_tooltip(gfx, item.4, p);
                }
            }
        }
    }

    fn draw_dialogue(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        match ctx.media.texture_state("bg/palace") {
            AssetState::Ready => draw_image(ctx, "bg/palace", gfx.screen(), Fit::Cover),
            _ => draw_backdrop(gfx.size(), ctx.time),
        }
        for b in &DIALOGUE_BUTTONS {
            b.draw(ctx);
        }
        gfx.text(
            &format!("结果　{}", self.result),
            300.0,
            TOP + 4.0,
            TextStyle::main(theme::TEXT_ACCENT).shadow(theme::TEXT_SHADOW),
        );
        if let Some(message) = &self.message {
            message.draw(ctx);
        }
        match &self.modal {
            Modal::None => {}
            Modal::Choice(choice) => choice.draw(ctx),
            Modal::Confirm(dialog) => {
                fill_rect(gfx.screen(), Color::new(0.0, 0.0, 0.0, 0.35));
                dialog.draw(ctx);
            }
        }
    }

    fn draw_gauges(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        let label = TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW);
        let main = TextStyle::main(theme::TEXT).shadow(theme::TEXT_SHADOW);

        let g = Rect::new(8.0, TOP, 234.0, gfx.size().y - TOP - 8.0);
        draw_window(g);
        let x = g.x + 10.0;
        let w = g.w - 20.0;
        let mut y = g.y + 6.0;
        let wave = ((ctx.time * 0.8).sin() as f32 + 1.0) / 2.0;
        let rows: [(&str, i64, i64, GaugeKind); 8] = [
            ("兵力", 1500, 1500, GaugeKind::Hp),
            ("兵力 (60%)", 900, 1500, GaugeKind::Hp),
            ("兵力 (40%)", 600, 1500, GaugeKind::Hp),
            ("兵力 (10%)", 150, 1500, GaugeKind::Hp),
            (
                "兵力（变化）",
                (wave * 1500.0).round() as i64,
                1500,
                GaugeKind::Hp,
            ),
            ("策略值", 18, 30, GaugeKind::Mp),
            ("经验值", 72, 100, GaugeKind::Exp),
            ("士气", 80, 100, GaugeKind::Morale),
        ];
        for (name, value, max, kind) in rows {
            draw_gauge_labeled(gfx, vec2(x, y), w, name, value, max, kind);
            y += 23.0;
        }
        gfx.text("进度条", x, y, label);
        y += 13.0;
        for (i, kind) in [
            GaugeKind::Hp,
            GaugeKind::Mp,
            GaugeKind::Exp,
            GaugeKind::Custom(theme::TEXT_ACCENT),
        ]
        .into_iter()
        .enumerate()
        {
            let bw = (w - 18.0) / 4.0;
            draw_gauge(
                Rect::new(x + i as f32 * (bw + 6.0), y, bw, 8.0),
                wave * 100.0,
                100.0,
                kind,
            );
        }

        // Number and time formatting.
        let n = Rect::new(250.0, TOP, 222.0, 166.0);
        draw_window(n);
        let now = unix_now();
        let rows: [(&str, String); 9] = [
            ("thousands", format::thousands(1_234_567)),
            ("负数", format::thousands(-45_000)),
            ("ratio", format::ratio(1200, 1500)),
            ("percent", format::percent(80)),
            ("play_time", format::play_time(3 * 3600 + 25 * 60 + 7)),
            (
                "5 分钟前",
                format::relative_time(now.saturating_sub(300), now),
            ),
            (
                "3 小时前",
                format::relative_time(now.saturating_sub(3 * 3600), now),
            ),
            (
                "40 天前",
                format::relative_time(now.saturating_sub(40 * 86_400), now),
            ),
            ("今天（协调世界时）", format::date_utc(now)),
        ];
        let mut y = n.y + 6.0;
        for (name, value) in rows {
            gfx.text(name, n.x + 10.0, y + 2.0, label);
            gfx.text_aligned(&value, n.x, y, n.w - 10.0, Align::Right, main);
            y += 17.0;
        }

        for b in &GAUGE_BUTTONS {
            b.draw(ctx);
        }
        gfx.text("应用绘制提示，当前界面绘制横幅。", 250.0, 218.0, label);
        if let Some(banner) = &self.banner {
            banner.draw(gfx);
        }
    }

    fn draw_screens(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        draw_backdrop(gfx.size(), ctx.time);
        self.screens_menu.draw(ctx);
        let info = Rect::new(gfx.size().x - 250.0, TOP, 242.0, 150.0);
        draw_window(info);
        let label = TextStyle::small(theme::TEXT_DIM);
        let main = TextStyle::main(theme::TEXT).shadow(theme::TEXT_SHADOW);
        let lines = [
            "直接打开游戏界面。",
            "在设置、制作名单和游戏结束",
            "画面按 X 或 Esc 返回。前往标题后",
            "无法返回界面预览。",
        ];
        gfx.text_lines(&lines, info.x + 10.0, info.y + 6.0, main);
        let mut y = info.y + 6.0 + 16.0 * lines.len() as f32 + 6.0;
        draw_divider(info.x + 8.0, y, info.w - 16.0);
        y += 6.0;
        let music = match ctx.audio.bgm() {
            Some(key) => {
                let state = match ctx.media.sound_state(&format!("bgm/{key}")) {
                    AssetState::Ready => "播放中",
                    AssetState::Loading => "正在加载",
                    AssetState::Missing => "缺少文件",
                };
                format!("背景音乐　{key}（{state}）")
            }
            None => "无背景音乐".into(),
        };
        gfx.text(&music, info.x + 10.0, y, main);
        y += 16.0;
        let unlock = if ctx.audio.unlocked() {
            "音频可用"
        } else {
            "音频锁定，首次操作后播放（网页）"
        };
        gfx.text(unlock, info.x + 10.0, y, label);
        y += 13.0;
        gfx.text(
            &format!("数据　{}", ctx.data_root.display()),
            info.x + 10.0,
            y,
            label,
        );
    }
}

impl Default for GalleryScreen {
    fn default() -> Self {
        GalleryScreen::new()
    }
}

impl Screen for GalleryScreen {
    fn name(&self) -> &'static str {
        "gallery"
    }

    fn on_enter(&mut self, ctx: &mut Ctx, how: Enter) {
        if how == Enter::Fresh {
            self.rewrap(ctx);
            let items = self.demo_items();
            self.demo_menu = Menu::new(items).at(160.0, TOP, 150.0).rows(9);
            self.demo_menu.tag_width = 0.0;
            self.start_sample(ctx);
        }
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        if self.switch_page(ctx) {
            return Transition::None;
        }
        if ctx.input.key_pressed(KeyCode::V) {
            self.cycle_canvas(ctx);
            return Transition::None;
        }
        match self.page {
            PAGE_FONTS => self.update_fonts(ctx),
            PAGE_WIDGETS => self.update_widgets(ctx),
            PAGE_DIALOGUE => self.update_dialogue(ctx),
            PAGE_GAUGES => self.update_gauges(ctx),
            PAGE_SCREENS => return self.update_screens(ctx),
            _ => {}
        }
        Transition::None
    }

    fn draw(&self, ctx: &Ctx) {
        fill_rect(ctx.gfx.screen(), theme::BACKGROUND);
        match self.page {
            PAGE_FONTS => self.draw_fonts(ctx),
            PAGE_WIDGETS => self.draw_widgets(ctx),
            PAGE_DIALOGUE => self.draw_dialogue(ctx),
            PAGE_GAUGES => self.draw_gauges(ctx),
            PAGE_SCREENS => self.draw_screens(ctx),
            _ => {}
        }
        self.draw_tabs(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_tile_the_top_edge() {
        for canvas in CANVAS_SIZES {
            let tab = |i| GalleryScreen::tab_rect(canvas.x, i);
            assert_eq!(tab(0).x, 0.0);
            assert_eq!(tab(TABS.len() - 1).right(), canvas.x);
            for i in 1..TABS.len() {
                assert_eq!(tab(i - 1).right(), tab(i).x);
            }
        }
    }

    #[test]
    fn demo_menu_items_reflect_values() {
        let mut g = GalleryScreen::new();
        g.volume = 30;
        g.text_speed = TextSpeed::Fast;
        let items = g.demo_items();
        assert_eq!(items.len(), DEMO_ITEMS.len());
        assert_eq!(items[5].detail.as_deref(), Some("30%"));
        assert_eq!(items[6].detail.as_deref(), Some("快速"));
        assert!(!items[4].enabled);
        assert!(items[5].adjustable && items[6].adjustable);
    }
}
