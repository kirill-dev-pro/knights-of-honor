//! Раскладки окон интерфейса из `Defs/Screens/**/*.in2` (абсолютные прямоугольники на экране 1024×768).
//!
//! `[window]` — корень: `wndrectwh = x,y,w,h` на экране (x или y = −1 — по центру экрана).
//! Дочерние секции вложены, их `wndrectwh` — относительно родителя (−1 — по центру родителя);
//! вариант `wndrect = x0,y0,x1,y1` (включительно) тоже встречается. Дерево расплющивается в список
//! контролов с прямоугольниками **относительно левого верхнего угла окна**.
//! Графику окна ремейк берёт готовой (`web/assets/ui/windows/*.png`, собирает `prepare_assets.py`
//! тем же компоновщиком, что `art/screens/`), а отсюда — геометрию кнопок, ссылки на строки и шрифты.

use super::defs::{DefNode, parse_ints};

pub const SCREEN_W: i32 = 1024;
pub const SCREEN_H: i32 = 768;

/// Прямоугольник в пикселях виртуального экрана, y вниз.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl IRect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x as f32
            && py >= self.y as f32
            && px < (self.x + self.w) as f32
            && py < (self.y + self.h) as f32
    }
    pub fn offset(&self, dx: i32, dy: i32) -> IRect {
        IRect::new(self.x + dx, self.y + dy, self.w, self.h)
    }
}

/// Контрол окна (кнопка, подпись, вложенное окно-страница…).
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// Имя секции (`close`, `title`, `dynasty`).
    pub name: String,
    pub class: String,
    /// Прямоугольник относительно левого верхнего угла окна.
    pub rect: IRect,
    pub id: Option<i32>,
    /// Ссылка на строку `таблица;ключ`.
    pub text: Option<String>,
    /// Ссылка на строку подсказки (`tt_text`).
    pub tooltip: Option<String>,
    /// Логическое имя шрифта (`Fonts/fonts.in2`): своё или унаследованное от родителя.
    pub font: Option<String>,
    pub text_color: Option<[u8; 4]>,
    pub shadow_color: Option<[u8; 4]>,
    pub shadow_offset: Option<[i32; 2]>,
    /// Флаги `style` строкой (`WL_TRANSPARENT|BL_NOAUTOBACK`) или числом.
    pub style: String,
    /// Скрыт сам или кто-то из предков (`WL_HIDDEN`): вкладки, всплывающие подменю.
    pub hidden: bool,
    pub image: Option<String>,
    /// Сетка кадров `image` (столбцы, строки): состояния кнопки N/R/S…
    pub image_grid: (u32, u32),
    /// Глубина вложенности (1 — прямой потомок окна).
    pub depth: usize,
}

/// Окно: геометрия на экране и расплющенный список контролов.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowLayout {
    pub class: String,
    /// Прямоугольник окна на экране 1024×768 (центрирование уже применено).
    pub rect: IRect,
    pub font: Option<String>,
    pub style: String,
    pub controls: Vec<Control>,
}

fn node_rect(node: &DefNode, parent_w: i32, parent_h: i32) -> Option<IRect> {
    let (mut x, mut y, w, h) = if let Some(v) = node.ints("wndrectwh").filter(|v| v.len() >= 4) {
        (v[0], v[1], v[2], v[3])
    } else {
        let v = node.ints("wndrect").filter(|v| v.len() >= 4)?;
        (v[0], v[1], v[2] - v[0] + 1, v[3] - v[1] + 1)
    };
    if x == -1 {
        x = (parent_w - w) / 2;
    }
    if y == -1 {
        y = (parent_h - h) / 2;
    }
    Some(IRect::new(x, y, w, h))
}

fn color(node: &DefNode, key: &str) -> Option<[u8; 4]> {
    let v = node.ints(key)?;
    (v.len() >= 3).then(|| {
        [
            v[0].clamp(0, 255) as u8,
            v[1].clamp(0, 255) as u8,
            v[2].clamp(0, 255) as u8,
            v.get(3).copied().unwrap_or(255).clamp(0, 255) as u8,
        ]
    })
}

fn is_hidden(style: &str) -> bool {
    // Числовые стили (16, 144, 4…) пока не расшифрованы — скрытым считаем только явный WL_HIDDEN.
    style.to_ascii_uppercase().contains("WL_HIDDEN")
}

