use std::collections::HashSet;

use crossterm::event::{Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};

#[derive(Default)]
pub struct InputState {
    keys: HashSet<KeyCode>,
    pub mouse_cell: (u16, u16),
    pub firing: bool,
}

impl InputState {
    pub fn handle(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) => {
                if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release {
                    return false;
                }
                match key.kind {
                    KeyEventKind::Press | KeyEventKind::Repeat => { self.keys.insert(key.code); }
                    KeyEventKind::Release => { self.keys.remove(&key.code); }
                }
            }
            Event::Mouse(mouse) => {
                self.mouse_cell = (mouse.column, mouse.row);
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => self.firing = true,
                    MouseEventKind::Up(MouseButton::Left) => self.firing = false,
                    _ => {}
                }
            }
            _ => {}
        }
        true
    }

    pub fn axis(&self) -> glam::Vec2 {
        let mut v = glam::Vec2::ZERO;
        if self.keys.contains(&KeyCode::Char('w')) || self.keys.contains(&KeyCode::Up) { v.y -= 1.0; }
        if self.keys.contains(&KeyCode::Char('s')) || self.keys.contains(&KeyCode::Down) { v.y += 1.0; }
        if self.keys.contains(&KeyCode::Char('a')) || self.keys.contains(&KeyCode::Left) { v.x -= 1.0; }
        if self.keys.contains(&KeyCode::Char('d')) || self.keys.contains(&KeyCode::Right) { v.x += 1.0; }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyEvent, KeyModifiers};

    #[test]
    fn movement_keys_are_normalized_by_the_game_not_input() {
        let mut input = InputState::default();
        input.handle(Event::Key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE)));
        input.handle(Event::Key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE)));
        assert_eq!(input.axis(), glam::Vec2::new(1.0, -1.0));
    }

    #[test]
    fn escape_requests_exit() {
        let mut input = InputState::default();
        assert!(!input.handle(Event::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))));
    }
}
