use super::*;

#[derive(Default)]
pub struct SearchBox {
    pub chars: Vec<char>,
    /// 光标与选区锚点，单位为字符下标。
    pub cursor: usize,
    pub anchor: usize,
    pub focused: bool,
    pub preedit: String,
}

impl SearchBox {
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn clear(&mut self) {
        self.chars.clear();
        self.cursor = 0;
        self.anchor = 0;
        self.preedit.clear();
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        if self.cursor == self.anchor {
            None
        } else if self.cursor < self.anchor {
            Some((self.cursor, self.anchor))
        } else {
            Some((self.anchor, self.cursor))
        }
    }

    pub(crate) fn move_to(&mut self, cursor: usize, extend: bool) {
        self.cursor = cursor.min(self.chars.len());
        if !extend {
            self.anchor = self.cursor;
        }
    }

    pub(crate) fn insert(&mut self, text: &str) {
        self.delete_selection();
        for ch in text.chars() {
            if self.chars.len() >= SEARCH_MAX {
                break;
            }
            self.chars.insert(self.cursor, ch);
            self.cursor += 1;
        }
        self.anchor = self.cursor;
    }

    fn delete_selection(&mut self) -> bool {
        if let Some((start, end)) = self.selection() {
            self.chars.drain(start..end);
            self.cursor = start;
            self.anchor = start;
            true
        } else {
            false
        }
    }

    pub(crate) fn word_position(&self, dir: i32, from: usize) -> usize {
        let length = self.chars.len();
        let mut result = from.min(length);
        if dir > 0 {
            for _ in 0..dir {
                match self.chars[result..].iter().position(|ch| *ch == ' ') {
                    Some(offset) => {
                        result += offset;
                        while result < length && self.chars[result] == ' ' {
                            result += 1;
                        }
                    }
                    None => result = length,
                }
            }
        } else {
            for _ in 0..-dir {
                while result > 0 && self.chars[result - 1] == ' ' {
                    result -= 1;
                }
                while result > 0 && self.chars[result - 1] != ' ' {
                    result -= 1;
                }
            }
        }
        result
    }

    pub fn backspace(&mut self, whole_word: bool) {
        if self.delete_selection() {
            return;
        }
        if whole_word {
            self.delete_to(self.word_position(-1, self.cursor));
        } else if self.cursor > 0 {
            self.chars.remove(self.cursor - 1);
            self.cursor -= 1;
            self.anchor = self.cursor;
        }
    }

    pub fn delete(&mut self, whole_word: bool) {
        if self.delete_selection() {
            return;
        }
        if whole_word {
            self.delete_to(self.word_position(1, self.cursor));
        } else if self.cursor < self.chars.len() {
            self.chars.remove(self.cursor);
        }
    }

    fn delete_to(&mut self, target: usize) {
        let (start, end) = (self.cursor.min(target), self.cursor.max(target));
        if start != end {
            self.chars.drain(start..end);
            self.cursor = start;
            self.anchor = start;
        }
    }

    pub fn select_all(&mut self) {
        self.cursor = self.chars.len();
        self.anchor = 0;
    }

    pub fn selected_text(&self) -> String {
        match self.selection() {
            Some((start, end)) => self.chars[start..end].iter().collect(),
            None => String::new(),
        }
    }

    pub fn delete_selected(&mut self) {
        self.delete_selection();
    }

    pub(crate) fn select_word(&mut self, position: usize) {
        let start = self.word_position(-1, position);
        let end = self.word_position(1, position);
        self.move_to(start, false);
        self.move_to(end, true);
    }
}
