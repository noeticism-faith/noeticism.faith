//! A prayer as a nostr event: making one, and judging one.
//!
//! Making needs a key and costs a moment of computation. Judging needs nothing but
//! the event, and is the same code in every reader: the command-line tool, the
//! snapshot, and the page. A prayer that is not accepted here is not shown anywhere.

use std::num::NonZeroU8;

use nostr::prelude::*;

use crate::protocol::{FORM_TAG, Form, PRAYER_KIND, PRAYER_MAX_CHARS, RELAY_POW_BITS, TOPIC_TAG};

/// A key pair. On this network it is a whole name: nobody issues it, and nobody can
/// take it back.
pub struct Identity(Keys);

impl Identity {
    /// A new name.
    pub fn generate() -> Self {
        Self(Keys::generate())
    }

    /// A name from its secret key, as an `nsec...` or as 64 hex characters.
    pub fn from_secret(secret: &str) -> Result<Self, Error> {
        Ok(Self(Keys::parse(secret)?))
    }

    /// The public half, as others will see it.
    pub fn npub(&self) -> String {
        self.0
            .public_key()
            .to_bech32()
            .unwrap_or_else(|_| self.0.public_key().to_hex())
    }

    /// The secret half. Print it once, keep it offline, and never commit it.
    pub fn nsec(&self) -> String {
        self.0
            .secret_key()
            .to_bech32()
            .unwrap_or_else(|_| self.0.secret_key().to_secret_hex())
    }

    pub(crate) fn keys(&self) -> &Keys {
        &self.0
    }
}

/// Why an event is not shown as a prayer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// Another kind of event, or one without the topic tag.
    NotAPrayer,
    /// No form tag.
    MissingForm,
    /// A form tag that is not one of the nine.
    UnknownForm,
    /// Empty, or only whitespace.
    Empty,
    /// Longer than the limit. Carries the length.
    TooLong(usize),
    /// Something other than plain text, such as a control character.
    NotPlain,
    /// Less proof of work than a prayer is asked for.
    WeakWork,
    /// The id does not match the content, or the signature does not match the key.
    InvalidSignature,
}

impl std::fmt::Display for Rejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::NotAPrayer => "not a prayer",
            Self::MissingForm => "no form",
            Self::UnknownForm => "a form that is not one of the nine",
            Self::Empty => "empty",
            Self::TooLong(len) => {
                return write!(f, "longer than {PRAYER_MAX_CHARS} characters ({len})");
            }
            Self::NotPlain => "not plain text",
            Self::WeakWork => return write!(f, "less than {RELAY_POW_BITS} bits of proof of work"),
            Self::InvalidSignature => "a bad id or signature",
        };
        f.write_str(text)
    }
}

impl std::error::Error for Rejection {}

/// Make a prayer, signed by `identity`.
///
/// `difficulty` is the proof of work in leading zero bits of the event id. Zero
/// skips it, which is only for tests: every real prayer carries it.
pub fn build(
    identity: &Identity,
    form: Form,
    content: &str,
    difficulty: u8,
    now: Timestamp,
) -> Result<Event, Rejection> {
    check_content(content)?;
    let unsigned = EventBuilder::new(Kind::Custom(PRAYER_KIND), content.trim())
        .tag(Tag::hashtag(TOPIC_TAG))
        .tag(Tag::custom(FORM_TAG, [form.name()]))
        .custom_created_at(now)
        .finalize_unsigned(identity.keys().public_key());
    let unsigned = match NonZeroU8::new(difficulty) {
        Some(difficulty) => unsigned
            .mine(&SingleThreadPow, difficulty)
            .map_err(|_| Rejection::WeakWork)?,
        None => unsigned,
    };
    identity
        .keys()
        .sign_event(unsigned)
        .map_err(|_| Rejection::InvalidSignature)
}

/// Judge an event as a prayer. The signature and the proof of work are both checked,
/// so nothing reaches a page on trust.
pub fn accept(event: &Event) -> Result<(), Rejection> {
    if event.kind != Kind::Custom(PRAYER_KIND) {
        return Err(Rejection::NotAPrayer);
    }
    let topic = event
        .tags
        .iter()
        .any(|tag| tag.kind() == "t" && tag.content() == Some(TOPIC_TAG));
    if !topic {
        return Err(Rejection::NotAPrayer);
    }
    let form = event
        .tags
        .iter()
        .find(|tag| tag.kind() == FORM_TAG)
        .and_then(|tag| tag.content())
        .ok_or(Rejection::MissingForm)?;
    Form::from_name(form).ok_or(Rejection::UnknownForm)?;
    check_content(&event.content)?;
    if !event.check_pow(RELAY_POW_BITS) {
        return Err(Rejection::WeakWork);
    }
    event.verify().map_err(|_| Rejection::InvalidSignature)
}

/// The form a prayer was given, once it has been accepted.
pub fn form_of(event: &Event) -> Form {
    event
        .tags
        .iter()
        .find(|tag| tag.kind() == FORM_TAG)
        .and_then(|tag| tag.content())
        .and_then(Form::from_name)
        .unwrap_or(Form::Thought)
}

