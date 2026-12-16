//! Sockets for the pool, on an ordinary computer: one task per relay.
//!
//! Everything decided here is mechanical. What to send and what to keep is the
//! pool's business, in `noeticism-core`, where the page can share it.

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use noeticism_core::AuthorProfile;
use noeticism_core::pool::{Pool, RelayReport, RelayState};
use nostr::prelude::*;
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::tungstenite::Message;

/// How long to wait for a relay to take a connection.
const CONNECT: Duration = Duration::from_secs(10);

/// The pool, shared between the task that uses it and the tasks that feed it.
pub struct Session {
    pool: tokio::sync::Mutex<Pool>,
    /// Set whenever a prayer arrives or a relay changes state.
    changed: Notify,
    /// One queue of frames to send, per relay.
    outboxes: Vec<(String, mpsc::UnboundedSender<String>)>,
}

/// What came of sending an event.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// How many relays were asked.
    pub total: usize,
    /// Relays that said yes.
    pub confirmed: usize,
    /// Relays that connected and neither accepted, refused, nor closed in time.
    pub silent: usize,
    /// Why a relay said no, one line each.
    pub refusals: Vec<String>,
    /// Relays that could not be reached or closed without answering, with the reason.
    pub unreachable: Vec<String>,
}

impl Session {
    /// Connect to every relay and ask each one for the Choir.
    pub fn open(relays: &[String], cap: usize) -> Arc<Session> {
        Session::ask(relays, noeticism_core::prayer::filter(cap.max(1)), cap)
    }

    /// Connect to every relay and ask each one for whatever `filter` describes.
    pub fn ask(relays: &[String], filter: Filter, cap: usize) -> Arc<Session> {
        let mut unique: Vec<String> = Vec::new();
        for url in relays {
            if !unique.contains(url) {
                unique.push(url.clone());
            }
        }
        let mut outboxes = Vec::new();
        let mut queues = Vec::new();
        for url in &unique {
            let (send, receive) = mpsc::unbounded_channel::<String>();
            outboxes.push((url.clone(), send));
            queues.push((url.clone(), receive));
        }
        let session = Arc::new(Session {
            pool: tokio::sync::Mutex::new(Pool::asking(relays, filter, cap)),
            changed: Notify::new(),
            outboxes,
        });
        for (url, receive) in queues {
            let session = Arc::clone(&session);
            tokio::spawn(async move {
                drive(url, session, receive).await;
            });
        }
        session
    }

    /// Send an event to every relay and wait for their answers.
    pub async fn publish(&self, event: &Event, wait: Duration) -> Outcome {
        for (url, frame) in self.pool.lock().await.publish(event) {
            if let Some((_, outbox)) = self.outboxes.iter().find(|(relay, _)| relay == &url) {
                // A closed relay's queue is simply never drained.
                let _ = outbox.send(frame);
            }
        }
        self.wait_until(
            |pool| {
                pool.report().iter().all(|relay| {
                    relay.state == RelayState::Closed
                        || pool.took(&relay.url, &event.id)
                        || pool.refused(&relay.url, &event.id)
                })
            },
            wait,
        )
        .await;
        let pool = self.pool.lock().await;
        let report = pool.report();
        let mut unreachable = Vec::new();
        let mut silent = 0;
        for relay in &report {
            if pool.took(&relay.url, &event.id) || pool.refused(&relay.url, &event.id) {
                continue;
            }
            match relay.state {
                RelayState::Closed => unreachable.push(format!(
                    "{}: {}",
                    relay.url,
                    relay.notice.as_deref().unwrap_or("gone")
                )),
                RelayState::Pending => {
                    unreachable.push(format!("{}: took too long to connect", relay.url))
                }
                RelayState::Open | RelayState::Done => silent += 1,
            }
        }
        Outcome {
            total: report.len(),
            confirmed: pool.confirmed_by(&event.id),
            silent,
            refusals: pool.refusals(&event.id),
            unreachable,
        }
    }

    /// Wait until every relay has answered everything or gone. Returns false if
    /// `wait` passed first.
    pub async fn settled(&self, wait: Duration) -> bool {
        self.wait_until(Pool::settled, wait).await
    }

