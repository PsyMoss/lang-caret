//! Pure logic: what to write on the label and where to put it.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

/// Label for an ISO 639 language code: "ru" -> "RU". Ukrainian is shown as UA, as people expect.
pub fn label(iso: &str) -> String {
    match iso.to_ascii_lowercase().as_str() {
        "uk" => "UA".into(),
        "iw" => "HE".into(),
        "" => "??".into(),
        other => other.chars().take(3).collect::<String>().to_uppercase(),
    }
}

/// Built-in background colour, 0x00BBGGRR. Other languages get a stable colour from a small palette.
pub fn color(label: &str) -> u32 {
    match label {
        "EN" => 0x00B4_5A1E,
        "RU" => 0x0028_28C8,
        "HE" => 0x0046_8214,
        "UA" => 0x0000_78B4,
        _ => {
            const PALETTE: [u32; 6] = [0x0096_3C82, 0x0082_7800, 0x0000_5AA0, 0x0078_2850, 0x0032_6E3C, 0x005A_3CB4];
            PALETTE[label.bytes().fold(0usize, |a, b| a * 7 + b as usize) % PALETTE.len()]
        }
    }
}

/// Text colour readable on the background: white, or black on light colours.
pub fn ink(bg: u32) -> u32 {
    let (r, g, b) = (bg & 0xFF, bg >> 8 & 0xFF, bg >> 16 & 0xFF);
    if r * 299 + g * 587 + b * 114 > 150_000 { 0 } else { 0x00FF_FFFF }
}

pub fn right_to_left(label: &str) -> bool {
    matches!(label, "HE" | "AR" | "FA" | "UR")
}

/// The caret of a text field with nothing in it: where the first letter will appear.
pub fn empty_field(f: Rect, rtl: bool) -> Option<Rect> {
    if f.r - f.l < 8 || f.b - f.t < 8 {
        return None;
    }
    let x = if rtl { f.r - 1 } else { f.l };
    Some(Rect { l: x, t: f.t, r: x + 1, b: f.b.min(f.t + 40) })
}

/// Under the caret; above it when there is no room below. Always inside the work area.
pub fn place(caret: Rect, w: i32, h: i32, gap: i32, work: Rect) -> (i32, i32) {
    let below = caret.b + gap;
    let y = if below + h <= work.b { below } else { caret.t - gap - h };
    let clamp = |v: i32, lo: i32, hi: i32| v.min(hi).max(lo);
    (clamp(caret.l, work.l, work.r - w), clamp(y, work.t, work.b - h))
}

/// Start and Search are always drawn over other programs, so the label must stay outside of them.
/// Returns its top and height; `px` converts sizes for the monitor's DPI.
/// Search box in the taskbar: the free strip between the box and the menu, 12 px beyond the taskbar.
/// Search box inside the menu: right above the menu, whose edge is 23 px above the caret.
pub fn outside_menu(caret: Rect, h: i32, work: Rect, screen: Rect, px: impl Fn(i32) -> i32) -> (i32, i32) {
    let free = |bar: i32| h.min(bar / 6 + px(12) - 1);
    if caret.b <= work.t {
        let h = free(work.t - screen.t);
        (work.t + px(12) - h, h)
    } else if caret.t >= work.b {
        (work.b - px(12), free(screen.b - work.b))
    } else {
        ((caret.t - px(24) - h).max(screen.t), h)
    }
}

/// Apps report garbage carets (zero height, or the whole text field): treat those as "no caret".
pub fn plausible(c: Rect) -> bool {
    let (w, h) = (c.r - c.l, c.b - c.t);
    (4..=300).contains(&h) && (0..=300).contains(&w)
}

/// Fading takes this long, in ms.
const FADE_MS: u64 = 400;

/// How visible the label is, 0..=100, `idle` ms after the last typing or language switch. `hold` 0 = always.
pub fn level(idle: u64, hold: u64) -> u8 {
    if hold == 0 || idle <= hold {
        return 100;
    }
    (100 - (100 * (idle - hold) / FADE_MS).min(100)) as u8
}

/// Pause between two looks at the caret, in ms. Without the keyboard and the mouse the caret stays where it is, so there is
/// no need to hurry; `busy` = the label is fading, which must look smooth.
pub fn pause(since_input: u64, busy: bool) -> u64 {
    if busy || since_input < 1000 { 33 } else { 150 }
}

/// Window classes of World of Warcraft and of the common game engines.
pub fn is_game(class: &str) -> bool {
    matches!(class, "waApplication Window" | "UnityWndClass" | "UnrealWindow" | "SDL_app" | "Valve001")
}

/// A caret-like spot that puts a label `h` high into the bottom left corner of a game.
pub fn corner(game: Rect, h: i32, gap: i32) -> Rect {
    let b = game.b - h - 2 * gap;
    Rect { l: game.l + gap, t: b - 1, r: game.l + gap + 1, b }
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut it = v.split('.').map(|p| p.parse().ok());
    let out = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(out)
}

