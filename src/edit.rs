//! Editing is local. A new draft has no renderer until an explicit submit.
use crate::address::LIMIT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Delete,
    Shift,
    Numbers,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Tab,
    Clear,
    Paste,
}
#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub value: String,
    pub selected: bool,
    pub cursor: usize,
    pub shift: bool,
    pub numbers: bool,
}
impl Editor {
    pub fn new(value: &str) -> Self {
        Self {
            value: value.to_owned(),
            selected: !value.is_empty(),
            cursor: value.len(),
            ..Self::default()
        }
    }
    pub fn query(&self) -> &str {
        if self.selected { "" } else { &self.value }
    }
    pub fn insert(&mut self, s: &str) {
        if self.selected {
            self.clear();
        }
        for ch in s.chars().filter(|c| !c.is_control()) {
            if self.value.len() + ch.len_utf8() > LIMIT {
                break;
            }
            self.value.insert(self.cursor, ch);
            self.cursor += ch.len_utf8();
        }
        self.shift = false;
    }
    pub fn clear(&mut self) {
        self.value.clear();
        self.selected = false;
        self.cursor = 0;
    }
    pub fn key(&mut self, key: Key) {
        match key {
            Key::Char(c) => self.insert(&c.to_string()),
            Key::Shift => self.shift = !self.shift,
            Key::Numbers => {
                self.numbers = !self.numbers;
                self.shift = false;
            }
            Key::Clear => self.clear(),
            Key::Delete if self.selected => self.clear(),
            Key::Delete if self.cursor > 0 => {
                self.key(Key::Left);
                self.value.remove(self.cursor);
            }
            Key::Left => {
                self.cursor = if self.selected {
                    0
                } else {
                    self.value[..self.cursor]
                        .char_indices()
                        .next_back()
                        .map_or(0, |(i, _)| i)
                };
                self.selected = false;
            }
            Key::Right => {
                self.cursor = if self.selected {
                    self.value.len()
                } else {
                    self.cursor
                        + self.value[self.cursor..]
                            .chars()
                            .next()
                            .map_or(0, char::len_utf8)
                };
                self.selected = false;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initial_selection_is_replaced() {
        let mut e = Editor::new("https://example.net");
        assert_eq!(e.query(), "");
        e.key(Key::Char('潮'));
        assert_eq!(e.query(), "潮");
        e.key(Key::Delete);
        assert_eq!(e.value, "");
    }
    #[test]
    fn moving_caret_never_splits_utf8() {
        let mut e = Editor::new("→ç");
        e.key(Key::Right);
        e.key(Key::Left);
        e.key(Key::Delete);
        e.insert("ā");
        assert_eq!(e.value, "āç");
        assert_eq!(e.cursor, 2);
        e.key(Key::Clear);
        e.insert(&"→".repeat(LIMIT));
        assert!(e.value.len() <= LIMIT);
        assert!(e.value.is_char_boundary(e.cursor));
    }
}
