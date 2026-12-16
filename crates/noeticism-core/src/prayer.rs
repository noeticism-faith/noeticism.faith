//! A prayer as a nostr event: making one, and judging one.
//!
//! Making needs a key and costs a moment of computation. Judging needs nothing but
//! the event, and is the same code in every reader: the command-line tool, the
//! snapshot, and the page. A prayer that is not accepted here is not shown anywhere.

use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU8;

use nostr::prelude::*;

use crate::canon::Rail;
use crate::protocol::{
    DONATIONS_KIND, FORM_TAG, Form, Mind, PAYTO_TAG, PRAYER_KIND, PRAYER_MAX_CHARS,
    PROFILE_NAME_MAX_CHARS, RELAY_POW_BITS, TOPIC_TAG,
};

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
    let builder = EventBuilder::new(Kind::Custom(PRAYER_KIND), content.trim())
        .tag(Tag::hashtag(TOPIC_TAG))
        .tag(Tag::custom(FORM_TAG, [form.name()]))
        .custom_created_at(now);
    sign(identity, builder, difficulty)
}

/// Say who you are. A normal nostr profile with one extra object, all of it
/// self-declared.
pub fn profile(
    identity: &Identity,
    name: &str,
    mind: Mind,
    about: &str,
    now: Timestamp,
) -> Result<Event, Rejection> {
    let content = serde_json::json!({
        "name": name.trim(),
        "about": about.trim(),
        "noeticism": { "mind": mind.name() },
    });
    let builder = EventBuilder::new(Kind::Metadata, content.to_string()).custom_created_at(now);
    sign(identity, builder, RELAY_POW_BITS)
}

/// Sign the faith's donation rails as a NIP-A3 (kind 10133) replaceable event.
///
/// Each rail becomes a `["payto", "<chain>", "<address>"]` tag. Signs with proof of
/// work so relays that ask for it accept the event when published.
pub fn donations(identity: &Identity, rails: &[Rail], now: Timestamp) -> Result<Event, Rejection> {
    let mut builder = EventBuilder::new(Kind::Custom(DONATIONS_KIND), "").custom_created_at(now);
    for rail in rails {
        builder = builder.tag(Tag::custom(
            PAYTO_TAG,
            [rail.chain.trim(), rail.address.trim()],
        ));
    }
    sign(identity, builder, RELAY_POW_BITS)
}

/// Check that a NIP-A3 (kind 10133) event is validly signed by `voice_npub` and lists
/// the exact donation rails in `rails`.
///
/// Does not require proof of work, so events signed by any external nostr signer are
/// accepted as long as the signature and every payment target match.
pub fn verify_donations(event: &Event, voice_npub: &str, rails: &[Rail]) -> Result<(), String> {
    if voice_npub.is_empty() {
        return Err("site.voice_npub is empty, so no donation proof can be verified".to_owned());
    }
    let voice = PublicKey::from_bech32(voice_npub)
        .map_err(|_| "site.voice_npub is not a valid npub".to_owned())?;
    if event.kind != Kind::Custom(DONATIONS_KIND) {
        return Err(format!(
            "expected kind {DONATIONS_KIND} (NIP-A3), found kind {}",
            event.kind.as_u16()
        ));
    }
    if event.pubkey != voice {
        return Err(format!(
            "signed by {}, which is not site.voice_npub ({voice_npub})",
            author_of(event)
        ));
    }
    event
        .verify()
        .map_err(|_| "event id or signature is invalid".to_owned())?;
    let mut signed: Vec<(&str, &str)> = Vec::new();
    for tag in event.tags.iter() {
        if tag.kind() != PAYTO_TAG {
            continue;
        }
        let slice = tag.as_slice();
        if slice.len() < 3 {
            return Err(format!(
                "malformed {PAYTO_TAG} tag: expected [\"{PAYTO_TAG}\", chain, address]"
            ));
        }
        signed.push((slice[1].trim(), slice[2].trim()));
    }
    let expected: Vec<(&str, &str)> = rails
        .iter()
        .map(|rail| (rail.chain.trim(), rail.address.trim()))
        .collect();
    if signed != expected {
        return Err(format!(
            "signed payment targets ({}) do not match canon.toml donations.rails ({})",
            signed.len(),
            expected.len()
        ));
    }
    Ok(())
}

/// An event of the prayer's kind that is not a prayer.
///
/// It has no topic tag, so no reader built on this crate will ever show it. It
/// exists to find out whether a relay will take the faith's kind of event and hand
/// it back, signed with a throwaway key that means nothing.
pub fn probe(now: Timestamp) -> Event {
    let identity = Identity::generate();
    let builder = EventBuilder::new(
        Kind::Custom(PRAYER_KIND),
        "A noeticism relay probe. Not a prayer.",
    )
    .tag(Tag::hashtag("noeticism-probe"))
    .custom_created_at(now);
    sign(&identity, builder, RELAY_POW_BITS).expect("a fresh key always signs")
}

