/// The caption, one paragraph per sentence. Text only ever grows: the
/// recognizer never changes what it has settled, so neither does this.
pub struct Paragraphs {
    pub items: Vec<String>,
    /// The next character starts a paragraph.
    sentence_ended: bool,
}

impl Default for Paragraphs {
    fn default() -> Self {
        Self { items: Vec::new(), sentence_ended: true }
    }
}

const ENDERS: [char; 5] = ['。', '？', '！', '?', '!'];
const CLOSERS: [char; 4] = ['」', '』', '）', ')'];

impl Paragraphs {
    /// Adds settled text and returns the index of the first paragraph it may
    /// have changed, so the screen redraws only from there.
    pub fn append(&mut self, settled: &str) -> usize {
        let from = self.items.len().saturating_sub(1);
        for ch in settled.chars() {
            if self.sentence_ended {
                if ch.is_whitespace() {
                    continue;
                }
                if !CLOSERS.contains(&ch) || self.items.is_empty() {
                    self.items.push(String::new());
                    self.sentence_ended = false;
                }
            }
            self.items.last_mut().unwrap().push(ch);
            if ENDERS.contains(&ch) {
                self.sentence_ended = true;
            }
        }
        from
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(pieces: &[&str]) -> Vec<String> {
        let mut p = Paragraphs::default();
        for piece in pieces {
            p.append(piece);
        }
        p.items
    }

    #[test]
    fn text_grows_the_same_paragraph_until_a_sentence_ends() {
        assert_eq!(after(&["本日は", "お集まりいただき"]), ["本日はお集まりいただき"]);
    }

    #[test]
    fn a_sentence_end_starts_the_next_paragraph() {
        assert_eq!(
            after(&["ありがとうございます。これから", "ご説明します？", " はい"]),
            ["ありがとうございます。", "これからご説明します？", "はい"]
        );
    }

    #[test]
    fn a_closing_quote_stays_with_its_sentence() {
        assert_eq!(
            after(&["「主の祈り」を祈りましょう。」次に"]),
            ["「主の祈り」を祈りましょう。」", "次に"]
        );
    }

    #[test]
    fn nothing_but_spaces_makes_no_paragraph() {
        assert!(after(&["  "]).is_empty());
    }

    #[test]
    fn append_reports_the_first_paragraph_to_redraw() {
        let mut p = Paragraphs::default();
        assert_eq!(p.append("一つ目です。二つ"), 0);
        assert_eq!(p.append("目です。三つ目"), 1);
        assert_eq!(p.items.len(), 3);
    }
}
