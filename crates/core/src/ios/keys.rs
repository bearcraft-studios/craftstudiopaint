//! A keyboard's keys as the system gives them, on their way to the session.
//!
//! What the pen does depends on the modifier keys held (Ctrl or Command takes the object tool for the
//! moment, Space the hand), so one left over from a key long let go stops the pen from drawing. The
//! system names the modifier keys held with every key, but with a key's let-go it still names those
//! held when the key went down: Command let go before Z, or both at once, and Z's let-go says Command
//! again. So a key held is known by its own press and let-go alone, and what the system names with
//! another key counts as that one goes down, never as it is let go.

use std::sync::Arc;

use parking_lot::Mutex;

use super::key_name;
use crate::{HeldKeys, Session};

/// The modifier keys the system says are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct SystemModifiers {
    pub shift: bool,
    pub control: bool,
    pub option: bool,
    pub command: bool,
}

/// One key as it goes down or is let go.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SystemKey {
    /// Its number in the USB keyboards' table (`UIKeyboardHIDUsage`).
    pub usage: u32,
    /// What it types on the keyboard's own layout without the modifier keys.
    pub characters: String,
    /// The modifier keys the system names with it.
    pub with: SystemModifiers,
}

/// What a report of keys leaves the app to do.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct KeysTold {
    /// Whether the core took each key, in the order given; the others are the system's.
    pub taken: Vec<bool>,
    /// One of them did something: the interface is to be read again.
    pub changed: bool,
}

const SPACE: u32 = 0x2C;
/// The modifier keys, by their numbers: control, shift, option and command, the left ones first.
const FIRST: u32 = 0xE0;
const LAST: u32 = 0xE7;

/// The keys held that change what the pen does, a bit each: Space, and the eight modifier keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    /// Those that went down here and weren't let go.
    down: u16,
    /// The kinds of modifier key the system named with a key as it went down, while none of the kind
    /// went down here (it did so before the app had the keys): control, shift, option, command.
    named: u16,
}

/// Space's bit, after the modifier keys'.
const SPACE_BIT: u16 = 1 << 8;

/// The bit of the key `usage`, if it is one that is held.
fn bit(usage: u32) -> Option<u16> {
    match usage {
        SPACE => Some(SPACE_BIT),
        FIRST..=LAST => Some(1 << (usage - FIRST)),
        _ => None,
    }
}

/// The kinds named, a bit each in the modifier keys' own order.
fn kinds(m: SystemModifiers) -> u16 {
    [m.control, m.shift, m.option, m.command].iter().zip(0..).map(|(on, k)| u16::from(*on) << k).sum()
}

impl Held {
    /// The kinds held: a kind's left key, its right one, or named with another key.
    fn kinds(self) -> u16 {
        (self.down | self.down >> 4) & 0xF | self.named
    }

    /// As the session takes them: Command does what Ctrl does elsewhere.
    pub(super) fn keys(self) -> HeldKeys {
        let k = self.kinds();
        HeldKeys { space: self.down & SPACE_BIT != 0, shift: k & 2 != 0, ctrl: k & (1 | 8) != 0, alt: k & 4 != 0 }
    }

    /// The key with `bit` went down.
    fn goes_down(&mut self, bit: u16) {
        self.down |= bit;
    }

    /// The key with `bit` was let go: with neither of its kind down, the kind isn't held, whatever was
    /// named before.
    fn let_go(&mut self, bit: u16) {
        self.down &= !bit;
        if bit != SPACE_BIT {
            self.named &= !((bit | bit >> 4) & 0xF);
        }
    }

    /// The system names `named` as held with a key that goes down: a kind it doesn't name was let go
    /// where the app didn't see it, one the app doesn't know was held before it had the keys.
    /// (`fresh`: the kinds going down in the same report, which are held whatever is named.)
    fn named_with(&mut self, named: u16, fresh: u16) {
        let gone = !(named | fresh) & 0xF;
        self.down &= !(gone | gone << 4);
        self.named = named & !((self.down | self.down >> 4) & 0xF);
    }