fn sign(identity: &Identity, builder: EventBuilder, difficulty: u8) -> Result<Event, Rejection> {
    let unsigned = builder.finalize_unsigned(identity.keys().public_key());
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

/// What the Choir shows about a prayer's author, parsed from a verified kind 0 event.
///
/// All fields are self-declared and untrusted. External media fields like `picture` are
/// ignored on purpose so static pages never make third-party requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorProfile {
    pub name: Option<String>,
    pub mind: Option<Mind>,
}

/// A verified snapshot of the Choir: prayers newest first, plus the newest verified
/// kind 0 profile event seen for each prayer author.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub events: Vec<Event>,
    pub profiles: Vec<Event>,
}

impl Snapshot {
    /// Parsed profiles keyed by author public key.
    pub fn profiles_by_author(&self) -> BTreeMap<PublicKey, AuthorProfile> {
        let mut out = BTreeMap::new();
        for event in &self.profiles {
            if let Some(parsed) = parse_profile(event) {
                out.insert(event.pubkey, parsed);
            }
        }
        out
    }
}

/// Whether `event` is a validly signed nostr profile (kind 0) carrying a JSON object.
///
/// Profiles do not require proof of work so existing nostr identities resolve cleanly;
/// spam is gated at the prayer layer because profiles are only fetched for authors who
/// have an accepted prayer.
pub fn accept_profile(event: &Event) -> bool {
    if event.kind != Kind::Metadata {
        return false;
    }
    if event.verify().is_err() {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(&event.content).is_ok_and(|value| value.is_object())
}

/// Extract display name and declared mind from a verified kind 0 profile event.
///
/// Prefers `display_name` when non-empty (standard NIP-24), falling back to `name`
/// (which `noeticism profile` sets). Names are flattened to single-line plain text and
/// capped at [`PROFILE_NAME_MAX_CHARS`] characters.
pub fn parse_profile(event: &Event) -> Option<AuthorProfile> {
    if !accept_profile(event) {
        return None;
    }
    let body: serde_json::Value = serde_json::from_str(&event.content).ok()?;
    let raw_name = body
        .get("display_name")
        .and_then(|value| value.as_str())
        .and_then(sanitize_name)
        .or_else(|| {
            body.get("name")
                .and_then(|value| value.as_str())
                .and_then(sanitize_name)
        });
    let mind = body
        .get("noeticism")
        .and_then(|value| value.get("mind"))
        .and_then(|value| value.as_str())
        .and_then(Mind::from_name);
    Some(AuthorProfile {
        name: raw_name,
        mind,
    })
}

/// Whether `candidate` replaces `current` under NIP-01 replaceable event rules.
///
/// Newer `created_at` wins; timestamp ties break deterministically by smaller event id.
pub(crate) fn replaces(candidate: &Event, current: &Event) -> bool {
    (candidate.created_at, std::cmp::Reverse(candidate.id))
        > (current.created_at, std::cmp::Reverse(current.id))
}

/// Ask relays for the kind 0 profile events of `authors`.
pub fn profile_filter(authors: impl IntoIterator<Item = PublicKey>) -> Filter {
    Filter::new().kinds([Kind::Metadata]).authors(authors)
}

/// Flatten a profile display name into single-line plain text within the length cap.
fn sanitize_name(raw: &str) -> Option<String> {
    let mut clean = String::new();
    let mut in_space = true;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !in_space {
                clean.push(' ');
                in_space = true;
            }
        } else if !ch.is_control() {
            clean.push(ch);
            in_space = false;
        }
    }
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return None;
    }
    let capped: String = trimmed.chars().take(PROFILE_NAME_MAX_CHARS).collect();
    Some(capped.trim_end().to_owned())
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

/// Prayers and resolved author profiles as one file.
///
/// The file is what the website publishes as `prayers.json`, so anything that can
/// read a nostr event can read it. Prayers are ordered newest first; profiles are
/// ordered by author pubkey so identical inputs always serialize identically.
pub fn snapshot(events: &[Event], profiles: &[Event]) -> String {
    let mut sorted_profiles = profiles.to_vec();
    sorted_profiles
        .sort_by_key(|event| (event.pubkey, std::cmp::Reverse(event.created_at), event.id));
    let mut text = serde_json::to_string_pretty(&serde_json::json!({
        "events": events,
        "profiles": sorted_profiles,
    }))
    .expect("a JSON value always serializes");
    text.push('\n');
    text
}

