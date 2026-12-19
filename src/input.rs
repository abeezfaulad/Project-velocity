use std::collections::HashSet;

use crossterm::event::{Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};

#[derive(Default)]
pub struct InputState {
    keys: HashSet<KeyCode>,
    pub mouse_cell: (u16, u16),
    pub firing: bool,
    pub reload_requested: bool,
    pub dash_requested: bool,
    pub restart_requested: bool,
    pub upgrade_choice: Option<u8>,
    pub weapon_delta: i8,
}

impl InputState {
    pub fn handle(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) => {
                if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release {
                    return false;
                }
                match key.kind {
                    KeyEventKind::Press | KeyEventKind::Repeat => {
                        self.keys.insert(key.code);
                        if key.kind == KeyEventKind::Press {
                            match key.code {
                                KeyCode::Char('r') | KeyCode::Char('R') => self.reload_requested = true,
                                KeyCode::Char(' ') => self.dash_requested = true,
                                KeyCode::Enter => self.restart_requested = true,
                                KeyCode::Char('1') => self.upgrade_choice = Some(1),
                                KeyCode::Char('2') => self.upgrade_choice = Some(2),
                                KeyCode::Char('3') => self.upgrade_choice = Some(3),
                                KeyCode::Char('q') | KeyCode::Char('Q') => self.weapon_delta -= 1,
                                KeyCode::Char('e') | KeyCode::Char('E') => self.weapon_delta += 1,
                                _ => {}
                            }
                        }
                    }
                    KeyEventKind::Release => { self.keys.remove(&key.code); }
                }
            }
            Event::Mouse(mouse) => {
                self.mouse_cell = (mouse.column, mouse.row);
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => self.firing = true,
                    MouseEventKind::Up(MouseButton::Left) => self.firing = false,
                    MouseEventKind::ScrollUp => self.weapon_delta += 1,
                    MouseEventKind::ScrollDown => self.weapon_delta -= 1,
                    _ => {}
                }
            }
            _ => {}
        }
        true
    }

    pub fn clear_commands(&mut self) {
        self.reload_requested = false;
        self.dash_requested = false;
        self.restart_requested = false;
        self.upgrade_choice = None;
        self.weapon_delta = 0;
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
    use crossterm::event::{KeyEvent, KeyModifiers, MouseEvent};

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

    #[test]
    fn reload_and_dash_are_one_shot_commands() {
        let mut input = InputState::default();
        input.handle(Event::Key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE)));
        input.handle(Event::Key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE)));
        assert!(input.reload_requested);
        assert!(input.dash_requested);
    }

    #[test]
    fn number_keys_select_boss_upgrade_choices() {
        let mut input = InputState::default();
        input.handle(Event::Key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE)));
        assert_eq!(input.upgrade_choice, Some(2));
        input.clear_commands();
        assert_eq!(input.upgrade_choice, None);
    }

    #[test]
    fn wheel_switches_weapon_direction() {
        let mut input = InputState::default();
        input.handle(Event::Mouse(MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: 4,
            row: 5,
            modifiers: KeyModifiers::NONE,
        }));
        assert_eq!(input.weapon_delta, 1);
    }
}
