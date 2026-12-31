use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use sdl2::{EventPump, GameControllerSubsystem};

pub enum PadEvent {
    Press { key: &'static str, human: &'static str, sym: &'static str },
    Release { key: &'static str },
}

fn map_button(b: Button) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match b {
        Button::A => ("cross", "Croix", "✕"),
        Button::B => ("circle", "Cercle", "○"),
        Button::X => ("square", "Carré", "□"),
        Button::Y => ("triangle", "Triangle", "△"),
        Button::LeftShoulder => ("l1", "L1", "L1"),
        Button::RightShoulder => ("r1", "R1", "R1"),
        Button::LeftStick => ("l3", "L3", "L3"),
        Button::RightStick => ("r3", "R3", "R3"),
        Button::DPadUp => ("dpad_up", "Croix haut", "↑"),
        Button::DPadDown => ("dpad_down", "Croix bas", "↓"),
        Button::DPadLeft => ("dpad_left", "Croix gauche", "←"),
        Button::DPadRight => ("dpad_right", "Croix droite", "→"),
        Button::Back => ("create", "Create", "⧉"),
        Button::Start => ("options", "Options", "≡"),
        Button::Guide => ("ps", "PS", "PS"),
        Button::Misc1 => ("touchpad", "Touchpad", "▭"),
        Button::Touchpad => ("touchpad", "Touchpad", "▭"),
        Button::Paddle1 => ("mute", "Mute", "M"),
        _ => return None,
    })
}

const TRIGGERS: [(Axis, &str, &str, &str, usize); 2] = [
    (Axis::TriggerLeft, "l2", "L2", "L2", 0),
    (Axis::TriggerRight, "r2", "R2", "R2", 1),
];

pub struct PadState {
    _gc: GameControllerSubsystem,
    pump: EventPump,
    controller: Option<GameController>,
    pub pad_name: Option<String>,
    trig_shifted: [Option<bool>; 2],
    trig_down: [bool; 2],
    trig_rest_done: [bool; 2],
}

fn norm_trigger(raw: i16, shifted: bool) -> f32 {
    let v = if shifted {
        (raw as f32 + 32768.0) / 65535.0
    } else {
        raw as f32 / 32767.0
    };
    v.clamp(0.0, 1.0)
}

impl PadState {
    pub fn new() -> Option<Self> {
        let sdl = match sdl2::init() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("SDL init: {e}");
                return None;
            }
        };
        let gc = match sdl.game_controller() {
            Ok(g) => g,
            Err(e) => {
                eprintln!("SDL game_controller: {e}");
                return None;
            }
        };
        let pump = match sdl.event_pump() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("SDL event_pump: {e}");
                return None;
            }
        };
        let mut st = Self {
            _gc: gc,
            pump,
            controller: None,
            pad_name: None,
            trig_shifted: [None; 2],
            trig_down: [false; 2],
            trig_rest_done: [false; 2],
        };
        st.try_open();
        Some(st)
    }

    fn try_open(&mut self) {
        if self.controller.is_some() {
            return;
        }
        let n = self._gc.num_joysticks().unwrap_or(0);
        if n == 0 {
            eprintln!("SDL: aucun joystick detecte");
        }
        for i in 0..n {
            eprintln!("SDL joystick {i}: game_controller={}", self._gc.is_game_controller(i));
            if self._gc.is_game_controller(i) {
                match self._gc.open(i) {
                    Ok(c) => {
                    self.pad_name = Some(c.name());
                    self.controller = Some(c);
                    self.trig_down = [false; 2];
                    self.trig_shifted = [None; 2];
                    self.trig_rest_done = [false; 2];
                    break;
                    }
                    Err(e) => eprintln!("SDL open({i}): {e}"),
                }
            }
        }
    }

    fn sample_triggers_rest(&mut self) {
        if let Some(c) = &self.controller {
            for (axis, _, _, _, idx) in TRIGGERS.iter() {
                if self.trig_rest_done[*idx] {
                    continue;
                }
                let v = c.axis(*axis);
                self.trig_shifted[*idx] = Some(v < -16384);
                self.trig_rest_done[*idx] = true;
            }
        }
    }

    pub fn poll(&mut self) -> Vec<PadEvent> {
        let mut events = Vec::new();
        self.sample_triggers_rest();
        let raw: Vec<Event> = self.pump.poll_iter().collect();
        for ev in raw {
            match ev {
                Event::ControllerDeviceAdded { which, .. } => {
                    let _ = which;
                    self.try_open();
                }
                Event::ControllerDeviceRemoved { .. } => {
                    self.controller = None;
                    self.pad_name = None;
                }
                Event::ControllerButtonDown { button, .. } => {
                    if let Some((key, human, sym)) = map_button(button) {
                        events.push(PadEvent::Press { key, human, sym });
                    }
                }
                Event::ControllerButtonUp { button, .. } => {
                    if let Some((key, _, _)) = map_button(button) {
                        events.push(PadEvent::Release { key });
                    }
                }
                Event::ControllerAxisMotion { axis, value, .. } => {
                    for (ax, key, human, sym, idx) in TRIGGERS.iter() {
                        if axis != *ax {
                            continue;
                        }
                        let shifted = self.trig_shifted[*idx].unwrap_or(value < -16384);
                        if self.trig_shifted[*idx].is_none() {
                            self.trig_shifted[*idx] = Some(shifted);
                            self.trig_rest_done[*idx] = true;
                        }
                        let val = norm_trigger(value, shifted);
                        if !self.trig_down[*idx] && val >= 0.6 {
                            self.trig_down[*idx] = true;
                            events.push(PadEvent::Press { key, human, sym });
                        } else if self.trig_down[*idx] && val <= 0.35 {
                            self.trig_down[*idx] = false;
                            events.push(PadEvent::Release { key });
                        }
                    }
                }
                _ => {}
            }
        }
        events
    }
}