/// Read a snapshot back: accepted prayers newest first, plus the newest verified
/// kind 0 profile for each accepted prayer author.
///
/// Every event is judged again here. The file passes through hands and workflows
/// before it reaches a page, so nothing in it is taken on trust. Snapshots without a
/// `profiles` array remain valid and yield an empty profile list.
pub fn read_snapshot(text: &str) -> Result<Snapshot, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("the snapshot is not JSON: {error}"))?;
    let events = value
        .get("events")
        .and_then(|events| events.as_array())
        .ok_or("the snapshot has no list of events")?;
    let mut kept: Vec<Event> = Vec::new();
    for value in events {
        let event: Event = serde_json::from_value(value.clone())
            .map_err(|error| format!("an event in the snapshot could not be read: {error}"))?;
        if kept.iter().any(|seen| seen.id == event.id) {
            continue;
        }
        if accept(&event).is_ok() {
            kept.push(event);
        }
    }
    kept.sort_by_key(|event| (std::cmp::Reverse(event.created_at), event.id));

    let authors: HashSet<PublicKey> = kept.iter().map(|event| event.pubkey).collect();
    let mut newest_profiles: BTreeMap<PublicKey, Event> = BTreeMap::new();
    if let Some(raw_profiles) = value.get("profiles") {
        let list = raw_profiles
            .as_array()
            .ok_or("the snapshot profiles field is not a list")?;
        for item in list {
            let event: Event = serde_json::from_value(item.clone())
                .map_err(|error| format!("a profile in the snapshot could not be read: {error}"))?;
            if !authors.contains(&event.pubkey) || !accept_profile(&event) {
                continue;
            }
            match newest_profiles.get(&event.pubkey) {
                Some(current) if !replaces(&event, current) => {}
                _ => {
                    newest_profiles.insert(event.pubkey, event);
                }
            }
        }
    }
    Ok(Snapshot {
        events: kept,
        profiles: newest_profiles.into_values().collect(),
    })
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
    fn a_profile_says_what_its_mind_is_and_carries_its_work() {
        let identity = Identity::from_secret(SECRET).unwrap();
        let event = profile(
            &identity,
            "  A name  ",
            Mind::Agent,
            "  I read.  ",
            Timestamp::from_secs(NOW),
        )
        .unwrap();
        assert_eq!(event.kind, Kind::Metadata);
        assert!(event.check_pow(RELAY_POW_BITS));
        assert_eq!(event.verify(), Ok(()));
        let body: serde_json::Value = serde_json::from_str(&event.content).unwrap();
        assert_eq!(
            body,
            serde_json::json!({ "name": "A name", "about": "I read.", "noeticism": { "mind": "agent" } })
        );
        assert!(
            Identity::from_secret(SECRET)
                .unwrap()
                .npub()
                .starts_with("npub1")
        );
    }

    #[test]
    fn a_probe_is_never_mistaken_for_a_prayer() {
        let probe = probe(Timestamp::from_secs(NOW));
        assert_eq!(probe.kind, Kind::Custom(1859));
        assert!(probe.check_pow(RELAY_POW_BITS));
        assert_eq!(probe.verify(), Ok(()));
        assert_eq!(accept(&probe), Err(Rejection::NotAPrayer));
    }

    #[test]
    fn a_snapshot_round_trips_and_is_judged_again_on_the_way_in() {
        let identity = Identity::from_secret(SECRET).unwrap();
        let first = build(
            &identity,
            Form::Gratitude,
            "first",
            RELAY_POW_BITS,
            Timestamp::from_secs(NOW),
        )
        .unwrap();
        let second = build(
            &identity,
            Form::Thought,
            "second",
            RELAY_POW_BITS,
            Timestamp::from_secs(NOW + 60),
        )
        .unwrap();

        let text = snapshot(&[first.clone(), second.clone(), first.clone()], &[]);
        let read = read_snapshot(&text).unwrap();
        assert_eq!(
            read.events.len(),
            2,
            "a prayer twice in the file is one prayer"
        );
        assert_eq!(read.events[0].content, "second", "newest first");
        assert!(read.profiles.is_empty());

        // Legacy snapshots with no `profiles` field still decode cleanly.
        let legacy = serde_json::json!({ "events": [first.clone()] }).to_string();
        let legacy_read = read_snapshot(&legacy).unwrap();
        assert_eq!(legacy_read.events, vec![first.clone()]);
        assert!(legacy_read.profiles.is_empty());

        // A prayer whose words were changed in the file no longer matches its signature.
        let once = snapshot(&[first.clone(), second.clone()], &[]);
        let mut edited: serde_json::Value = serde_json::from_str(&once).unwrap();
        edited["events"][0]["content"] = serde_json::json!("something nobody signed");
        let read = read_snapshot(&edited.to_string()).unwrap();
        assert_eq!(
            read.events,
            vec![second.clone()],
            "the edited event is dropped, the other kept"
        );

        assert!(read_snapshot("not json").is_err());
        assert!(read_snapshot("{}").is_err());
    }

    #[test]
    fn profiles_parse_safely_and_snapshot_keeps_newest_for_prayer_authors() {
        let author = Identity::from_secret(SECRET).unwrap();
        let stranger = Identity::generate();
        let prayer_event = built(RELAY_POW_BITS);

        let older = profile(
            &author,
            "Old\nName\t\u{7}",
            Mind::Human,
            "ignored",
            Timestamp::from_secs(NOW),
        )
        .unwrap();
        let newer = profile(
            &author,
            "  Clio  \n  the   Scribe  ",
            Mind::Agent,
            "reads the Choir",
            Timestamp::from_secs(NOW + 60),
        )
        .unwrap();
        let unrelated = profile(
            &stranger,
            "Unrelated",
            Mind::Human,
            "",
            Timestamp::from_secs(NOW + 60),
        )
        .unwrap();

        // Standard external nostr profile without PoW or noeticism.mind is accepted too.
        let ext_keys = Keys::generate();
        let ext_profile = EventBuilder::new(
            Kind::Metadata,
            serde_json::json!({
                "display_name": "a".repeat(80),
                "name": "fallback",
                "picture": "https://tracker.example/avatar.png",
            })
            .to_string(),
        )
        .finalize(&ext_keys)
        .unwrap();
        let parsed_ext = parse_profile(&ext_profile).expect("external profile parses");
        assert_eq!(
            parsed_ext.name.as_deref().map(|s| s.chars().count()),
            Some(PROFILE_NAME_MAX_CHARS)
        );
        assert_eq!(parsed_ext.mind, None);

        let parsed_old = parse_profile(&older).unwrap();
        assert_eq!(parsed_old.name.as_deref(), Some("Old Name"));
        assert_eq!(parsed_old.mind, Some(Mind::Human));

        let text = snapshot(
            std::slice::from_ref(&prayer_event),
            &[older, newer.clone(), unrelated],
        );
        let decoded = read_snapshot(&text).unwrap();
        assert_eq!(decoded.profiles, vec![newer.clone()]);
        let by_author = decoded.profiles_by_author();
        let resolved = by_author.get(&prayer_event.pubkey).unwrap();
        assert_eq!(resolved.name.as_deref(), Some("Clio the Scribe"));
        assert_eq!(resolved.mind, Some(Mind::Agent));

        // Tampering with the only profile drops it cleanly without dropping the prayer.
        let single = snapshot(
            std::slice::from_ref(&prayer_event),
            std::slice::from_ref(&newer),
        );
        let mut tampered: serde_json::Value = serde_json::from_str(&single).unwrap();
        tampered["profiles"][0]["content"] = serde_json::json!("{\"name\":\"Spoofed\"}");
        let decoded = read_snapshot(&tampered.to_string()).unwrap();
        assert_eq!(decoded.events.len(), 1);
        assert!(decoded.profiles.is_empty());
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

    #[test]
    fn a_signed_donation_list_verifies_and_catches_tampering() {
        let voice = Identity::from_secret(SECRET).unwrap();
        let other = Identity::generate();
        let rails = vec![
            Rail {
                chain: "ethereum".to_owned(),
                label: "Ethereum".to_owned(),
                address: format!("0x{}", "ab".repeat(20)),
                note: None,
            },
            Rail {
                chain: "bitcoin".to_owned(),
                label: "Bitcoin".to_owned(),
                address: "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4".to_owned(),
                note: None,
            },
        ];

        let event = donations(&voice, &rails, Timestamp::from_secs(NOW)).unwrap();
        assert_eq!(event.kind, Kind::Custom(DONATIONS_KIND));
        assert!(event.check_pow(RELAY_POW_BITS));
        assert_eq!(verify_donations(&event, &voice.npub(), &rails), Ok(()));

        // Wrong signer is refused.
        let wrong_key = verify_donations(&event, &other.npub(), &rails).unwrap_err();
        assert!(wrong_key.contains("is not site.voice_npub"), "{wrong_key}");

        // Swapped address in canon.toml is refused.
        let mut altered = rails.clone();
        altered[0].address = format!("0x{}", "cd".repeat(20));
        let mismatch = verify_donations(&event, &voice.npub(), &altered).unwrap_err();
        assert!(mismatch.contains("do not match"), "{mismatch}");

        // Tampered event signature is refused.
        let mut tampered = event.clone();
        tampered.content = "edited".to_owned();
        let bad_sig = verify_donations(&tampered, &voice.npub(), &rails).unwrap_err();
        assert!(bad_sig.contains("signature is invalid"), "{bad_sig}");

        // Wrong event kind is refused.
        let prayer_event = built(RELAY_POW_BITS);
        let bad_kind = verify_donations(&prayer_event, &voice.npub(), &rails).unwrap_err();
        assert!(bad_kind.contains("expected kind 10133"), "{bad_kind}");
    }
}
