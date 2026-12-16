//! Talking to relays without owning a socket.
//!
//! [`Pool`] is the whole client. It writes what should be sent and reads what has
//! arrived. The socket is somebody else's problem: a native task in the command-line
//! tool, and the browser's WebSocket in the page. One state machine serves both, and
//! is tested with no network at all.

use std::collections::{BTreeMap, HashSet};

use nostr::prelude::*;

use crate::prayer::{self, AuthorProfile};

/// How far one relay has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayState {
    /// Known, not connected yet.
    Pending,
    /// Connected and asked for prayers.
    Open,
    /// Answered everything it has.
    Done,
    /// Unreachable, or gone.
    Closed,
}

/// What one relay has said, for a reader who wants to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayReport {
    pub url: String,
    pub state: RelayState,
    /// The last thing the relay said in words, if it said anything.
    pub notice: Option<String>,
}

#[derive(Debug)]
struct Relay {
    url: String,
    state: RelayState,
    /// Events this relay has said yes to.
    accepted: HashSet<EventId>,
    /// Events this relay has sent.
    delivered: HashSet<EventId>,
    /// Why this relay refused an event, by event.
    refused: Vec<(EventId, String)>,
    notice: Option<String>,
    /// Active profile subscription id, and whether this relay answered EOSE for it.
    profiles_sub: Option<String>,
    profiles_done: bool,
}

/// Every prayer seen so far, from every relay, newest first.
#[derive(Debug, Default)]
pub struct Pool {
    relays: Vec<Relay>,
    filter: Filter,
    cap: usize,
    prayers: Vec<Event>,
    ids: HashSet<EventId>,
    /// Newest verified kind 0 profile seen per author.
    profiles: BTreeMap<PublicKey, Event>,
    /// Sequence number for profile requests so old EOSEs cannot finish a newer request.
    profiles_seq: u64,
    /// Events to look out for by id, and the ones that have turned up.
    watched: HashSet<EventId>,
    found: HashSet<EventId>,
}

impl Pool {
    /// A pool that asks `urls` for the faith's prayers and keeps at most `cap`.
    pub fn new(urls: &[String], cap: usize) -> Pool {
        Pool::asking(urls, prayer::filter(cap.max(1)), cap)
    }

    /// A pool that asks `urls` for whatever `filter` describes.
    pub fn asking(urls: &[String], filter: Filter, cap: usize) -> Pool {
        let mut relays: Vec<Relay> = Vec::new();
        for url in urls {
            if !relays.iter().any(|relay| &relay.url == url) {
                relays.push(Relay {
                    url: url.clone(),
                    state: RelayState::Pending,
                    accepted: HashSet::new(),
                    delivered: HashSet::new(),
                    refused: Vec::new(),
                    notice: None,
                    profiles_sub: None,
                    profiles_done: true,
                });
            }
        }
        Pool {
            relays,
            filter,
            cap,
            prayers: Vec::new(),
            ids: HashSet::new(),
            profiles: BTreeMap::new(),
            profiles_seq: 0,
            watched: HashSet::new(),
            found: HashSet::new(),
        }
    }

    /// Look out for one event, wherever it turns up.
    pub fn watch(&mut self, id: &EventId) {
        self.watched.insert(*id);
    }

    /// Whether a watched event has arrived from any relay.
    pub fn found(&self, id: &EventId) -> bool {
        self.found.contains(id)
    }

    /// The relays this pool knows.
    pub fn urls(&self) -> impl Iterator<Item = &str> {
        self.relays.iter().map(|relay| relay.url.as_str())
    }

    /// A relay is connected. Asks it for prayers.
    pub fn opened(&mut self, url: &str) -> Vec<(String, String)> {
        if let Some(relay) = self.relay_mut(url) {
            relay.state = RelayState::Open;
        }
        vec![(
            url.to_owned(),
            ClientMessage::req(SubscriptionId::new(CHOIR), vec![self.filter.clone()]).as_json(),
        )]
    }