    /// The system says only `named` are held as a finger or the Pencil lands: the others were let go.
    fn only(&mut self, named: u16) -> bool {
        let was = *self;
        let gone = !named & 0xF;
        self.down &= !(gone | gone << 4);
        self.named &= named;
        *self != was
    }
}

/// The keyboard's keys, handed on to a session.
#[derive(uniffi::Object)]
pub struct SystemKeyboard {
    session: Arc<Session>,
    pub(super) state: Mutex<State>,
}

#[derive(Debug, Default)]
pub(super) struct State {
    pub(super) held: Held,
    /// The system has named a modifier key held with a touch: from then on one it doesn't name isn't.
    touches_tell: bool,
}

impl SystemKeyboard {
    /// Changes what is held by `f`, and tells the session when it is something else for it.
    fn hold<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let (out, was, now) = {
            let mut st = self.state.lock();
            let was = st.held.keys();
            let out = f(&mut st);
            (out, was, st.held.keys())
        };
        if was != now {
            self.session.set_held_keys(now);
        }
        out
    }
}

#[uniffi::export]
impl SystemKeyboard {
    #[uniffi::constructor]
    pub fn new(session: Arc<Session>) -> Arc<SystemKeyboard> {
        Arc::new(SystemKeyboard { session, state: Mutex::new(State::default()) })
    }

    /// Keys went down, those of one report together (in no order).
    pub fn pressed(&self, keys: Vec<SystemKey>) -> KeysTold {
        // a field being typed in has the keys
        if self.session.typing() {
            return KeysTold { taken: vec![false; keys.len()], changed: false };
        }
        // the modifier keys first: the others are pressed with them
        let fresh = keys.iter().filter_map(|k| bit(k.usage)).fold(0, |m, b| m | b);
        self.hold(|st| st.held.goes_down(fresh));
        let fresh = Held { down: fresh, named: 0 }.kinds();
        let mut changed = false;
        let taken = keys.into_iter().map(|key| {
            if let Some(b) = bit(key.usage) {
                return b == SPACE_BIT;
            }
            let held = self.hold(|st| {
                st.held.named_with(kinds(key.with), fresh);
                st.held.keys()
            });
            let did = key_name(key.usage, key.characters)
                .is_some_and(|name| self.session.key(name, held.ctrl, held.shift, held.alt));
            changed |= did;
            did
        });
        let taken = taken.collect();
        KeysTold { taken, changed }
    }

    /// Keys were let go (or the system called them off), those of one report together.
    pub fn let_go(&self, keys: Vec<SystemKey>) -> KeysTold {
        let typing = self.session.typing();
        let mut changed = false;
        let taken = keys.into_iter().map(|key| {
            if let Some(b) = bit(key.usage) {
                self.hold(|st| st.held.let_go(b));
                return b == SPACE_BIT && !typing;
            }
            let did = !typing && key_name(key.usage, key.characters).is_some_and(|name| self.session.key_up(name));
            changed |= did;
            did
        });
        let taken = taken.collect();
        KeysTold { taken, changed }
    }

    /// A finger or the Pencil lands, the system naming `held` with it. A modifier key whose let-go never
    /// came (the system kept it for itself) mustn't change what it does: once the system has been seen
    /// to name them with a touch, those it doesn't name are let go.
    pub fn touched(&self, held: SystemModifiers) {
        let named = kinds(held);
        let gone = self.hold(|st| {
            st.touches_tell |= named & st.held.kinds() != 0;
            st.touches_tell && st.held.only(named)
        });
        if gone {
            log::info!("a key was held no more as a touch came: its let-go never reached the app");
        }
    }

    /// The keys are another app's now, or the system's: their let-go won't come here.
    pub fn forget(&self) {
        self.hold(|st| st.held = Held::default());
    }
}
