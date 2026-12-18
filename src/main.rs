use crossterm::cursor::Show;
use crossterm::event::{self, KeyCode, KeyEvent};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::{
    Block, BorderType, HighlightSpacing, List, ListItem, ListState, StatefulWidget, Widget,
};

use color_eyre::{Result, Section, SectionExt, eyre::eyre};
use std::io::{self, Stderr};
use std::process::Command;

fn main() -> Result<()> {
    color_eyre::install()?;

    let aws_profiles = get_aws_profiles()?;
    let selected_profile = run_tui(aws_profiles)?;

    if let Some(selected_profile) = selected_profile
        && !selected_profile.is_empty()
    {
        println!("{}", selected_profile);
    }

    Ok(())
}

fn run_tui(profiles: Vec<Vec<String>>) -> Result<Option<String>> {
    let session = TerminalSession::enter()?;
    let backend = CrosstermBackend::new(io::stderr());
    let mut terminal = Terminal::new(backend)?;
    let result = App::default().with_profiles(profiles).run(&mut terminal);

    drop(terminal);
    session.restore()?;

    result
}

struct TerminalSession {
    restored: bool,
}

impl TerminalSession {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;

        if let Err(error) = execute!(io::stderr(), EnterAlternateScreen) {
            let _ = restore_terminal();
            return Err(error.into());
        }

        Ok(Self { restored: false })
    }

    fn restore(mut self) -> Result<()> {
        restore_terminal()?;
        self.restored = true;
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if !self.restored {
            let _ = restore_terminal();
        }
    }
}

fn restore_terminal() -> io::Result<()> {
    let raw_mode_result = disable_raw_mode();
    let screen_result = execute!(io::stderr(), LeaveAlternateScreen, Show);

    raw_mode_result?;
    screen_result
}

fn get_aws_profiles() -> Result<Vec<Vec<String>>> {
    let output = Command::new("aws")
        .arg("configure")
        .arg("list-profiles")
        .arg("--output=text")
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(eyre!("cmd exited with non-zero status code"))
            .with_section(move || stdout.trim().to_string().header("Stdout:"))
            .with_section(move || stderr.trim().to_string().header("Stderr:"));
    }

    let profiles = parse_aws_profiles(&stdout);

    if profiles.is_empty() {
        return Err(eyre!("no AWS profiles found"));
    }

    Ok(profiles)
}

fn parse_aws_profiles(stdout: &str) -> Vec<Vec<String>> {
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|profile| profile.split("--").map(str::to_owned).collect())
        .collect()
}

struct App {
    should_exit: bool,
    profile_ix: usize,
    profiles: Vec<Vec<String>>,
    selected_profile_parts: Vec<String>,
    displayed_profile_parts: Vec<String>,
    state: ListState,
}

impl Default for App {
    fn default() -> Self {
        Self {
            should_exit: false,
            profiles: vec![],
            profile_ix: 0,
            selected_profile_parts: vec![],
            displayed_profile_parts: vec![],
            state: ListState::default().with_selected(Some(0)),
        }
    }
}

impl App {
    fn with_profiles(mut self, profiles: Vec<Vec<String>>) -> Self {
        self.profiles = profiles;
        self.determine_profiles_to_display();
        self
    }

    fn run(mut self, terminal: &mut Terminal<CrosstermBackend<Stderr>>) -> Result<Option<String>> {
        while !self.should_exit {
            terminal.draw(|frame| frame.render_widget(&mut self, frame.area()))?;
            if let Some(key) = event::read()?.as_key_press_event() {
                self.handle_key(key);
            }
        }

        if self.selected_profile_parts.is_empty() {
            Ok(None)
        } else {
            Ok(Some(self.selected_profile_parts.join("--")))
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit(),
            KeyCode::Char('j') | KeyCode::Down => self.select_next(),
            KeyCode::Char('k') | KeyCode::Up => self.select_previous(),
            KeyCode::Char('g') | KeyCode::Home => self.select_first(),
            KeyCode::Char('G') | KeyCode::End => self.select_last(),
            KeyCode::Enter => self.select_profile(),
            _ => {}
        }
    }

