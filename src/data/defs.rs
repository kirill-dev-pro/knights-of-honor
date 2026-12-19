//! Общий синтаксис дефов Knights of Honor: `.in2`, `.ini`, `.def`, `.img` (`docs/data/README.md`).
//!
//! * `[name]` открывает секцию, `[/name]` закрывает **ближайшую открытую секцию с этим именем**;
//! * секция, имя которой в файле нигде не закрывается, — «открытая»: она живёт до следующего заголовка
//!   на том же уровне (так записаны, например, `[image0]` в `.img` и часть узлов в окнах);
//! * `key = value`, ключи без учёта регистра (храним в нижнем), строки `;…` и `//…` — комментарии;
//! * `;` внутри значения начинает комментарий, только если перед ним пробел или он первый символ:
//!   ссылки на строки вида `text = kingdominfodlg;title` так не ломаются.
//!
//! Порт `tools/koh_rle.py::parse_tree` (тем же разбором собраны макеты `art/screens/`), без Bevy.

/// Узел дерева дефов. Корень — безымянный узел с секциями верхнего уровня в `children`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DefNode {
    pub name: String,
    /// Пары ключ/значение в порядке файла; ключ — в нижнем регистре, значение без пробелов по краям.
    pub keys: Vec<(String, String)>,
    pub children: Vec<DefNode>,
}

/// Текст файла данных: UTF-16 с BOM, UTF-8 (в т.ч. с BOM) или 8-битная cp1252/латиница.
/// Русские 8-битные строки (`Texts/`) здесь не нужны: их уже перевёл в UTF-8 `prepare_assets.py`.
pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && (bytes[..2] == [0xff, 0xfe] || bytes[..2] == [0xfe, 0xff]) {
        let le = bytes[0] == 0xff;
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| {
                if le {
                    u16::from_le_bytes(c)
                } else {
                    u16::from_be_bytes(c)
                }
            })
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        // Latin-1 как приближение cp1252: в разметке окон и картах только ASCII
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// `[name]` или `[/name]` (с хвостовым комментарием). Возвращает (закрывающий?, имя).
fn section_header(line: &str) -> Option<(bool, &str)> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    let tail = rest[end + 1..].trim();
    if !(tail.is_empty() || tail.starts_with(';')) {
        return None;
    }
    let inner = &rest[..end];
    match inner.strip_prefix('/') {
        Some(n) => Some((true, n.trim())),
        None => Some((false, inner.trim())),
    }
}

fn strip_value_comment(v: &str) -> &str {
    let v = v.trim();
    if v.starts_with('"') {
        return v;
    }
    if v.starts_with(';') {
        return "";
    }
    let b = v.as_bytes();
    for i in 1..b.len() {
        if b[i] == b';' && b[i - 1].is_ascii_whitespace() {
            return v[..i].trim_end();
        }
    }
    v
}

impl DefNode {
    pub fn parse(text: &str) -> DefNode {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        // какие имена секций где-либо закрываются явно
        let mut closed = std::collections::HashSet::new();
        for l in &lines {
            if let Some((true, name)) = section_header(l) {
                closed.insert(name.to_ascii_lowercase());
            }
        }
        // стек: (узел, закрываемый?)
        let mut stack: Vec<(DefNode, bool)> = vec![(DefNode::default(), true)];
        fn pop_into_parent(stack: &mut Vec<(DefNode, bool)>) {
            let (node, _) = stack.pop().expect("стек не пуст");
            stack.last_mut().expect("корень").0.children.push(node);
        }
        for l in lines {
            if l.is_empty() || l.starts_with(';') || l.starts_with("//") {
                continue;
            }
            if let Some((is_close, name)) = section_header(l) {
                if is_close {
                    if let Some(i) = (1..stack.len())
                        .rev()
                        .find(|&i| stack[i].0.name.eq_ignore_ascii_case(name))
                    {
                        while stack.len() > i {
                            pop_into_parent(&mut stack);
                        }
                    }
                    continue;
                }
                // открытая секция уступает место следующему заголовку
                while stack.len() > 1 && !stack.last().expect("не пуст").1 {
                    pop_into_parent(&mut stack);
                }
                let closable = closed.contains(&name.to_ascii_lowercase());
                stack.push((
                    DefNode {
                        name: name.to_owned(),
                        ..Default::default()
                    },
                    closable,
                ));
                continue;
            }
            if let Some((k, v)) = l.split_once('=') {
                let node = &mut stack.last_mut().expect("не пуст").0;
                node.keys.push((
                    k.trim().to_ascii_lowercase(),
                    strip_value_comment(v).to_owned(),
                ));
            }
        }
        while stack.len() > 1 {
            pop_into_parent(&mut stack);
        }
        stack.pop().expect("корень").0
    }