impl WindowLayout {
    pub fn parse(text: &str) -> Option<WindowLayout> {
        let root = DefNode::parse(text);
        let win = root.child("window").or_else(|| root.children.first())?;
        let rect =
            node_rect(win, SCREEN_W, SCREEN_H).unwrap_or(IRect::new(0, 0, SCREEN_W, SCREEN_H));
        let mut layout = WindowLayout {
            class: win.get("class").unwrap_or_default().to_owned(),
            rect,
            font: win.get("font").map(str::to_owned),
            style: win.get("style").unwrap_or_default().to_owned(),
            controls: Vec::new(),
        };
        let font = layout.font.clone();
        collect(
            win,
            IRect::new(0, 0, rect.w, rect.h),
            font,
            false,
            1,
            &mut layout.controls,
        );
        Some(layout)
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<WindowLayout> {
        Self::parse(&super::defs::decode_text(bytes))
    }

    /// Контрол с таким именем (без учёта регистра); при совпадении имён — самый верхний по вложенности
    /// (в `kingdom_info.in2` есть и `[title]` окна, и `[title]` внутри страницы налогов).
    pub fn control(&self, name: &str) -> Option<&Control> {
        self.controls
            .iter()
            .filter(|c| c.name.eq_ignore_ascii_case(name))
            .min_by_key(|c| c.depth)
    }

    /// Кнопка закрытия: контрол `close` верхнего уровня (так она названа во всех окнах игры).
    pub fn close_button(&self) -> Option<&Control> {
        self.controls
            .iter()
            .find(|c| c.depth == 1 && c.name.eq_ignore_ascii_case("close"))
    }

    /// Видимые подписи: контролы со ссылкой на строку, не скрытые.
    pub fn labels(&self) -> impl Iterator<Item = &Control> {
        self.controls
            .iter()
            .filter(|c| !c.hidden && c.text.is_some())
    }
}

fn collect(
    node: &DefNode,
    parent: IRect,
    font: Option<String>,
    hidden: bool,
    depth: usize,
    out: &mut Vec<Control>,
) {
    for ch in &node.children {
        let rect = node_rect(ch, parent.w, parent.h)
            .unwrap_or(IRect::new(0, 0, parent.w, parent.h))
            .offset(parent.x, parent.y);
        let style = ch.get("style").unwrap_or_default().to_owned();
        let hidden = hidden || is_hidden(&style);
        let font = ch.get("font").map(str::to_owned).or_else(|| font.clone());
        let grid = ch
            .get("imagesize")
            .map(parse_ints)
            .filter(|v| v.len() >= 2)
            .map(|v| (v[0].max(1) as u32, v[1].max(1) as u32))
            .unwrap_or((1, 1));
        out.push(Control {
            name: ch.name.clone(),
            class: ch.get("class").unwrap_or_default().to_owned(),
            rect,
            id: ch.ints("id").and_then(|v| v.first().copied()),
            text: ch
                .get("text")
                .filter(|t| t.contains(';'))
                .map(str::to_owned),
            tooltip: ch
                .get("tt_text")
                .filter(|t| t.contains(';'))
                .map(str::to_owned),
            font: font.clone(),
            text_color: color(ch, "textcolor"),
            shadow_color: color(ch, "shadowcolor"),
            shadow_offset: ch
                .ints("shadowoffset")
                .filter(|v| v.len() >= 2)
                .map(|v| [v[0], v[1]]),
            style,
            hidden,
            image: ch.get("image").map(str::to_owned),
            image_grid: grid,
            depth,
        });
        collect(ch, rect, font, hidden, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centred_window_and_relative_children() {
        let txt = "[window]\nclass = CMiniHelpWnd\nwndrectwh = -1,-1,380,300\nfont = toolbar\n\
                   [title]\nwndrectwh = -1,6,350,30\ntext = kingdominfodlg;title\nfont = old_eng_14\n\
                   textcolor = 0,0,0,255\n[/title]\n\
                   [page]\nwndrectwh = 10,40,100,100\nstyle = WL_TRANSPARENT|WL_HIDDEN\n\
                   [ok]\nwndrect = 5,5,24,14\ntext = menu_dlg;me_back\n[/ok]\n[/page]\n\
                   [close]\nwndrectwh = 340,260,29,29\nid = 103\n[/close]\n[/window]\n";
        let w = WindowLayout::parse(txt).unwrap();
        assert_eq!(w.rect, IRect::new(322, 234, 380, 300));
        let title = w.control("title").unwrap();
        assert_eq!(title.rect, IRect::new(15, 6, 350, 30));
        assert_eq!(title.font.as_deref(), Some("old_eng_14"));
        assert_eq!(title.text_color, Some([0, 0, 0, 255]));
        let ok = w.control("ok").unwrap();
        assert_eq!(ok.rect, IRect::new(15, 45, 20, 10)); // внутри page (10,40), wndrect включительно
        assert!(ok.hidden, "скрытость наследуется от страницы");
        assert_eq!(
            ok.font.as_deref(),
            Some("toolbar"),
            "шрифт наследуется от окна"
        );
        assert_eq!(w.close_button().unwrap().id, Some(103));
        assert_eq!(w.labels().count(), 1);
    }
}