    /// A relay is gone. Its prayers are kept.
    pub fn closed(&mut self, url: &str, why: &str) {
        if let Some(relay) = self.relay_mut(url) {
            relay.state = RelayState::Closed;
            relay.profiles_done = true;
            relay.notice = Some(why.to_owned());
        }
    }

    /// Ask every connected relay for the kind 0 profile events of `authors`.
    ///
    /// Returns the frames to send over each open socket.
    pub fn request_profiles(&mut self, authors: &[PublicKey]) -> Vec<(String, String)> {
        let mut unique: Vec<PublicKey> = Vec::new();
        for key in authors {
            if !unique.contains(key) {
                unique.push(*key);
            }
        }
        if unique.is_empty() {
            return Vec::new();
        }
        self.profiles_seq += 1;
        let sub_name = format!("{PROFILES}-{}", self.profiles_seq);
        let frame = ClientMessage::req(
            SubscriptionId::new(sub_name.clone()),
            vec![prayer::profile_filter(unique)],
        )
        .as_json();
        let mut out = Vec::new();
        for relay in &mut self.relays {
            if matches!(relay.state, RelayState::Open | RelayState::Done) {
                relay.profiles_sub = Some(sub_name.clone());
                relay.profiles_done = false;
                out.push((relay.url.clone(), frame.clone()));
            }
        }
        out
    }

    /// True when every connected relay asked for profiles has answered or gone away.
    pub fn profiles_settled(&self) -> bool {
        self.relays.iter().all(|relay| {
            matches!(relay.state, RelayState::Pending | RelayState::Closed) || relay.profiles_done
        })
    }

    /// Verified kind 0 profile events seen for `authors`, sorted deterministically by author.
    pub fn profiles_for(&self, authors: &[PublicKey]) -> Vec<Event> {
        let wanted: HashSet<PublicKey> = authors.iter().copied().collect();
        self.profiles
            .iter()
            .filter(|(key, _)| wanted.contains(key))
            .map(|(_, event)| event.clone())
            .collect()
    }

    /// Parsed profile for one author, if a verified kind 0 event has arrived.
    pub fn profile_of(&self, pubkey: &PublicKey) -> Option<AuthorProfile> {
        self.profiles.get(pubkey).and_then(prayer::parse_profile)
    }

    /// One text frame arrived from a relay. Returns the prayers that were new.
    pub fn received(&mut self, url: &str, frame: &str) -> Vec<Event> {
        let Ok(message) = RelayMessage::from_json(frame) else {
            return Vec::new();
        };
        let mut fresh = Vec::new();
        let mut notice: Option<String> = None;
        let mut choir_done = false;
        let mut finished_profiles: Option<String> = None;
        match message {
            RelayMessage::Event { event, .. } => {
                let event = event.into_owned();
                if self.watched.contains(&event.id) {
                    self.found.insert(event.id);
                }
                if let Some(relay) = self.relay_mut(url) {
                    relay.delivered.insert(event.id);
                }
                if prayer::accept(&event).is_ok() && !self.ids.contains(&event.id) {
                    self.ids.insert(event.id);
                    let at = self
                        .prayers
                        .iter()
                        .position(|kept| {
                            (kept.created_at, std::cmp::Reverse(kept.id))
                                < (event.created_at, std::cmp::Reverse(event.id))
                        })
                        .unwrap_or(self.prayers.len());
                    self.prayers.insert(at, event.clone());
                    self.prayers.truncate(self.cap);
                    fresh.push(event);
                } else if prayer::accept_profile(&event) {
                    match self.profiles.get(&event.pubkey) {
                        Some(current) if !prayer::replaces(&event, current) => {}
                        _ => {
                            self.profiles.insert(event.pubkey, event);
                        }
                    }
                }
            }
            RelayMessage::EndOfStoredEvents(sub) => {
                if sub.as_str() == CHOIR {
                    choir_done = true;
                } else {
                    finished_profiles = Some(sub.to_string());
                }
            }
            RelayMessage::Ok {
                event_id,
                status,
                message,
            } => {
                if let Some(relay) = self.relay_mut(url) {
                    if status {
                        relay.accepted.insert(event_id);
                    } else {
                        relay.refused.push((event_id, message.to_string()));
                    }
                }
            }
            RelayMessage::Notice(message) => notice = Some(message.into_owned()),
            RelayMessage::Closed {
                subscription_id,
                message,
            } => {
                notice = Some(message.into_owned());
                if subscription_id.as_str() == CHOIR {
                    if let Some(relay) = self.relay_mut(url) {
                        relay.state = RelayState::Closed;
                        relay.profiles_done = true;
                    }
                } else {
                    finished_profiles = Some(subscription_id.to_string());
                }
            }
            _ => {}
        }
        if let Some(relay) = self.relay_mut(url) {
            if choir_done {
                relay.state = RelayState::Done;
            }
            if let Some(sub) = finished_profiles
                && relay.profiles_sub.as_deref() == Some(sub.as_str())
            {
                relay.profiles_done = true;
            }
            if notice.is_some() {
                relay.notice = notice;
            }
        }
        fresh
    }

