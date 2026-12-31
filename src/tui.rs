//! `uh learn` 交互式 TUI 文档阅读器（基于 ratatui + crossterm）。
use crate::{home::Home, learn::{self, LearnItem}};
use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs, Wrap},
    Frame, Terminal,
};
use std::{
    io,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    All,
    Project,
    Problem,
    Decision,
    Pattern,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::All,
        Tab::Project,
        Tab::Problem,
        Tab::Decision,
        Tab::Pattern,
    ];
    fn label(self) -> &'static str {
        match self {
            Tab::All => "1 All",
            Tab::Project => "2 Projects",
            Tab::Problem => "3 Problems",
            Tab::Decision => "4 Decisions",
            Tab::Pattern => "5 Patterns",
        }
    }
    fn matches(self, kind: &str) -> bool {
        match self {
            Tab::All => true,
            Tab::Project => kind == "project",
            Tab::Problem => kind == "problem",
            Tab::Decision => kind == "decision",
            Tab::Pattern => kind == "pattern",
        }
    }
    fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    List,
    Reader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Learn,
    Full,
}

pub struct App {
    pub items: Vec<LearnItem>,
    pub tab: Tab,
    pub query: String,
    pub searching: bool,
    pub selected: usize,
    pub scroll: u16,
    pub max_scroll: u16,
    pub focus: Focus,
    pub view_mode: ViewMode,
    pub fullscreen: bool,
    pub list_area: Rect,
    pub reader_area: Rect,
}

impl App {
    pub fn new(items: Vec<LearnItem>, initial_id: Option<&str>) -> Self {
        let mut app = Self {
            items,
            tab: Tab::All,
            query: String::new(),
            searching: false,
            selected: 0,
            scroll: 0,
            max_scroll: 0,
            focus: Focus::List,
            view_mode: ViewMode::Learn,
            fullscreen: false,
            list_area: Rect::default(),
            reader_area: Rect::default(),
        };
        if let Some(target) = initial_id {
            if let Some(pos) = app.items.iter().position(|i| i.id == target) {
                app.selected = pos;
                app.focus = Focus::Reader;
            }
        }
        app
    }

    pub fn filtered(&self) -> Vec<&LearnItem> {
        let q = self.query.trim().to_lowercase();
        self.items
            .iter()
            .filter(|i| self.tab.matches(&i.kind))
            .filter(|i| q.is_empty() || i.search_haystack.contains(&q))
            .collect()
    }

    pub fn clamp_selection(&mut self) {
        let len = self.filtered().len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.selected = 0;
            self.scroll = 0;
        }
    }

    pub fn next_item(&mut self) {
        let len = self.filtered().len();
        if len > 0 && self.selected + 1 < len {
            self.selected += 1;
            self.scroll = 0;
        }
    }

    pub fn prev_item(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
            self.scroll = 0;
        }
    }

    pub fn scroll_down(&mut self, delta: u16) {
        self.scroll = self.scroll.saturating_add(delta).min(self.max_scroll);
    }

    pub fn scroll_up(&mut self, delta: u16) {
        self.scroll = self.scroll.saturating_sub(delta);
    }

    pub fn toggle_mode(&mut self) {
        self.view_mode = match self.view_mode {
            ViewMode::Learn => ViewMode::Full,
            ViewMode::Full => ViewMode::Learn,
        };
        self.scroll = 0;
    }

    pub fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        if self.fullscreen {
            self.focus = Focus::Reader;
        }
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(terminal)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
    }
}

fn kind_badge(kind: &str) -> (&'static str, Color) {
    match kind {
        "project" => ("PRJ", Color::Cyan),
        "problem" => ("PRB", Color::Yellow),
        "decision" => ("DEC", Color::Magenta),
        _ => ("PAT", Color::Green),
    }
}

/// 轻量 inline Markdown 渲染：支持 `**bold**` 和 `` `code` ``。
fn parse_inline(text: &str, base: Style) -> Vec<Span<'static>> {
    let mut spans = vec![];
    let mut rest = text;
    while !rest.is_empty() {
        let bold_pos = rest.find("**");
        let code_pos = rest.find('`');
        let next = match (bold_pos, code_pos) {
            (Some(b), Some(c)) if b <= c => Some((b, true)),
            (Some(_), Some(c)) => Some((c, false)),
            (Some(b), None) => Some((b, true)),
            (None, Some(c)) => Some((c, false)),
            (None, None) => None,
        };
        let Some((pos, is_bold)) = next else {
            spans.push(Span::styled(rest.to_string(), base));
            break;
        };
        if pos > 0 {
            spans.push(Span::styled(rest[..pos].to_string(), base));
        }
        if is_bold {
            let after = &rest[pos + 2..];
            if let Some(end) = after.find("**") {
                spans.push(Span::styled(
                    after[..end].to_string(),
                    base.add_modifier(Modifier::BOLD),
                ));
                rest = &after[end + 2..];
            } else {
                spans.push(Span::styled("**".to_string(), base));
                rest = after;
            }
        } else {
            let after = &rest[pos + 1..];
            if let Some(end) = after.find('`') {
                spans.push(Span::styled(
                    after[..end].to_string(),
                    Style::default().fg(Color::LightCyan),
                ));
                rest = &after[end + 1..];
            } else {
                spans.push(Span::styled("`".to_string(), base));
                rest = after;
            }
        }
    }
    spans
}

