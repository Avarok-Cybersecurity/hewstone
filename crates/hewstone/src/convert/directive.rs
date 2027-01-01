//! `%{if}`, `%{for}` and what ends them.

use super::{
    expression::Read,
    template::{Sequence, Template},
    Converter, Step, Stop,
};

/// A directive that has no end yet.
pub enum Directive {
    /// With the places in `raw` of its `%{else}` and of what follows that.
    If(Option<(usize, usize)>),
    For,
}

impl Converter<'_> {
    /// A directive after its `%{`. One with an expression is returned.
    pub(super) fn directive(&mut self, template: &mut Template) -> Step<Option<Sequence>> {
        self.space()?;
        let (from, to) = self.name().ok_or(Stop::Invalid)?;
        let word = &self.source[from..to];
        match word {
            b"if" => return Ok(Some(Sequence::If)),
            b"for" => {
                self.at = from;
                let (first, second) = self.for_names()?;
                return Ok(Some(Sequence::For(first, second)));
            }
            _ => self.end_marker(template)?,
        }
        match (word, template.open.pop()) {
            (b"else", Some(Directive::If(None))) => {
                let marker = self.raw.len();
                self.push_marker(template, &["else"]);
                template.open.push(Directive::If(Some((marker, self.raw.len()))));
                return Ok(None);
            }
            (b"endif", Some(Directive::If(other))) => {
                if let Some((marker, _)) = other.filter(|(_, text)| self.raw.len() == *text) {
                    self.raw.truncate(marker);
                    template.forget_after(marker);
                }
                self.push_marker(template, &["endif"]);
            }
            (b"endfor", Some(Directive::For)) => self.push_marker(template, &["endfor"]),
            _ => return Err(Stop::Invalid),
        }
        self.depth -= 1;
        Ok(None)
    }

    /// Opens a directive whose expression and end have been read.
    pub(super) fn open_directive(
        &mut self,
        template: &mut Template,
        sequence: Sequence,
        read: Read,
    ) -> Step<()> {
        self.go_down()?;
        let text = self.text;
        let expression = &text[read.from..read.to];
        let Sequence::For(first, second) = sequence else {
            self.push_marker(template, &["if ", expression]);
            template.open.push(Directive::If(None));
            return Ok(());
        };
        let (comma, second) = second.map_or(("", ""), |(from, to)| (", ", &text[from..to]));
        let words = ["for ", &text[first.0..first.1], comma, second, " in ", expression];
        self.push_marker(template, &words);
        template.open.push(Directive::For);
        Ok(())
    }

    fn push_marker(&mut self, template: &mut Template, words: &[&str]) {
        if template.write {
            let from = self.raw.len();
            self.raw.push_str("%{");
            words.iter().for_each(|word| self.raw.push_str(word));
            self.raw.push('}');
            template.part(from, self.raw.len());
        }
    }
}
