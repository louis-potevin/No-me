//! Panneau d'observabilité (« Panneau d'observabilité (`noeme-tui`) »).
//!
//! Le moteur remplit un [`Metrics`] (valeurs déjà calculées, aucune référence au graphe) et
//! le panneau l'affiche. Les rubriques des jalons futurs sont listées avec leur jalon tant
//! qu'elles n'existent pas, pour qu'aucun chiffre ne soit inventé.

use std::io::Stdout;
use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Row, Table, Wrap};

/// Un instantané des mesures, publié par le moteur à chaque rafraîchissement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metrics {
    pub source: String,
    pub tick: u64,
    pub elapsed_s: f64,
    pub ticks_per_s: f64,
    /// (nom du type, concepts vivants)
    pub concepts: Vec<(String, u64)>,
    pub archived: u64,
    pub chunk_births_per_min: f64,
    pub segments: u64,
    pub contexts_fwd: u64,
    pub contexts_bwd: u64,
    pub candidates: u64,
    pub ram_mb: f64,
    /// Derniers segments perçus, déjà rendus lisibles.
    pub recent_segments: Vec<String>,
    /// Rubriques pas encore disponibles : (rubrique, jalon).
    pub pending: Vec<(String, String)>,
}

fn fmt_int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(ch);
    }
    out
}

/// Dessine le panneau dans `area`.
pub fn render(f: &mut ratatui::Frame, area: Rect, m: &Metrics) {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let [head, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let header = Line::from(vec![
        Span::styled("Noème", bold),
        Span::raw(format!(
            "  {}  ·  tick {}  ·  {:.0} ticks/s  ·  {:.0} s  ·  q pour arrêter",
            m.source,
            fmt_int(m.tick),
            m.ticks_per_s,
            m.elapsed_s
        )),
    ]);
    f.render_widget(
        Paragraph::new(header).block(Block::default().borders(Borders::ALL)),
        head,
    );

    let [left, right] =
        Layout::horizontal([Constraint::Length(46), Constraint::Min(20)]).areas(body);
    let mut rows: Vec<Row> = m
        .concepts
        .iter()
        .map(|(k, n)| Row::new(vec![format!("concepts {k}"), fmt_int(*n)]))
        .collect();
    rows.extend([
        Row::new(vec!["archivés".to_string(), fmt_int(m.archived)]),
        Row::new(vec![
            "naissances de chunks / min".to_string(),
            format!("{:.1}", m.chunk_births_per_min),
        ]),
        Row::new(vec!["segments".to_string(), fmt_int(m.segments)]),
        Row::new(vec!["contextes avant".to_string(), fmt_int(m.contexts_fwd)]),
        Row::new(vec![
            "contextes arrière".to_string(),
            fmt_int(m.contexts_bwd),
        ]),
        Row::new(vec!["candidats".to_string(), fmt_int(m.candidates)]),
        Row::new(vec![
            "RAM (tables, approx.)".to_string(),
            format!("{:.0} Mo", m.ram_mb),
        ]),
    ]);
    for (what, when) in &m.pending {
        rows.push(Row::new(vec![what.clone(), format!("— ({when})")]));
    }
    let table = Table::new(rows, [Constraint::Length(30), Constraint::Min(10)])
        .block(Block::default().title("État").borders(Borders::ALL));
    f.render_widget(table, left);

    let segs = Paragraph::new(m.recent_segments.join(" · "))
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title("Derniers segments perçus")
                .borders(Borders::ALL),
        );
    f.render_widget(segs, right);
}

/// Le panneau en plein écran sur le terminal courant. Rend le terminal dans son état
/// d'origine à la fermeture, même en cas d'erreur (Drop).
pub struct Panel {
    term: Terminal<CrosstermBackend<Stdout>>,
}

impl Panel {
    pub fn open() -> anyhow::Result<Self> {
        enable_raw_mode()?;
        let mut out = std::io::stdout();
        execute!(out, EnterAlternateScreen)?;
        Ok(Self {
            term: Terminal::new(CrosstermBackend::new(out))?,
        })
    }

    pub fn draw(&mut self, m: &Metrics) -> anyhow::Result<()> {
        draw(&mut self.term, m)
    }

    /// Vrai si l'utilisateur a demandé l'arrêt (q ou Échap). Ne bloque pas.
    pub fn quit_requested(&self) -> anyhow::Result<bool> {
        while event::poll(Duration::ZERO)? {
            if let Event::Key(k) = event::read()?
                && k.kind == KeyEventKind::Press
                && matches!(k.code, KeyCode::Char('q') | KeyCode::Esc)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.term.backend_mut(), LeaveAlternateScreen);
        let _ = self.term.show_cursor();
    }
}

pub fn draw<B: Backend>(term: &mut Terminal<B>, m: &Metrics) -> anyhow::Result<()> {
    term.draw(|f| render(f, f.area(), m))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[test]
    fn thousands_separator() {
        assert_eq!(fmt_int(0), "0");
        assert_eq!(fmt_int(999), "999");
        assert_eq!(fmt_int(1234567), "1\u{202f}234\u{202f}567");
    }

    #[test]
    fn renders_all_sections() {
        let m = Metrics {
            source: "europarl/french".into(),
            tick: 123_456,
            ticks_per_s: 850_000.0,
            concepts: vec![("Atom".into(), 256), ("Chunk".into(), 668)],
            segments: 4242,
            recent_segments: vec!["Adoption".into(), "du".into(), "pro".into()],
            pending: vec![("bits par octet".into(), "M2".into())],
            ..Metrics::default()
        };
        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        draw(&mut term, &m).unwrap();
        let text: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        for needle in [
            "Noème",
            "123\u{202f}456",
            "concepts Chunk",
            "668",
            "Adoption · du · pro",
            "bits par octet",
            "— (M2)",
        ] {
            assert!(text.contains(needle), "absent du panneau : {needle}");
        }
    }
}