fn render_markdown(text: &str) -> Vec<Line<'static>> {
    let mut lines = vec![];
    let mut in_code = false;
    let mut in_frontmatter = false;
    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        if idx > 0 && trimmed == "---" && (in_frontmatter || lines.len() <= 2) {
            in_frontmatter = !in_frontmatter;
            lines.push(Line::styled(
                "────────────────────────────────────────",
                Style::default().fg(Color::DarkGray),
            ));
            continue;
        }
        if in_frontmatter {
            lines.push(Line::styled(
                raw.to_string(),
                Style::default().fg(Color::Gray),
            ));
            continue;
        }
        if trimmed.starts_with("```") {
            in_code = !in_code;
            lines.push(Line::styled(
                raw.to_string(),
                Style::default().fg(Color::DarkGray),
            ));
            continue;
        }
        if in_code {
            lines.push(Line::styled(
                format!("  {raw}"),
                Style::default().fg(Color::LightBlue),
            ));
            continue;
        }
        if let Some(h) = raw.strip_prefix("# ") {
            lines.push(Line::from(parse_inline(
                h,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if let Some(h) = raw.strip_prefix("## ") {
            let color = if h.trim().eq_ignore_ascii_case("learn") {
                Color::LightYellow
            } else {
                Color::Yellow
            };
            lines.push(Line::from(Span::styled(
                format!("▍ {h}"),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )));
        } else if let Some(h) = raw.strip_prefix("### ") {
            lines.push(Line::from(Span::styled(
                h.to_string(),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if let Some(q) = raw.strip_prefix("> ") {
            lines.push(Line::from(parse_inline(
                &format!("│ {q}"),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::ITALIC),
            )));
        } else if let Some(b) = raw.strip_prefix("- ").or_else(|| raw.strip_prefix("* ")) {
            let mut spans = vec![Span::styled("  • ", Style::default().fg(Color::Cyan))];
            spans.extend(parse_inline(b, Style::default()));
            lines.push(Line::from(spans));
        } else if trimmed.is_empty() {
            lines.push(Line::from(""));
        } else {
            lines.push(Line::from(parse_inline(raw, Style::default())));
        }
    }
    lines
}

fn estimate_wrapped_lines(lines: &[Line<'_>], width: usize) -> usize {
    if width == 0 {
        return lines.len();
    }
    lines
        .iter()
        .map(|l| {
            let w: usize = l.spans.iter().map(|s| s.content.chars().count()).sum();
            let extra = l
                .spans
                .iter()
                .map(|s| {
                    s.content
                        .chars()
                        .filter(|c| !c.is_ascii())
                        .count()
                })
                .sum::<usize>();
            let display_w = w + extra;
            if display_w == 0 {
                1
            } else {
                display_w.div_ceil(width)
            }
        })
        .sum()
}

fn draw(f: &mut Frame, app: &mut App) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(1),
        ])
        .split(f.area());

    // Header tabs
    let tab_titles: Vec<Line> = Tab::ALL
        .iter()
        .map(|t| Line::from(t.label()))
        .collect();
    let mode_tag = match app.view_mode {
        ViewMode::Learn => "Learn Card",
        ViewMode::Full => "Full Doc",
    };
    let title = format!(" underhoods Learn Reader  [{mode_tag}] ");
    let tabs = Tabs::new(tab_titles)
        .block(Block::default().borders(Borders::ALL).title(title))
        .select(app.tab.index())
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        );
    f.render_widget(tabs, outer[0]);

    // Main split
    let (list_rect, reader_rect) = if app.fullscreen {
        (Rect::default(), outer[1])
    } else {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(32), Constraint::Percentage(68)])
            .split(outer[1]);
        (chunks[0], chunks[1])
    };
    app.list_area = list_rect;
    app.reader_area = reader_rect;

    let filtered = app.filtered();
    if !app.fullscreen {
        let items: Vec<ListItem> = filtered
            .iter()
            .map(|item| {
                let (badge, color) = kind_badge(&item.kind);
                let dot = if item.has_learn { "★" } else { " " };
                let line = Line::from(vec![
                    Span::styled(format!("{dot} "), Style::default().fg(Color::Yellow)),
                    Span::styled(
                        format!("{badge} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(item.title.clone()),
                ]);
                ListItem::new(line)
            })
            .collect();
        let list_border = if app.focus == Focus::List {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let list_title = if app.searching {
            format!(" /{}_ ", app.query)
        } else if !app.query.is_empty() {
            format!(" Modules ({}) [/{}] ", filtered.len(), app.query)
        } else {
            format!(" Modules ({}) ", filtered.len())
        };
        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(list_title)
                    .border_style(list_border),
            )
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("› ");
        let mut state = ListState::default();
        if !filtered.is_empty() {
            state.select(Some(app.selected.min(filtered.len() - 1)));
        }
        f.render_stateful_widget(list, list_rect, &mut state);
    }

    // Reader pane
    let reader_border = if app.focus == Focus::Reader {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let selected_title = filtered.get(app.selected).map(|item| item.title.clone());
    let doc_text = filtered.get(app.selected).map(|item| match app.view_mode {
        ViewMode::Learn => item.learn_text.as_str(),
        ViewMode::Full => item.full_text.as_str(),
    });
    let md_lines = match doc_text {
        Some(t) => render_markdown(t),
        None => vec![Line::styled(
            "No matching records. Press Esc to clear search or switch tabs (1-5).",
            Style::default().fg(Color::DarkGray),
        )],
    };
    let inner_w = reader_rect.width.saturating_sub(2) as usize;
    let inner_h = reader_rect.height.saturating_sub(2) as usize;
    let total_lines = estimate_wrapped_lines(&md_lines, inner_w);
    drop(filtered);
    app.max_scroll = total_lines.saturating_sub(inner_h) as u16;
    if app.scroll > app.max_scroll {
        app.scroll = app.max_scroll;
    }
    let pct = if app.max_scroll == 0 {
        100
    } else {
        ((app.scroll as usize * 100) / app.max_scroll as usize).min(100)
    };
    let reader_title = match selected_title {
        Some(title) => format!(" {title} ({mode_tag})  {pct}% "),
        None => " Reader ".to_string(),
    };
    let reader = Paragraph::new(md_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(reader_title)
                .border_style(reader_border),
        )
        .wrap(Wrap { trim: false })
        .scroll((app.scroll, 0));
    f.render_widget(reader, reader_rect);

    // Status bar
    let status_text = if app.searching {
        format!("Search: {}_   (Enter: done, Esc: clear)", app.query)
    } else {
        "q:Quit  j/k:Move/Scroll  d/u:Page  g/G:Top/End  Tab/h/l:Pane  m:Learn/Full  f:FullScreen  /:Search  1-5:Tab".into()
    };
    let bar = Paragraph::new(status_text).style(
        Style::default()
            .fg(Color::Black)
            .bg(Color::Gray),
    );
    f.render_widget(bar, outer[2]);
}

pub fn run(home: &Home, initial_id: Option<&str>, domain: Option<&str>) -> Result<()> {
    let items = learn::load_items(home, domain)?;
    let resolved_id = initial_id.map(|id| home.find(id).map(|e| e.id).unwrap_or_else(|_| id.to_string()));
    let mut app = App::new(items, resolved_id.as_deref());
    let mut terminal = TerminalGuard::enter()?;

    loop {
        terminal.draw(|f| draw(f, &mut app))?;

        if !event::poll(Duration::from_millis(200))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                    break;
                }
                if app.searching {
                    match key.code {
                        KeyCode::Esc => {
                            app.query.clear();
                            app.searching = false;
                            app.clamp_selection();
                            app.scroll = 0;
                        }
                        KeyCode::Enter => {
                            app.searching = false;
                            app.clamp_selection();
                        }
                        KeyCode::Backspace => {
                            app.query.pop();
                            app.selected = 0;
                            app.scroll = 0;
                        }
                        KeyCode::Char(c) => {
                            app.query.push(c);
                            app.selected = 0;
                            app.scroll = 0;
                        }
                        _ => {}
                    }
                    continue;
                }
                let half_page = app.reader_area.height.saturating_sub(4).max(4) / 2;
                match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('1') => app.set_tab(Tab::All),
                    KeyCode::Char('2') => app.set_tab(Tab::Project),
                    KeyCode::Char('3') => app.set_tab(Tab::Problem),
                    KeyCode::Char('4') => app.set_tab(Tab::Decision),
                    KeyCode::Char('5') => app.set_tab(Tab::Pattern),
                    KeyCode::Char('/') => {
                        app.searching = true;
                        app.fullscreen = false;
                        app.focus = Focus::List;
                    }
                    KeyCode::Esc => {
                        if !app.query.is_empty() {
                            app.query.clear();
                            app.clamp_selection();
                            app.scroll = 0;
                        } else if app.fullscreen {
                            app.fullscreen = false;
                        } else if app.focus == Focus::Reader {
                            app.focus = Focus::List;
                        }
                    }
                    KeyCode::Tab => {
                        if !app.fullscreen {
                            app.focus = match app.focus {
                                Focus::List => Focus::Reader,
                                Focus::Reader => Focus::List,
                            };
                        }
                    }
                    KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
                        app.focus = Focus::Reader;
                    }
                    KeyCode::Char('h') | KeyCode::Left => {
                        if !app.fullscreen {
                            app.focus = Focus::List;
                        }
                    }
                    KeyCode::Char('m') => app.toggle_mode(),
                    KeyCode::Char('f') => app.toggle_fullscreen(),
                    KeyCode::Down | KeyCode::Char('j') => match app.focus {
                        Focus::List => app.next_item(),
                        Focus::Reader => app.scroll_down(1),
                    },
                    KeyCode::Up | KeyCode::Char('k') => match app.focus {
                        Focus::List => app.prev_item(),
                        Focus::Reader => app.scroll_up(1),
                    },
                    KeyCode::Char('d') | KeyCode::PageDown | KeyCode::Char(' ') => {
                        app.scroll_down(half_page);
                    }
                    KeyCode::Char('u') | KeyCode::PageUp => {
                        app.scroll_up(half_page);
                    }
                    KeyCode::Char('g') | KeyCode::Home => app.scroll = 0,
                    KeyCode::Char('G') | KeyCode::End => app.scroll = app.max_scroll,
                    _ => {}
                }
            }
            Event::Mouse(m) => {
                let in_reader = !app.fullscreen
                    && m.column >= app.reader_area.x
                    && m.column < app.reader_area.x + app.reader_area.width;
                match m.kind {
                    MouseEventKind::ScrollDown => {
                        if app.fullscreen || in_reader {
                            app.scroll_down(3);
                        } else {
                            app.next_item();
                        }
                    }
                    MouseEventKind::ScrollUp => {
                        if app.fullscreen || in_reader {
                            app.scroll_up(3);
                        } else {
                            app.prev_item();
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<LearnItem> {
        vec![
            LearnItem {
                id: "smolagents".into(),
                kind: "project".into(),
                title: "smolagents".into(),
                has_learn: true,
                learn_text: "## Learn\n- key".into(),
                full_text: "full doc".into(),
                search_haystack: "project smolagents agents in code".into(),
            },
            LearnItem {
                id: "step-budget".into(),
                kind: "pattern".into(),
                title: "Step Budget".into(),
                has_learn: false,
                learn_text: "### Intent\ncap".into(),
                full_text: "full pat".into(),
                search_haystack: "pattern step-budget step budget cap loop steps".into(),
            },
        ]
    }

    #[test]
    fn filters_by_tab_and_search_query() {
        let mut app = App::new(sample_items(), None);
        assert_eq!(app.filtered().len(), 2);
        app.set_tab(Tab::Pattern);
        assert_eq!(app.filtered().len(), 1);
        assert_eq!(app.filtered()[0].id, "step-budget");
        app.set_tab(Tab::All);
        app.query = "smol".into();
        app.clamp_selection();
        assert_eq!(app.filtered().len(), 1);
        assert_eq!(app.filtered()[0].id, "smolagents");
    }

    #[test]
    fn initial_id_focuses_reader_and_toggles_modes() {
        let mut app = App::new(sample_items(), Some("step-budget"));
        assert_eq!(app.selected, 1);
        assert_eq!(app.focus, Focus::Reader);
        app.toggle_mode();
        assert_eq!(app.view_mode, ViewMode::Full);
        app.toggle_fullscreen();
        assert!(app.fullscreen);
        app.max_scroll = 10;
        app.scroll_down(20);
        assert_eq!(app.scroll, 10);
        app.scroll_up(3);
        assert_eq!(app.scroll, 7);
    }

    #[test]
    fn renders_markdown_headings_and_bullets() {
        let lines = render_markdown("# Title\n\n## Learn\n- **Tip**: use `uh`");
        assert!(lines.len() >= 4);
    }
}
