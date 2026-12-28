//! Reads game controllers from the kernel's joystick devices, `/dev/input/js*`.
use std::{
    fs::{self, File},
    io::{ErrorKind, Read},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Enter,
    Escape,
    Up,
    Down,
    Left,
    Right,
    PreviousView,
    NextView,
    /// How far the right stick is pushed down, from -1 to 1.
    Scroll(f32),
}

const O_NONBLOCK: i32 = 0o4000;
/// How often to look for a new controller.
pub const SCAN_TIME: Duration = Duration::from_secs(2);
const HOLD_TIME: Duration = Duration::from_millis(400);
const REPEAT_TIME: Duration = Duration::from_millis(110);
const ECHO_TIME: Duration = Duration::from_millis(150);

/// The axes and buttons that Xbox and PlayStation controllers share.
/// shortcut: other layouts are not remapped, read SDL's controller database if users need them
#[derive(Default)]
struct Pad {
    axes: [i32; 8],
    /// Axes that rest in the middle. A trigger rests at one end, which is not a push.
    centered: [bool; 8],
    held: Option<(Press, Instant)>,
}

impl Pad {
    /// Takes one `js_event`: time (4 bytes), value (2), type (1), number (1).
    fn read(&mut self, event: [u8; 8], now: Instant) -> Option<Press> {
        let value = i32::from(i16::from_ne_bytes([event[4], event[5]]));
        let number = usize::from(event[7]);
        let first = event[6] & 0x80 != 0;
        match event[6] & 0x7f {
            1 if value == 1 && !first => match number {
                0 => Some(Press::Enter),
                1 => Some(Press::Escape),
                4 => Some(Press::PreviousView),
                5 => Some(Press::NextView),
                _ => None,
            },
            2 if number < self.axes.len() => {
                if first {
                    self.centered[number] = value.abs() < 12000;
                }
                self.axes[number] = value;
                let old = self.held.map(|(press, _)| press);
                let press = self.direction(old);
                if press != old {
                    self.held = press.map(|press| (press, now + HOLD_TIME));
                    return press.filter(|_| !first);
                }
                None
            }
            _ => None,
        }
    }

    fn axis(&self, number: usize) -> i32 {
        if self.centered[number] { self.axes[number] } else { 0 }
    }

    /// Where the directional buttons or the left stick point.
    fn direction(&self, old: Option<Press>) -> Option<Press> {
        // A stick that trembles at the edge must not press again and again.
        let pushed = |value: i32, press| (value > if old == Some(press) { 14000 } else { 22000 }).then_some(press);
        [(7, 6), (1, 0)].into_iter().find_map(|(y, x)| {
            let (x, y) = (self.axis(x), self.axis(y));
            pushed(-y, Press::Up)
                .or_else(|| pushed(y, Press::Down))
                .or_else(|| pushed(-x, Press::Left))
                .or_else(|| pushed(x, Press::Right))
        })
    }

    /// What a direction or the right stick does while it is held.
    fn hold(&mut self, now: Instant) -> Vec<Press> {
        let mut presses = Vec::new();
        if let Some((press, next)) = &mut self.held
            && now >= *next
        {
            *next = now + REPEAT_TIME;
            presses.push(*press);
        }
        if self.axis(4).abs() > 8000 {
            presses.push(Press::Scroll(self.axis(4) as f32 / 32768.));
        }
        presses
    }
}

/// Every connected controller.
#[derive(Default)]
pub struct Pads {
    open: Vec<(PathBuf, File, Pad)>,
    scanned: Option<Instant>,
    echo: Echo<PathBuf>,
}

impl Pads {
    pub fn connected(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn poll(&mut self, now: Instant) -> Vec<Press> {
        if self.scanned.is_none_or(|last| now - last >= SCAN_TIME) {
            self.scanned = Some(now);
            self.scan();
        }
        let mut presses = Vec::new();
        let echo = &mut self.echo;
        self.open.retain_mut(|(path, file, pad)| {
            let mut add = |press: Press| {
                if matches!(press, Press::Scroll(_)) || !echo.repeats(path, press, now) {
                    presses.push(press);
                }
            };
            let mut event = [0; 8];
            let connected = loop {
                match file.read(&mut event) {
                    Ok(8) => pad.read(event, now).into_iter().for_each(&mut add),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break true,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    _ => break false,
                }
            };
            pad.hold(now).into_iter().for_each(add);
            connected
        });
        presses
    }

    fn scan(&mut self) {
        for entry in fs::read_dir("/dev/input").into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if !name.to_string_lossy().starts_with("js") || self.open.iter().any(|(known, ..)| *known == path) {
                continue;
            }
            if let Ok(file) = File::options().read(true).custom_flags(O_NONBLOCK).open(&path) {
                self.open.push((path, file, Pad::default()));
            }
        }
    }
}