    /// Значение ключа (первое вхождение), без учёта регистра.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.keys
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Дочерняя секция по имени, без учёта регистра.
    pub fn child(&self, name: &str) -> Option<&DefNode> {
        self.children
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
    }

    /// Все целые числа значения (`"5,112,59,57"` → `[5, 112, 59, 57]`; дробные усекаются).
    pub fn ints(&self, key: &str) -> Option<Vec<i32>> {
        self.get(key).map(parse_ints)
    }

    /// Обход в глубину (сам узел первым).
    pub fn walk(&self, f: &mut impl FnMut(&DefNode, usize)) {
        fn go(n: &DefNode, depth: usize, f: &mut impl FnMut(&DefNode, usize)) {
            f(n, depth);
            for c in &n.children {
                go(c, depth + 1, f);
            }
        }
        go(self, 0, f);
    }
}

/// Целые числа из строки вида `"-1, 25, 505,447"` (как `koh_rle.ints`).
pub fn parse_ints(s: &str) -> Vec<i32> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<i32>| {
        if !cur.is_empty()
            && cur != "-"
            && let Ok(v) = cur.parse::<f64>()
        {
            out.push(v as i32);
        }
        cur.clear();
    };
    for ch in s.chars() {
        if ch.is_ascii_digit() || ch == '.' || (ch == '-' && cur.is_empty()) {
            cur.push(ch);
        } else {
            flush(&mut cur, &mut out);
            if ch == '-' {
                cur.push(ch);
            }
        }
    }
    flush(&mut cur, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_and_open_ended_sections() {
        let txt = "[image]\n  [image0]\n    image = ./a.rle\n  [image1]\n    image = ./b.rle ; комментарий\n  class = CCompImageDef\n[/image]\n";
        // image0/image1 нигде не закрываются — «открытые»: image1 сменяет image0, а `class` попадает в image1
        let root = DefNode::parse(txt);
        let img = root.child("IMAGE").unwrap();
        assert_eq!(img.children.len(), 2);
        assert_eq!(img.children[0].get("image"), Some("./a.rle"));
        assert_eq!(img.children[1].get("image"), Some("./b.rle"));
        assert_eq!(img.children[1].get("class"), Some("CCompImageDef"));
    }

    #[test]
    fn close_tag_closes_innermost_with_that_name() {
        let txt = "[window]\nwndrectwh = 0,0,10,10\n[a]\n[b]\nk = 1\n[/b]\n[/a]\n[c]\ntext = kingdominfodlg;title\n[/c]\n[/zz]\n[/window]\n";
        let root = DefNode::parse(txt);
        let w = root.child("window").unwrap();
        assert_eq!(w.ints("wndrectwh"), Some(vec![0, 0, 10, 10]));
        assert_eq!(
            w.child("a").unwrap().child("b").unwrap().get("k"),
            Some("1")
        );
        // `;` без пробела перед ним — часть значения (ссылка на строку), а не комментарий
        assert_eq!(
            w.child("c").unwrap().get("text"),
            Some("kingdominfodlg;title")
        );
    }

    #[test]
    fn ints_and_decoding() {
        assert_eq!(parse_ints("-1, 25, 505,447"), vec![-1, 25, 505, 447]);
        assert_eq!(parse_ints("1.4"), vec![1]);
        assert_eq!(parse_ints("2,conqueror"), vec![2]);
        assert_eq!(decode_text(&[0xff, 0xfe, b'[', 0, 0x10, 0x04]), "[А");
        assert_eq!(decode_text(b"\xef\xbb\xbfab"), "ab");
        assert_eq!(decode_text(&[b'a', 0xe9]), "aé");
    }
}
