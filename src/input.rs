use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, ModifierKeyCode};
use gilrs::{Axis, Button, EventType, Gilrs};
use std::collections::HashMap;
use std::time::{Duration, Instant};


#[derive(Default, Clone, Debug)]
pub struct InputState {
    pub left: bool,
    pub right: bool,
    pub down: bool,
    pub run: bool,
    pub jump_held: bool,
    pub jump_pressed: bool,
    pub restart_pressed: bool,
    pub quit_pressed: bool,
    pub active_gamepad: Option<String>,
}

pub struct InputManager {
    gilrs: Option<Gilrs>,
    gp_left: bool,
    gp_right: bool,
    gp_down: bool,
    gp_run: bool,
    gp_jump: bool,
    gp_jump_prev: bool,
    // Keyboard fallback timers (terminals don't reliably send KeyUp without Kitty protocol)
    key_timers: HashMap<KeyCode, Instant>,
    key_jump_prev: bool,
}

impl InputManager {
    pub fn new() -> Self {
        let gilrs = Gilrs::new().ok();
        Self {
            gilrs,
            gp_left: false,
            gp_right: false,
            gp_down: false,
            gp_run: false,
            gp_jump: false,
            gp_jump_prev: false,
            key_timers: HashMap::new(),
            key_jump_prev: false,
        }
    }

    pub fn poll(&mut self) -> InputState {
        let mut state = InputState::default();
        let now = Instant::now();

        // 1. Poll Gamepad (First-class, true press & release)
        if let Some(gilrs) = &mut self.gilrs {
            while let Some(gilrs::Event { id, event, .. }) = gilrs.next_event() {
                let gp = gilrs.gamepad(id);
                state.active_gamepad = Some(gp.name().to_string());

                match event {
                    EventType::ButtonPressed(btn, _) => match btn {
                        Button::South => self.gp_jump = true,
                        Button::West | Button::East => self.gp_run = true,
                        Button::DPadLeft => self.gp_left = true,
                        Button::DPadRight => self.gp_right = true,
                        Button::DPadDown => self.gp_down = true,
                        Button::Start => state.restart_pressed = true,
                        Button::Select => state.quit_pressed = true,
                        _ => {}
                    },
                    EventType::ButtonReleased(btn, _) => match btn {
                        Button::South => self.gp_jump = false,
                        Button::West | Button::East => self.gp_run = false,
                        Button::DPadLeft => self.gp_left = false,
                        Button::DPadRight => self.gp_right = false,
                        Button::DPadDown => self.gp_down = false,
                        _ => {}
                    },
                    EventType::AxisChanged(Axis::LeftStickX, val, _) => {
                        self.gp_left = val < -0.35;
                        self.gp_right = val > 0.35;
                    }
                    EventType::AxisChanged(Axis::LeftStickY, val, _) => {
                        self.gp_down = val < -0.5;
                    }
                    _ => {}
                }
            }

            if state.active_gamepad.is_none() {
                if let Some((_, gp)) = gilrs.gamepads().next() {
                    state.active_gamepad = Some(gp.name().to_string());
                }
            }
        }

        // 2. Poll Keyboard Fallback
        while event::poll(Duration::from_millis(0)).unwrap_or(false) {
            if let Ok(Event::Key(key)) = event::read() {
                if key.kind == KeyEventKind::Release {
                    self.key_timers.remove(&key.code);
                } else {
                    match key.code {
                        KeyCode::Esc | KeyCode::Char('q') => state.quit_pressed = true,
                        KeyCode::Char('r') => state.restart_pressed = true,
                        code => {
                            if key.modifiers.contains(KeyModifiers::SHIFT) {
                                self.key_timers.insert(KeyCode::Char('z'), now);
                            }
                            self.key_timers.insert(code, now);
                        }
                    }
                }
            }
        }

        // Expire held keys if no repeat/press arrived recently
        let hold_window = Duration::from_millis(140);
        self.key_timers
            .retain(|_, t| now.duration_since(*t) < hold_window);

        let kb_left = self.key_timers.contains_key(&KeyCode::Left)
            || self.key_timers.contains_key(&KeyCode::Char('a'));
        let kb_right = self.key_timers.contains_key(&KeyCode::Right)
            || self.key_timers.contains_key(&KeyCode::Char('d'));
        let kb_down = self.key_timers.contains_key(&KeyCode::Down)
            || self.key_timers.contains_key(&KeyCode::Char('s'));
        let kb_run = self.key_timers.contains_key(&KeyCode::Char('z'))
            || self.key_timers.contains_key(&KeyCode::Modifier(ModifierKeyCode::LeftShift))
            || self.key_timers.contains_key(&KeyCode::Modifier(ModifierKeyCode::RightShift));
        let kb_jump = self.key_timers.contains_key(&KeyCode::Char(' '))
            || self.key_timers.contains_key(&KeyCode::Char('x'))
            || self.key_timers.contains_key(&KeyCode::Up)
            || self.key_timers.contains_key(&KeyCode::Char('w'));

        state.left = self.gp_left || kb_left;
        state.right = self.gp_right || kb_right;
        state.down = self.gp_down || kb_down;
        state.run = self.gp_run || kb_run;

        state.jump_held = self.gp_jump || kb_jump;
        let gp_just_pressed = self.gp_jump && !self.gp_jump_prev;
        let kb_just_pressed = kb_jump && !self.key_jump_prev;
        state.jump_pressed = gp_just_pressed || kb_just_pressed;

        self.gp_jump_prev = self.gp_jump;
        self.key_jump_prev = kb_jump;

        state
    }
}