/// Finds a press that arrives twice: Steam can pass on a real controller as a second,
/// virtual one, and as keys. Twice "Enter" would also confirm a question.
pub struct Echo<S> {
    last: Option<(S, Press, Instant)>,
}

impl<S> Default for Echo<S> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<S: Clone + PartialEq> Echo<S> {
    pub fn repeats(&mut self, source: &S, press: Press, now: Instant) -> bool {
        if let Some((from, last, at)) = &self.last
            && from != source
            && *last == press
            && now - *at < ECHO_TIME
        {
            return true;
        }
        self.last = Some((source.clone(), press, now));
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: u8, number: u8, value: i16) -> [u8; 8] {
        let [low, high] = value.to_ne_bytes();
        [0, 0, 0, 0, low, high, kind, number]
    }

    #[test]
    fn reads_buttons_directions_and_holds() {
        let (mut pad, now) = (Pad::default(), Instant::now());
        for axis in 0..8 {
            let rest = if axis == 2 || axis == 5 { -32767 } else { 0 };
            assert_eq!(pad.read(event(0x82, axis, rest), now), None);
        }
        assert_eq!(pad.read(event(0x81, 0, 1), now), None, "the state at the start is not a press");
        assert_eq!(pad.read(event(1, 0, 1), now), Some(Press::Enter));
        assert_eq!(pad.read(event(1, 0, 0), now), None);

        assert_eq!(pad.read(event(2, 7, 32767), now), Some(Press::Down));
        assert_eq!(pad.hold(now), []);
        assert_eq!(pad.hold(now + HOLD_TIME), [Press::Down]);
        assert_eq!(pad.hold(now + HOLD_TIME), []);
        assert_eq!(pad.read(event(2, 7, 0), now), None);
        assert_eq!(pad.hold(now + HOLD_TIME * 9), []);

        assert_eq!(pad.read(event(2, 0, -23000), now), Some(Press::Left));
        assert_eq!(pad.read(event(2, 0, -20000), now), None);
        assert_eq!(pad.read(event(2, 0, -23000), now), None, "a trembling stick presses once");
        pad.read(event(2, 0, 0), now);
        pad.read(event(2, 4, 32767), now);
        assert!(matches!(pad.hold(now)[..], [Press::Scroll(down)] if down > 0.9));
    }

    /// Every kind and number with the values at the edges, then every value of every axis.
    #[test]
    fn no_event_panics() {
        let (mut pad, now) = (Pad::default(), Instant::now());
        for kind in 0..=u8::MAX {
            for number in 0..=u8::MAX {
                for value in [i16::MIN, -1, 0, 1, i16::MAX] {
                    pad.read(event(kind, number, value), now);
                    pad.hold(now + HOLD_TIME);
                }
            }
        }
        for number in 0..8 {
            for kind in [0x82, 2] {
                for value in i16::MIN..=i16::MAX {
                    pad.read(event(kind, number, value), now);
                    pad.hold(now + HOLD_TIME);
                }
            }
        }
    }

    #[test]
    fn a_trigger_in_place_of_a_stick_does_nothing() {
        let (mut pad, now) = (Pad::default(), Instant::now());
        pad.read(event(0x82, 4, -32767), now);
        assert_eq!(pad.hold(now), []);
    }

    #[test]
    fn one_press_from_two_sources_counts_once() {
        let (mut echo, now) = (Echo::default(), Instant::now());
        assert!(!echo.repeats(&1, Press::Enter, now));
        assert!(echo.repeats(&2, Press::Enter, now));
        assert!(!echo.repeats(&1, Press::Enter, now), "a fast second press is real");
        assert!(!echo.repeats(&2, Press::Escape, now));
        assert!(!echo.repeats(&1, Press::Escape, now + ECHO_TIME));
    }
}
