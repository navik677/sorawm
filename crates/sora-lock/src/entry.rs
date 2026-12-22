//! What has been typed so far and what happens to it.

use zeroize::{Zeroize, Zeroizing};

/// PAM refuses longer answers (`PAM_MAX_RESP_SIZE`, including the NUL).
const MAX_BYTES: usize = 511;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Checking,
    Wrong,
}

pub enum Key<'a> {
    Text(&'a str),
    Backspace,
    Clear,
    Submit,
}

pub struct Entry {
    /// Allocated once: growing would leave copies of the password behind.
    text: Zeroizing<String>,
    status: Status,
}

impl Entry {
    pub fn new() -> Self {
        Self {
            text: Zeroizing::new(String::with_capacity(MAX_BYTES)),
            status: Status::Idle,
        }
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// Returns the password when it has to be checked. Until `rejected` every
    /// further key is ignored.
    pub fn key(&mut self, key: Key) -> Option<Zeroizing<String>> {
        if self.status == Status::Checking {
            return None;
        }
        match key {
            Key::Text(text) => {
                let printable = !text.is_empty() && !text.chars().any(char::is_control);
                if printable && self.text.len() + text.len() <= MAX_BYTES {
                    self.text.push_str(text);
                    self.status = Status::Idle;
                }
            }
            Key::Backspace => {
                self.text.pop();
                self.status = Status::Idle;
            }
            Key::Clear => {
                self.text.zeroize();
                self.status = Status::Idle;
            }
            // An empty attempt would only count towards a lockout.
            Key::Submit if self.text.is_empty() => {}
            Key::Submit => {
                self.status = Status::Checking;
                return Some(std::mem::replace(
                    &mut self.text,
                    Zeroizing::new(String::with_capacity(MAX_BYTES)),
                ));
            }
        }
        None
    }

    pub fn rejected(&mut self) {
        self.status = Status::Wrong;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_editing_and_submitting() {
        let mut entry = Entry::new();
        for text in ["a", "ї", "", "\u{8}", "é"] {
            assert!(entry.key(Key::Text(text)).is_none());
        }
        assert_eq!(entry.len(), 3, "control characters are not text");
        entry.key(Key::Backspace);
        assert_eq!(entry.key(Key::Submit).unwrap().as_str(), "aї");
        assert_eq!(entry.status(), Status::Checking);
        assert_eq!(entry.len(), 0);
    }

    #[test]
    fn empty_password_is_never_checked() {
        let mut entry = Entry::new();
        assert!(entry.key(Key::Submit).is_none());
        entry.key(Key::Text("a"));
        entry.key(Key::Clear);
        entry.key(Key::Backspace);
        assert!(entry.key(Key::Submit).is_none());
        assert_eq!(entry.status(), Status::Idle);
    }

    #[test]
    fn keys_are_ignored_while_checking() {
        let mut entry = Entry::new();
        entry.key(Key::Text("a"));
        entry.key(Key::Submit);
        entry.key(Key::Text("b"));
        assert!(entry.key(Key::Submit).is_none());
        assert_eq!(entry.len(), 0);

        entry.rejected();
        assert_eq!(entry.status(), Status::Wrong);
        entry.key(Key::Text("c"));
        assert_eq!((entry.len(), entry.status()), (1, Status::Idle));
    }

    #[test]
    fn length_is_limited_without_reallocating() {
        let mut entry = Entry::new();
        let before = entry.text.as_ptr();
        for _ in 0..2000 {
            entry.key(Key::Text("ї"));
        }
        assert_eq!(entry.len(), MAX_BYTES / 2);
        assert_eq!(entry.text.as_ptr(), before);
    }
}
