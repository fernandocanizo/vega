//! A line of text being typed, with a cursor that moves inside it. A pure state machine:
//! key in, state out.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// The text typed so far and where the next character goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LineEdit {
    text: String,
    /// A byte offset into `text`, always on a character boundary.
    cursor: usize,
}

impl LineEdit {
    /// Starts on `text` with the cursor after its last character.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            cursor: text.len(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn before_cursor(&self) -> &str {
        &self.text[..self.cursor]
    }

    pub fn after_cursor(&self) -> &str {
        &self.text[self.cursor..]
    }

    /// Applies an editing key. Keys that do not edit a line (Enter, Esc, unknown
    /// combinations) change nothing.
    pub fn handle_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char('w') if ctrl && !alt => self.delete_to(self.space_word_start()),
            KeyCode::Char('u') if ctrl && !alt => {
                self.text.clear();
                self.cursor = 0;
            }
            KeyCode::Char('b') if alt && !ctrl => self.cursor = self.word_start(),
            KeyCode::Char('f') if alt && !ctrl => self.cursor = self.word_end(),
            KeyCode::Char('d') if alt && !ctrl => self.delete_to(self.word_end()),
            KeyCode::Char(c) if !ctrl && !alt => {
                self.text.insert(self.cursor, c);
                self.cursor += c.len_utf8();
            }
            KeyCode::Backspace => self.delete_to(self.previous()),
            KeyCode::Left => self.cursor = self.previous(),
            KeyCode::Right => self.cursor = self.next(),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.text.len(),
            _ => {}
        }
    }

    /// Removes the text between the cursor and `offset`, on either side of it.
    fn delete_to(&mut self, offset: usize) {
        let (from, to) = (offset.min(self.cursor), offset.max(self.cursor));
        self.text.replace_range(from..to, "");
        self.cursor = from;
    }

    fn previous(&self) -> usize {
        let width = self.before_cursor().chars().next_back();
        self.cursor - width.map_or(0, char::len_utf8)
    }

    fn next(&self) -> usize {
        let width = self.after_cursor().chars().next();
        self.cursor + width.map_or(0, char::len_utf8)
    }

    /// Where the word before the cursor starts. A word is a run of letters and digits.
    fn word_start(&self) -> usize {
        self.before_cursor()
            .trim_end_matches(|c: char| !c.is_alphanumeric())
            .trim_end_matches(char::is_alphanumeric)
            .len()
    }

    /// Where the word after the cursor ends.
    fn word_end(&self) -> usize {
        let rest = self
            .after_cursor()
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .trim_start_matches(char::is_alphanumeric);
        self.text.len() - rest.len()
    }

    /// Where the run of non-space characters before the cursor starts.
    fn space_word_start(&self) -> usize {
        self.before_cursor()
            .trim_end_matches(char::is_whitespace)
            .trim_end_matches(|c: char| !c.is_whitespace())
            .len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(line: &mut LineEdit, code: KeyCode) {
        line.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn ctrl(line: &mut LineEdit, c: char) {
        line.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    }

    fn alt(line: &mut LineEdit, c: char) {
        line.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT));
    }

    /// The line with `|` where the cursor is.
    fn shown(line: &LineEdit) -> String {
        format!("{}|{}", line.before_cursor(), line.after_cursor())
    }

    #[test]
    fn a_line_starts_with_the_cursor_at_its_end_and_typing_inserts_there() {
        let mut line = LineEdit::new("ab");
        assert_eq!(shown(&line), "ab|");
        press(&mut line, KeyCode::Left);
        press(&mut line, KeyCode::Char('X'));
        assert_eq!(shown(&line), "aX|b");
        assert_eq!(line.text(), "aXb");
    }

    #[test]
    fn shifted_characters_are_typed() {
        let mut line = LineEdit::default();
        line.handle_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT));
        assert_eq!(line.text(), "A");
    }

    #[test]
    fn arrows_home_and_end_move_the_cursor_and_stop_at_the_ends() {
        let mut line = LineEdit::new("añb");
        press(&mut line, KeyCode::Right);
        assert_eq!(shown(&line), "añb|");
        press(&mut line, KeyCode::Left);
        press(&mut line, KeyCode::Left);
        assert_eq!(shown(&line), "a|ñb");
        press(&mut line, KeyCode::Home);
        press(&mut line, KeyCode::Left);
        assert_eq!(shown(&line), "|añb");
        press(&mut line, KeyCode::Right);
        press(&mut line, KeyCode::Right);
        assert_eq!(shown(&line), "añ|b");
        press(&mut line, KeyCode::End);
        assert_eq!(shown(&line), "añb|");
    }

    #[test]
    fn backspace_deletes_the_character_before_the_cursor() {
        let mut line = LineEdit::new("añb");
        press(&mut line, KeyCode::Left);
        press(&mut line, KeyCode::Backspace);
        assert_eq!(shown(&line), "a|b");
        press(&mut line, KeyCode::Home);
        press(&mut line, KeyCode::Backspace);
        assert_eq!(shown(&line), "|ab");
    }

    #[test]
    fn alt_b_and_alt_f_move_by_words_of_letters_and_digits() {
        let mut line = LineEdit::new(r#"{"title": "hello world"}"#);
        alt(&mut line, 'b');
        assert_eq!(shown(&line), r#"{"title": "hello |world"}"#);
        alt(&mut line, 'b');
        alt(&mut line, 'b');
        assert_eq!(shown(&line), r#"{"|title": "hello world"}"#);
        alt(&mut line, 'b');
        assert_eq!(shown(&line), r#"|{"title": "hello world"}"#);
        alt(&mut line, 'f');
        assert_eq!(shown(&line), r#"{"title|": "hello world"}"#);
        alt(&mut line, 'f');
        assert_eq!(shown(&line), r#"{"title": "hello| world"}"#);
        alt(&mut line, 'f');
        alt(&mut line, 'f');
        assert_eq!(shown(&line), r#"{"title": "hello world"}|"#);
    }

    #[test]
    fn ctrl_w_deletes_back_to_the_previous_space() {
        let mut line = LineEdit::new("one two-three  ");
        ctrl(&mut line, 'w');
        assert_eq!(shown(&line), "one |");
        ctrl(&mut line, 'w');
        assert_eq!(shown(&line), "|");
        ctrl(&mut line, 'w');
        assert_eq!(shown(&line), "|");

        let mut line = LineEdit::new("one two");
        press(&mut line, KeyCode::Left);
        ctrl(&mut line, 'w');
        assert_eq!(shown(&line), "one |o");
    }

    #[test]
    fn alt_d_deletes_to_the_end_of_the_next_word() {
        let mut line = LineEdit::new("one two-three");
        press(&mut line, KeyCode::Home);
        alt(&mut line, 'd');
        assert_eq!(shown(&line), "| two-three");
        alt(&mut line, 'd');
        assert_eq!(shown(&line), "|-three");
        alt(&mut line, 'd');
        alt(&mut line, 'd');
        assert_eq!(shown(&line), "|");
    }

    #[test]
    fn ctrl_u_deletes_the_whole_line_wherever_the_cursor_is() {
        let mut line = LineEdit::new("one two");
        press(&mut line, KeyCode::Left);
        ctrl(&mut line, 'u');
        assert_eq!(shown(&line), "|");
    }

    #[test]
    fn other_control_and_alt_combinations_are_not_typed() {
        let mut line = LineEdit::new("ab");
        ctrl(&mut line, 'a');
        ctrl(&mut line, 'k');
        alt(&mut line, 'x');
        press(&mut line, KeyCode::Enter);
        press(&mut line, KeyCode::Esc);
        assert_eq!(shown(&line), "ab|");
    }
}