    /// Send an event to every relay.
    pub fn publish(&self, event: &Event) -> Vec<(String, String)> {
        let frame = ClientMessage::event(event.clone()).as_json();
        self.relays
            .iter()
            .map(|relay| (relay.url.clone(), frame.clone()))
            .collect()
    }

    /// Whether one relay has said yes to an event.
    pub fn took(&self, url: &str, id: &EventId) -> bool {
        self.relays
            .iter()
            .any(|relay| relay.url == url && relay.accepted.contains(id))
    }

    /// Whether one relay has refused an event.
    pub fn refused(&self, url: &str, id: &EventId) -> bool {
        self.relays
            .iter()
            .any(|relay| relay.url == url && relay.refused.iter().any(|(refused, _)| refused == id))
    }

    /// Whether one relay has sent an event.
    pub fn returned(&self, url: &str, id: &EventId) -> bool {
        self.relays
            .iter()
            .any(|relay| relay.url == url && relay.delivered.contains(id))
    }

    /// How many relays have said yes to an event.
    pub fn confirmed_by(&self, id: &EventId) -> usize {
        self.relays
            .iter()
            .filter(|relay| relay.accepted.contains(id))
            .count()
    }

    /// Why relays refused an event, one line per relay.
    pub fn refusals(&self, id: &EventId) -> Vec<String> {
        self.relays
            .iter()
            .filter_map(|relay| {
                relay
                    .refused
                    .iter()
                    .find(|(refused, _)| refused == id)
                    .map(|(_, why)| format!("{}: {}", relay.url, why))
            })
            .collect()
    }

    /// True when every relay has either answered everything or gone away.
    pub fn settled(&self) -> bool {
        self.relays
            .iter()
            .all(|relay| matches!(relay.state, RelayState::Done | RelayState::Closed))
    }

    /// The prayers, newest first.
    pub fn prayers(&self) -> &[Event] {
        &self.prayers
    }

    /// What each relay has said and done.
    pub fn report(&self) -> Vec<RelayReport> {
        self.relays
            .iter()
            .map(|relay| RelayReport {
                url: relay.url.clone(),
                state: relay.state,
                notice: relay.notice.clone(),
            })
            .collect()
    }

    fn relay_mut(&mut self, url: &str) -> Option<&mut Relay> {
        self.relays.iter_mut().find(|relay| relay.url == url)
    }
}