    /// The prayers so far, newest first.
    pub async fn prayers(&self) -> Vec<Event> {
        self.pool.lock().await.prayers().to_vec()
    }

    /// Ask the connected relays for the kind 0 profile events of `authors`, waiting
    /// up to `wait`, and return the verified profiles seen for them.
    pub async fn fetch_profiles(&self, authors: &[PublicKey], wait: Duration) -> Vec<Event> {
        let frames = self.pool.lock().await.request_profiles(authors);
        if frames.is_empty() {
            return self.pool.lock().await.profiles_for(authors);
        }
        for (url, frame) in frames {
            if let Some((_, outbox)) = self.outboxes.iter().find(|(relay, _)| relay == &url) {
                let _ = outbox.send(frame);
            }
        }
        self.wait_until(Pool::profiles_settled, wait).await;
        self.pool.lock().await.profiles_for(authors)
    }

    /// Parsed profile for one author, if resolved.
    pub async fn profile_of(&self, pubkey: &PublicKey) -> Option<AuthorProfile> {
        self.pool.lock().await.profile_of(pubkey)
    }

    /// Whether one relay said yes to an event.
    pub async fn took(&self, url: &str, id: &EventId) -> bool {
        self.pool.lock().await.took(url, id)
    }

    /// Whether one relay has sent an event.
    pub async fn returned(&self, url: &str, id: &EventId) -> bool {
        self.pool.lock().await.returned(url, id)
    }

    /// What each relay has done, and anything it said.
    pub async fn report(&self) -> Vec<RelayReport> {
        self.pool.lock().await.report()
    }

    /// Block until a prayer arrives or a relay changes, or `wait` passes.
    pub async fn next_change(&self, wait: Duration) -> bool {
        let changed = self.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        tokio::time::timeout(wait, changed).await.is_ok()
    }

    /// Wait until `ready` holds, or `wait` passes. Returns what `ready` says at the end.
    async fn wait_until(&self, ready: impl Fn(&Pool) -> bool, wait: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            // Arm the wake-up before looking, so nothing is missed in between.
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            let held = self.pool.lock().await;
            if ready(&held) {
                return true;
            }
            drop(held);
            if tokio::time::timeout_at(deadline, changed).await.is_err() {
                let pool = self.pool.lock().await;
                return ready(&pool);
            }
        }
    }
}

/// Keep one relay's socket fed, and feed the pool from it.
async fn drive(url: String, session: Arc<Session>, mut outbox: mpsc::UnboundedReceiver<String>) {
    let socket = match tokio::time::timeout(CONNECT, tokio_tungstenite::connect_async(url.as_str()))
        .await
    {
        Ok(Ok((socket, _))) => socket,
        Ok(Err(error)) => return gone(&session, &url, format!("could not connect: {error}")).await,
        Err(_) => return gone(&session, &url, "took too long to connect".to_owned()).await,
    };
    let (mut sink, mut stream) = socket.split();
    for (_, frame) in session.pool.lock().await.opened(&url) {
        if sink.send(Message::text(frame)).await.is_err() {
            return gone(&session, &url, "closed the connection".to_owned()).await;
        }
    }
    session.changed.notify_waiters();
    loop {
        tokio::select! {
            frame = outbox.recv() => {
                let Some(frame) = frame else { break };
                if sink.send(Message::text(frame)).await.is_err() {
                    return gone(&session, &url, "closed the connection".to_owned()).await;
                }
            }
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        session.pool.lock().await.received(&url, text.as_str());
                        session.changed.notify_waiters();
                    }
                    Some(Ok(_)) => {}
                    Some(Err(error)) => {
                        return gone(&session, &url, format!("lost the connection: {error}")).await;
                    }
                    None => return gone(&session, &url, "closed the connection".to_owned()).await,
                }
            }
        }
    }
}

/// Say a relay is gone, and wake whoever was waiting on it.
async fn gone(session: &Session, url: &str, why: String) {
    session.pool.lock().await.closed(url, &why);
    session.changed.notify_waiters();
}