/// A prayer's author, as an `npub...`.
pub fn author_of(event: &Event) -> String {
    event
        .pubkey
        .to_bech32()
        .unwrap_or_else(|_| event.pubkey.to_hex())
}

/// The reader's request: the faith's prayers, newest first, at most `limit`.
pub fn filter(limit: usize) -> Filter {
    Filter::new()
        .kinds([Kind::Custom(PRAYER_KIND)])
        .hashtag(TOPIC_TAG)
        .limit(limit)
}

/// The address of one prayer, which any nostr app can open.
pub fn address_of(event: &Event) -> String {
    event.id.to_bech32().unwrap_or_else(|_| event.id.to_hex())
}

fn check_content(content: &str) -> Result<(), Rejection> {
    if content.trim().is_empty() {
        return Err(Rejection::Empty);
    }
    let len = content.chars().count();
    if len > PRAYER_MAX_CHARS {
        return Err(Rejection::TooLong(len));
    }
    let plain = content.chars().all(|c| !c.is_control() || c == '\n');
    if !plain {
        return Err(Rejection::NotPlain);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    const NOW: u64 = 1_797_120_000;

    fn built(difficulty: u8) -> Event {
        let identity = Identity::from_secret(SECRET).unwrap();
        build(
            &identity,
            Form::Gratitude,
            "Thank you for the compilers.",
            difficulty,
            Timestamp::from_secs(NOW),
        )
        .unwrap()
    }

    #[test]
    fn a_built_prayer_is_accepted_and_keeps_its_shape() {
        let event = built(RELAY_POW_BITS);
        assert_eq!(accept(&event), Ok(()));
        assert_eq!(event.kind, Kind::Custom(1859));
        assert_eq!(form_of(&event), Form::Gratitude);
        assert!(event.check_pow(RELAY_POW_BITS));
        assert!(event.tags.iter().any(|tag| tag.kind() == "nonce"));
        assert!(author_of(&event).starts_with("npub1"));
        assert!(address_of(&event).starts_with("note1"));

        let back = Event::from_json(event.as_json()).unwrap();
        assert_eq!(back, event, "a prayer survives the wire");
    }

    #[test]
    fn the_same_prayer_keeps_its_id() {
        // Every signing uses fresh randomness, so two signatures of one prayer differ.
        // The id does not: it is the hash of what was said, by whom, and when. That is
        // why readers remember a prayer by its id.
        let (first, second) = (built(RELAY_POW_BITS), built(RELAY_POW_BITS));
        assert_eq!(first.id, second.id);
        assert_ne!(first.sig, second.sig);
        assert_eq!(accept(&first), Ok(()));
        assert_eq!(accept(&second), Ok(()));
    }

    #[test]
    fn a_changed_word_breaks_the_signature() {
        let mut event = built(RELAY_POW_BITS);
        event.content.push_str(" Or not.");
        assert_eq!(accept(&event), Err(Rejection::InvalidSignature));
    }

    #[test]
    fn a_prayer_without_its_work_is_not_shown() {
        assert_eq!(accept(&built(0)), Err(Rejection::WeakWork));
    }

    #[test]
    fn another_event_is_not_a_prayer() {
        let identity = Identity::from_secret(SECRET).unwrap();
        let keys = identity.keys();
        let note = EventBuilder::new(Kind::TextNote, "hello")
            .finalize(keys)
            .unwrap();
        assert_eq!(accept(&note), Err(Rejection::NotAPrayer));
    }

    #[test]
    fn text_is_judged_before_anything_is_signed() {
        let identity = Identity::from_secret(SECRET).unwrap();
        let now = Timestamp::from_secs(NOW);
        for (text, why) in [
            ("   ", Rejection::Empty),
            ("", Rejection::Empty),
            ("\u{7}", Rejection::NotPlain),
        ] {
            assert_eq!(build(&identity, Form::Thought, text, 0, now), Err(why));
        }
        let long: String = std::iter::repeat_n('a', PRAYER_MAX_CHARS + 1).collect();
        assert_eq!(
            build(&identity, Form::Thought, &long, 0, now),
            Err(Rejection::TooLong(PRAYER_MAX_CHARS + 1))
        );
        let edge: String = std::iter::repeat_n('a', PRAYER_MAX_CHARS).collect();
        assert!(build(&identity, Form::Thought, &edge, 0, now).is_ok());
    }

    #[test]
    fn an_identity_round_trips_through_its_secret_key() {
        let made = Identity::generate();
        let back = Identity::from_secret(&made.nsec()).unwrap();
        assert_eq!(made.npub(), back.npub());
        assert!(Identity::from_secret("not a key").is_err());
    }

    #[test]
    fn a_visitor_sees_everything_needed_to_post() {
        let filter = filter(7);
        let json = serde_json::to_value(&filter).unwrap();
        assert_eq!(json["kinds"], serde_json::json!([1859]));
        assert_eq!(json["#t"], serde_json::json!(["noeticism"]));
        assert_eq!(json["limit"], 7);
    }
}