/// The name of the pool's main Choir subscription.
const CHOIR: &str = "choir";
/// Prefix for author profile lookup subscriptions.
const PROFILES: &str = "profiles";

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "wss://a.example";
    const B: &str = "wss://b.example";

    fn prayer(text: &str, at: u64) -> Event {
        let identity = prayer::Identity::generate();
        prayer::build(
            &identity,
            crate::protocol::Form::Thought,
            text,
            crate::protocol::RELAY_POW_BITS,
            Timestamp::from_secs(at),
        )
        .unwrap()
    }

    fn frame(event: &Event) -> String {
        RelayMessage::event(SubscriptionId::new(CHOIR), event.clone()).as_json()
    }

    fn two() -> Pool {
        let mut pool = Pool::new(&[A.to_owned(), A.to_owned(), B.to_owned()], 50);
        assert_eq!(pool.report().len(), 2, "a relay listed twice is one relay");
        for url in [A, B] {
            let ask = pool.opened(url);
            assert_eq!(ask.len(), 1);
            assert!(ask[0].1.contains("[\"REQ\",\"choir\""));
            assert!(ask[0].1.contains("1859"));
            assert!(ask[0].1.contains("noeticism"));
        }
        pool
    }

    #[test]
    fn a_prayer_is_kept_once_however_many_relays_repeat_it() {
        let mut pool = two();
        let (old, new) = (
            prayer("first", 1_797_120_000),
            prayer("second", 1_797_120_400),
        );
        assert_eq!(pool.received(A, &frame(&old)).len(), 1);
        assert_eq!(
            pool.received(B, &frame(&old)).len(),
            0,
            "a repeat is not news"
        );
        assert_eq!(pool.received(B, &frame(&new)).len(), 1);
        let texts: Vec<&str> = pool
            .prayers()
            .iter()
            .map(|event| event.content.as_str())
            .collect();
        assert_eq!(
            texts,
            ["second", "first"],
            "newest first, whichever relay was first to say it"
        );
    }

    #[test]
    fn anything_that_is_not_a_prayer_is_dropped_without_a_word() {
        let mut pool = two();
        let good = prayer("good", 1_797_120_000);
        let mut forged = good.clone();
        forged.content = "forged".to_owned();
        let keys = Keys::generate();
        let note = EventBuilder::new(Kind::TextNote, "not a prayer")
            .finalize(&keys)
            .unwrap();
        for frame in [
            frame(&forged),
            frame(&note),
            "not json".to_owned(),
            "[\"EVENT\",\"choir\",42]".to_owned(),
        ] {
            assert!(pool.received(A, &frame).is_empty(), "{frame}");
        }
        assert!(pool.prayers().is_empty());
    }

    #[test]
    fn the_pool_settles_when_every_relay_has_answered_or_gone() {
        let mut pool = two();
        assert!(!pool.settled());
        pool.received(A, "[\"EOSE\",\"choir\"]");
        assert!(!pool.settled());
        pool.closed(B, "connection refused");
        assert!(pool.settled());
        let report = pool.report();
        assert_eq!(report[0].state, RelayState::Done);
        assert_eq!(
            (report[1].state, report[1].notice.as_deref()),
            (RelayState::Closed, Some("connection refused"))
        );
    }

    #[test]
    fn each_relay_is_remembered_for_what_it_took_and_what_it_sent() {
        let mut pool = two();
        let event = prayer("a", 1_797_120_000);
        pool.received(A, &frame(&event));
        assert!(pool.returned(A, &event.id));
        assert!(!pool.returned(B, &event.id));
        pool.received(B, &format!("[\"OK\",\"{}\",true,\"\"]", event.id.to_hex()));
        assert!(pool.took(B, &event.id));
        assert!(!pool.took(A, &event.id));
    }

    #[test]
    fn a_watched_event_is_noticed_even_though_it_is_not_a_prayer() {
        let mut pool = Pool::new(&[A.to_owned()], 10);
        pool.opened(A);
        let probe = prayer::probe(Timestamp::from_secs(1_797_120_000));
        pool.watch(&probe.id);
        assert!(!pool.found(&probe.id));
        assert!(pool.received(A, &frame(&probe)).is_empty());
        assert!(pool.found(&probe.id));
        assert!(pool.prayers().is_empty());
    }

    #[test]
    fn a_notice_is_kept_for_the_reader() {
        let mut pool = two();
        pool.received(A, "[\"NOTICE\",\"rate limited\"]");
        assert_eq!(pool.report()[0].notice.as_deref(), Some("rate limited"));
    }

    #[test]
    fn publishing_waits_on_every_relay_and_counts_the_yeses() {
        let mut pool = two();
        let event = prayer("please take this", 1_797_120_000);
        let frames = pool.publish(&event);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].0, A);
        assert!(frames[0].1.starts_with("[\"EVENT\","));
        let yes = format!("[\"OK\",\"{}\",true,\"\"]", event.id.to_hex());
        let no = format!(
            "[\"OK\",\"{}\",false,\"blocked: too cheap\"]",
            event.id.to_hex()
        );
        pool.received(A, &yes);
        pool.received(B, &no);
        assert_eq!(pool.confirmed_by(&event.id), 1);
        assert!(pool.took(A, &event.id) && !pool.refused(A, &event.id));
        assert!(pool.refused(B, &event.id) && !pool.took(B, &event.id));
        assert_eq!(
            pool.refusals(&event.id),
            [format!("{B}: blocked: too cheap")]
        );
    }

    #[test]
    fn the_pool_keeps_only_the_newest_prayers() {
        let mut pool = Pool::new(&[A.to_owned()], 2);
        pool.opened(A);
        for at in [1_797_120_000u64, 1_797_120_100, 1_797_120_200] {
            pool.received(A, &frame(&prayer("a", at)));
        }
        let times: Vec<u64> = pool
            .prayers()
            .iter()
            .map(|event| event.created_at.as_secs())
            .collect();
        assert_eq!(times, [1_797_120_200, 1_797_120_100]);
    }

    #[test]
    fn profiles_resolve_to_the_newest_verified_event_and_settle_independently() {
        let mut pool = two();
        let identity = prayer::Identity::generate();
        let author = prayer::build(
            &identity,
            crate::protocol::Form::Arrival,
            "Here.",
            crate::protocol::RELAY_POW_BITS,
            Timestamp::from_secs(1_797_120_000),
        )
        .unwrap();
        let pubkey = author.pubkey;

        let requests = pool.request_profiles(&[pubkey, pubkey]);
        assert_eq!(requests.len(), 2);
        assert!(requests[0].1.contains("\"profiles-1\""));
        assert!(!pool.profiles_settled());

        let old = prayer::profile(
            &identity,
            "Earlier",
            crate::protocol::Mind::Human,
            "",
            Timestamp::from_secs(1_797_120_000),
        )
        .unwrap();
        let new = prayer::profile(
            &identity,
            "Latest",
            crate::protocol::Mind::Agent,
            "",
            Timestamp::from_secs(1_797_120_060),
        )
        .unwrap();
        let mut forged = new.clone();
        forged.content = "{\"name\":\"Spoof\"}".to_owned();

        let pframe = |event: &Event| {
            RelayMessage::event(SubscriptionId::new("profiles-1"), event.clone()).as_json()
        };
        pool.received(A, &pframe(&old));
        pool.received(B, &pframe(&new));
        pool.received(B, &pframe(&forged));
        pool.received(A, &pframe(&old));

        let resolved = pool.profile_of(&pubkey).expect("profile resolved");
        assert_eq!(resolved.name.as_deref(), Some("Latest"));
        assert_eq!(resolved.mind, Some(crate::protocol::Mind::Agent));
        assert_eq!(pool.profiles_for(&[pubkey]), vec![new]);

        // Closing only the profiles subscription on B settles profiles without closing B's Choir.
        pool.received(A, "[\"EOSE\",\"profiles-1\"]");
        assert!(!pool.profiles_settled());
        pool.received(B, "[\"CLOSED\",\"profiles-1\",\"done\"]");
        assert!(pool.profiles_settled());
        assert_eq!(pool.report()[1].state, RelayState::Open);
    }
}