/// Is version `a` ("0.10.0") newer than `b`?
pub fn newer(a: &str, b: &str) -> bool {
    matches!((numbers(a), numbers(b)), (Some(a), Some(b)) if a > b)
}

/// "0.2.0 <sha256>" -> (version, lower-case hash)
pub fn parse_release(text: &str) -> Option<(String, String)> {
    let mut it = text.split_whitespace();
    let (v, h) = (it.next()?, it.next()?);
    let ok = numbers(v).is_some() && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| (v.into(), h.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slows_down_when_idle() {
        assert_eq!(pause(0, false), 33);
        assert_eq!(pause(999, false), 33);
        assert_eq!(pause(1000, false), 150);
        assert_eq!(pause(60_000, true), 33);
    }

    const WORK: Rect = Rect { l: 0, t: 0, r: 1920, b: 1040 };

    #[test]
    fn labels() {
        assert_eq!(label("en"), "EN");
        assert_eq!(label("ru"), "RU");
        assert_eq!(label("he"), "HE");
        assert_eq!(label("uk"), "UA");
        assert_eq!(label(""), "??");
    }

    #[test]
    fn empty_fields() {
        let f = Rect { l: 519, t: 993, r: 1130, b: 1021 };
        assert_eq!(empty_field(f, false), Some(Rect { l: 519, t: 993, r: 520, b: 1021 }));
        assert_eq!(empty_field(f, right_to_left("HE")), Some(Rect { l: 1129, t: 993, r: 1130, b: 1021 }));
        assert_eq!(empty_field(Rect { b: 1500, ..f }, false).map(|r| r.b), Some(1033));
        assert_eq!(empty_field(Rect::default(), false), None);
    }

    #[test]
    fn below_then_above_then_clamped() {
        let c = Rect { l: 100, t: 200, r: 101, b: 220 };
        assert_eq!(place(c, 26, 16, 3, WORK), (100, 223));
        let low = Rect { l: 100, t: 1010, r: 101, b: 1030 };
        assert_eq!(place(low, 26, 16, 3, WORK), (100, 991));
        let right = Rect { l: 1915, t: 200, r: 1916, b: 220 };
        assert_eq!(place(right, 26, 16, 3, WORK).0, 1894);
    }

    #[test]
    fn second_monitor_on_the_left() {
        let work = Rect { l: -1920, t: 0, r: 0, b: 1040 };
        let c = Rect { l: -5, t: 10, r: -4, b: 30 };
        assert_eq!(place(c, 26, 16, 3, work), (-26, 33));
    }

    #[test]
    fn windows_search() {
        let screen = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let put = |t, b, work| outside_menu(Rect { l: 620, t, r: 621, b }, 19, work, screen, |v| v);
        let (small, big) = (Rect { t: 32, ..screen }, Rect { t: 48, ..screen });
        assert_eq!(put(8, 24, small), (28, 16)); // little room: a bit smaller
        assert_eq!(put(14, 34, big), (41, 19));
        assert_eq!(put(83, 102, big), (40, 19)); // the menu starts at 60
        assert_eq!(put(1046, 1066, Rect { b: 1032, ..screen }), (1020, 19));
        assert_eq!(put(300, 325, Rect { b: 1032, ..screen }), (257, 19));
    }

    #[test]
    fn garbage_carets() {
        assert!(!plausible(Rect::default()));
        assert!(!plausible(Rect { l: 0, t: 0, r: 900, b: 20 }));
        assert!(plausible(Rect { l: 5, t: 5, r: 6, b: 25 }));
    }

    #[test]
    fn readable_text() {
        for l in ["EN", "RU", "HE", "UA", "DE", "FR", "AR", "??"] {
            assert_eq!(ink(color(l)), 0x00FF_FFFF, "{l}");
        }
        assert_eq!(ink(0x0000_FFFF), 0); // yellow
    }

    #[test]
    fn label_in_a_game() {
        assert!(is_game("waApplication Window"));
        assert!(!is_game("Chrome_WidgetWin_1"));
        let screen = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let game = Rect { l: 20, t: 40, r: 1900, b: 1040 };
        let (x, y) = place(corner(game, 17, 8), 26, 17, 8, screen);
        assert_eq!((x, y), (28, 1040 - 8 - 17));
    }

    #[test]
    fn versions() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.1.9", "0.2.0"));
        assert!(!newer("garbage", "0.2.0"));
        let h = "AB".repeat(32);
        assert_eq!(parse_release(&format!("0.3.0 {h}\r\n")), Some(("0.3.0".into(), h.to_lowercase())));
        assert_eq!(parse_release("<html> not found"), None);
    }

    #[test]
    fn fading() {
        assert_eq!(level(999_999, 0), 100);
        assert_eq!(level(2000, 2000), 100);
        assert_eq!(level(2200, 2000), 50);
        assert_eq!(level(2400, 2000), 0);
        assert_eq!(level(u64::MAX / 200, 2000), 0);
    }
}