    fn quit(&mut self) {
        self.displayed_profile_parts = vec![];
        self.selected_profile_parts = vec![];
        self.should_exit = true;
    }

    fn determine_profiles_to_display(&mut self) {
        // start empty
        self.displayed_profile_parts = vec![];
        self.profiles.iter().for_each(|profile| {
            let mut i = 0;
            let mut path_match = profile.len() > self.profile_ix;
            while i < self.profile_ix && i < profile.len() && path_match {
                if profile[i] != self.selected_profile_parts[i] {
                    path_match = false;
                    break;
                }
                i += 1;
            }
            if path_match {
                let profile_part = profile[self.profile_ix].clone();
                if !self.displayed_profile_parts.contains(&profile_part) {
                    self.displayed_profile_parts.push(profile_part)
                }
            }
        });
    }

    fn select_profile(&mut self) {
        if let Some(i) = self.state.selected() {
            self.selected_profile_parts
                .push(self.displayed_profile_parts[i].clone());
            self.profile_ix += 1;
            self.state = self.state.with_selected(Some(0));

            self.determine_profiles_to_display();

            if self.displayed_profile_parts.is_empty() {
                self.should_exit = true;
            }
        }
    }

    fn select_next(&mut self) {
        self.state.select_next();
    }
    fn select_previous(&mut self) {
        self.state.select_previous();
    }

    const fn select_first(&mut self) {
        self.state.select_first();
    }

    const fn select_last(&mut self) {
        self.state.select_last();
    }
}

impl Widget for &mut App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let title = Line::from(" AWSP ".bold());
        let instructions =
            Line::from(" ↑/k ↓/j move • g/G first/last • Enter select • q/Esc quit ");
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(title.centered())
            .title_bottom(instructions.centered());

        // Iterate through all elements in the `items` and stylize them.
        let items: Vec<ListItem> = self
            .displayed_profile_parts
            .iter()
            .map(|profile| ListItem::from(profile.to_string()))
            .collect();

        // Create a List from all list items and highlight the currently selected one
        let list = List::new(items)
            .block(block)
            .highlight_symbol("> ")
            .highlight_spacing(HighlightSpacing::Always);

        // We need to disambiguate this trait method as both `Widget` and `StatefulWidget` share the
        // same method name `render`.
        StatefulWidget::render(list, area, buf, &mut self.state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_profiles_and_ignores_blank_lines() {
        let profiles = parse_aws_profiles("personal\n\nwork--development\r\nwork--production\n");

        assert_eq!(
            profiles,
            vec![
                vec!["personal"],
                vec!["work", "development"],
                vec!["work", "production"],
            ]
        );
    }

    #[test]
    fn empty_output_has_no_profiles() {
        assert!(parse_aws_profiles("").is_empty());
        assert!(parse_aws_profiles("\n \r\n").is_empty());
    }

    #[test]
    fn quitting_discards_a_partial_selection() {
        let profiles = vec![vec!["work".to_owned(), "development".to_owned()]];
        let mut app = App::default().with_profiles(profiles);

        app.select_profile();
        app.quit();

        assert!(app.should_exit);
        assert!(app.selected_profile_parts.is_empty());
    }

    #[test]
    fn selects_a_nested_profile() {
        let profiles = vec![
            vec!["work".to_owned(), "development".to_owned()],
            vec!["work".to_owned(), "production".to_owned()],
        ];
        let mut app = App::default().with_profiles(profiles);

        app.select_profile();
        app.state.select(Some(1));
        app.select_profile();

        assert!(app.should_exit);
        assert_eq!(app.selected_profile_parts, vec!["work", "production"]);
    }
}
