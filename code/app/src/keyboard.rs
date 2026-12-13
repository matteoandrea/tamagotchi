//! Teclado na tela (240×240) para digitar a senha do Wi-Fi. Só ASCII: é o que a fonte desenha
//! e o que as senhas de Wi-Fi usam. Lógica e posição das teclas ficam aqui, sem desenho.
//!
//! ```text
//!  y=82   q w e r t y u i o p        10 teclas de 24 px
//!  y=116   a s d f g h j k l         9 teclas, centradas
//!  y=150  [⇧] z x c v b n m [<-]     36 + 7×24 + 36
//!  y=184  [123] [   espaco   ] [OK]  48 + 144 + 48
//! ```

/// Quantos caracteres cabem: o limite de uma senha WPA2 é 63.
pub const MAX_LEN: usize = 63;

pub const FIELD_Y: i32 = 44;
pub const FIELD_H: i32 = 32;
const TOP: i32 = 82;
const ROW_H: i32 = 34;
const KEY_W: i32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPage {
    Lower,
    Upper,
    Sym1,
    Sym2,
}

impl KeyPage {
    pub fn is_letters(self) -> bool {
        matches!(self, KeyPage::Lower | KeyPage::Upper)
    }

    /// As três fileiras de caracteres da página (10 / 7–10 / 7 teclas).
    fn rows(self) -> [&'static str; 3] {
        match self {
            KeyPage::Lower => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            KeyPage::Upper => ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"],
            KeyPage::Sym1 => ["1234567890", "-/:;()$&@\"", ".,?!'#%"],
            KeyPage::Sym2 => ["[]{}#%^*+=", "_\\|~<>`", ".,?!'-/"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Space,
    Backspace,
    Ok,
    /// Maiúscula (nas letras) ou outra página de símbolos.
    Shift,
    /// Letras ↔ números e símbolos.
    Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyCell {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub key: Key,
}

impl KeyCell {
    fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

/// Todas as teclas da página, com a posição na tela.
pub fn layout(page: KeyPage) -> Vec<KeyCell> {
    let rows = page.rows();
    let mut cells = Vec::with_capacity(32);
    for (r, chars) in rows.iter().enumerate().take(2) {
        let n = chars.chars().count() as i32;
        let x0 = (240 - n * KEY_W) / 2;
        for (i, ch) in chars.chars().enumerate() {
            cells.push(KeyCell { x: x0 + i as i32 * KEY_W, y: TOP + r as i32 * ROW_H, w: KEY_W, h: ROW_H, key: Key::Char(ch) });
        }
    }
    let y3 = TOP + 2 * ROW_H;
    cells.push(KeyCell { x: 0, y: y3, w: 36, h: ROW_H, key: Key::Shift });
    let third = rows[2];
    let n3 = third.chars().count() as i32;
    let x3 = 36 + (168 - n3 * KEY_W) / 2;
    for (i, ch) in third.chars().enumerate() {
        cells.push(KeyCell { x: x3 + i as i32 * KEY_W, y: y3, w: KEY_W, h: ROW_H, key: Key::Char(ch) });
    }
    cells.push(KeyCell { x: 204, y: y3, w: 36, h: ROW_H, key: Key::Backspace });
    let y4 = TOP + 3 * ROW_H;
    cells.push(KeyCell { x: 0, y: y4, w: 48, h: ROW_H, key: Key::Mode });
    cells.push(KeyCell { x: 48, y: y4, w: 144, h: ROW_H, key: Key::Space });
    cells.push(KeyCell { x: 192, y: y4, w: 48, h: ROW_H, key: Key::Ok });
    cells
}

/// O texto de uma tecla na página (a fonte só tem ASCII).
pub fn label(key: Key, page: KeyPage) -> String {
    match key {
        Key::Char(c) => c.to_string(),
        Key::Space => "espaco".into(),
        Key::Backspace => "<-".into(),
        Key::Ok => "OK".into(),
        Key::Shift if page.is_letters() => "^".into(),
        Key::Shift => if page == KeyPage::Sym1 { "#+=" } else { "123" }.into(),
        Key::Mode => if page.is_letters() { "123" } else { "abc" }.into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// OK com texto suficiente: o chamador usa `Keyboard::text`.
    Submit,
}

#[derive(Clone, Debug)]
pub struct Keyboard {
    text: String,
    page: KeyPage,
    min_len: usize,
}

impl Keyboard {
    /// `min_len`: tamanho mínimo para o OK valer (8 para senha WPA2).
    pub fn new(min_len: usize) -> Self {
        Self { text: String::new(), page: KeyPage::Lower, min_len }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn page(&self) -> KeyPage {
        self.page
    }

    /// O OK já vale?
    pub fn can_submit(&self) -> bool {
        self.text.len() >= self.min_len
    }

    pub fn key_at(&self, x: i32, y: i32) -> Option<Key> {
        layout(self.page).into_iter().find(|c| c.contains(x, y)).map(|c| c.key)
    }

    pub fn press(&mut self, key: Key) -> Outcome {
        match key {
            Key::Char(c) => {
                if self.text.len() < MAX_LEN {
                    self.text.push(c);
                }
                if self.page == KeyPage::Upper {
                    self.page = KeyPage::Lower; // maiúscula de uma letra só
                }
            }
            Key::Space => {
                if self.text.len() < MAX_LEN {
                    self.text.push(' ');
                }
            }
            Key::Backspace => {
                self.text.pop();
            }
            Key::Shift => {
                self.page = match self.page {
                    KeyPage::Lower => KeyPage::Upper,
                    KeyPage::Upper => KeyPage::Lower,
                    KeyPage::Sym1 => KeyPage::Sym2,
                    KeyPage::Sym2 => KeyPage::Sym1,
                };
            }
            Key::Mode => {
                self.page = if self.page.is_letters() { KeyPage::Sym1 } else { KeyPage::Lower };
            }
            Key::Ok => {
                if self.can_submit() {
                    return Outcome::Submit;
                }
            }
        }
        Outcome::Nothing
    }

    /// Toque em (x, y).
    pub fn tap(&mut self, x: i32, y: i32) -> Option<Outcome> {
        let key = self.key_at(x, y)?;
        Some(self.press(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(page: KeyPage, key: Key) -> (i32, i32) {
        let c = layout(page).into_iter().find(|c| c.key == key).unwrap_or_else(|| panic!("tecla {key:?} não existe em {page:?}"));
        (c.x + c.w / 2, c.y + c.h / 2)
    }

    fn tap_key(k: &mut Keyboard, key: Key) -> Option<Outcome> {
        let (x, y) = center(k.page(), key);
        k.tap(x, y)
    }

    #[test]
    fn every_page_fits_the_screen_without_overlaps() {
        for page in [KeyPage::Lower, KeyPage::Upper, KeyPage::Sym1, KeyPage::Sym2] {
            let cells = layout(page);
            for c in &cells {
                assert!(c.x >= 0 && c.x + c.w <= 240 && c.y >= FIELD_Y + FIELD_H && c.y + c.h <= 240, "{c:?} fora da tela em {page:?}");
            }
            for (i, a) in cells.iter().enumerate() {
                for b in &cells[i + 1..] {
                    let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                    assert!(apart, "{a:?} e {b:?} se sobrepõem em {page:?}");
                }
            }
        }
    }

    #[test]
    fn every_printable_ascii_character_can_be_typed() {
        for ch in (0x21u8..=0x7e).map(char::from) {
            let found = [KeyPage::Lower, KeyPage::Upper, KeyPage::Sym1, KeyPage::Sym2]
                .into_iter()
                .any(|p| layout(p).iter().any(|c| c.key == Key::Char(ch)));
            assert!(found, "{ch:?} não tem tecla");
        }
        let mut k = Keyboard::new(0);
        tap_key(&mut k, Key::Space);
        assert_eq!(k.text(), " ");
    }

    #[test]
    fn typing_a_mixed_password() {
        let mut k = Keyboard::new(8);
        // "Ab1!": Shift, a... o teclado volta sozinho para minúscula depois de uma letra
        tap_key(&mut k, Key::Shift);
        assert_eq!(k.page(), KeyPage::Upper);
        tap_key(&mut k, Key::Char('A'));
        assert_eq!(k.page(), KeyPage::Lower, "maiúscula de uma letra só");
        tap_key(&mut k, Key::Char('b'));
        tap_key(&mut k, Key::Mode);
        assert_eq!(k.page(), KeyPage::Sym1);
        tap_key(&mut k, Key::Char('1'));
        tap_key(&mut k, Key::Char('!'));
        assert_eq!(k.text(), "Ab1!");
        tap_key(&mut k, Key::Backspace);
        assert_eq!(k.text(), "Ab1");
        tap_key(&mut k, Key::Shift);
        assert_eq!(k.page(), KeyPage::Sym2);
        tap_key(&mut k, Key::Char('{'));
        assert_eq!(k.text(), "Ab1{");
        tap_key(&mut k, Key::Mode);
        assert_eq!(k.page(), KeyPage::Lower);
    }

    #[test]
    fn ok_only_submits_with_enough_characters() {
        let mut k = Keyboard::new(8);
        for _ in 0..7 {
            k.press(Key::Char('x'));
        }
        assert_eq!(tap_key(&mut k, Key::Ok), Some(Outcome::Nothing));
        assert!(!k.can_submit());
        k.press(Key::Char('x'));
        assert_eq!(tap_key(&mut k, Key::Ok), Some(Outcome::Submit));
        assert_eq!(k.text().len(), 8);
    }

    #[test]
    fn open_networks_need_no_minimum() {
        let mut k = Keyboard::new(0);
        assert_eq!(k.press(Key::Ok), Outcome::Submit);
    }

    #[test]
    fn text_stops_at_the_wpa2_limit_and_backspace_on_empty_is_harmless() {
        let mut k = Keyboard::new(8);
        k.press(Key::Backspace);
        for _ in 0..100 {
            k.press(Key::Char('a'));
        }
        assert_eq!(k.text().len(), MAX_LEN);
        k.press(Key::Space);
        assert_eq!(k.text().len(), MAX_LEN);
    }

    #[test]
    fn a_tap_outside_any_key_does_nothing() {
        let mut k = Keyboard::new(0);
        assert_eq!(k.tap(120, 10), None, "barra de título");
        assert_eq!(k.tap(120, FIELD_Y + 5), None, "campo de texto");
        assert_eq!(k.tap(120, 230), None, "abaixo das teclas");
        assert_eq!(k.text(), "");
    }

    #[test]
    fn labels_change_with_the_page() {
        assert_eq!(label(Key::Mode, KeyPage::Lower), "123");
        assert_eq!(label(Key::Mode, KeyPage::Sym1), "abc");
        assert_eq!(label(Key::Shift, KeyPage::Lower), "^");
        assert_eq!(label(Key::Shift, KeyPage::Sym1), "#+=");
        assert_eq!(label(Key::Shift, KeyPage::Sym2), "123");
    }
}
