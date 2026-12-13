//! Append-only event log. Merge is by event id, so two devices combine cleanly.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{
    AGENT, Agent, Event, NOTE, SETTINGS, Settings, THREAD, Thread, World, to_json, welcome_note,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Log {
    pub device_id: String,
    pub lamport: u64,
    pub sync_cursor: u64,
    pub telegram_offset: i64,
    pub events: Vec<Event>,
    pub outbox: Vec<String>,
}

impl Log {
    pub fn empty(device_id: impl Into<String>) -> Self {
        Self {
            device_id: device_id.into(),
            lamport: 0,
            sync_cursor: 0,
            telegram_offset: 0,
            events: Vec::new(),
            outbox: Vec::new(),
        }
    }

    pub fn bootstrap(device_id: impl Into<String>) -> Self {
        let mut log = Self::empty(device_id);
        let agent = Agent {
            id: "mate".into(),
            name: "Mate".into(),
            system: crate::model::mate_system(),
            model: String::new(),
            provider_base: String::new(),
            skill_ids: Vec::new(),
            memory_scope: "all".into(),
        };
        log.append(AGENT, to_json(&agent));
        let thread = Thread {
            id: "today".into(),
            agent_id: "mate".into(),
            title: "Today".into(),
            archived: false,
        };
        log.append(THREAD, to_json(&thread));
        log.append(NOTE, to_json(&welcome_note()));
        log.append(SETTINGS, to_json(&Settings::fresh("mate", "today")));
        log
    }

    pub fn world(&self) -> World {
        World::fold(&self.events)
    }

    pub fn append(&mut self, kind: &str, payload: Value) -> Event {
        self.lamport += 1;
        let event = Event {
            id: format!("{}-{}", self.device_id, self.lamport),
            device_id: self.device_id.clone(),
            lamport: self.lamport,
            kind: kind.to_string(),
            payload,
        };
        self.outbox.push(event.id.clone());
        self.events.push(event.clone());
        event
    }

    /// Insert events this device has not seen. Remote events are not queued for upload.
    pub fn merge(&mut self, incoming: &[Event]) -> usize {
        let mut known: std::collections::BTreeSet<String> =
            self.events.iter().map(|event| event.id.clone()).collect();
        let mut added = 0;
        for event in incoming {
            if !known.insert(event.id.clone()) {
                continue;
            }
            self.lamport = self.lamport.max(event.lamport);
            self.events.push(event.clone());
            added += 1;
        }
        self.events
            .sort_by(|a, b| a.lamport.cmp(&b.lamport).then(a.id.cmp(&b.id)));
        added
    }

    pub fn outbox_events(&self) -> Vec<Event> {
        self.events
            .iter()
            .filter(|event| self.outbox.iter().any(|id| id == &event.id))
            .cloned()
            .collect()
    }

    pub fn ack_outbox(&mut self, ids: &[String]) {
        self.outbox.retain(|id| !ids.iter().any(|done| done == id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MESSAGE, Message, NOTE, Note};

    fn remote(id: &str, device: &str, lamport: u64, kind: &str, payload: Value) -> Event {
        Event {
            id: id.into(),
            device_id: device.into(),
            lamport,
            kind: kind.into(),
            payload,
        }
    }

    #[test]
    fn append_queues_outbox_and_advances_lamport() {
        let mut log = Log::empty("dev");
        let event = log.append(
            NOTE,
            to_json(&Note {
                id: "n1".into(),
                title: "hi".into(),
                body: String::new(),
            }),
        );
        assert_eq!(event.id, "dev-1");
        assert_eq!(log.lamport, 1);
        assert_eq!(log.outbox, vec!["dev-1".to_string()]);
        assert_eq!(log.outbox_events().len(), 1);
    }

    #[test]
    fn merge_skips_duplicate_ids_and_does_not_queue_outbox() {
        let mut log = Log::empty("local");
        log.append(
            MESSAGE,
            to_json(&Message {
                id: "m-local".into(),
                thread_id: "today".into(),
                role: "user".into(),
                text: "mine".into(),
            }),
        );
        let before_outbox = log.outbox.clone();
        let remote_a = remote(
            "remote-1",
            "other",
            5,
            MESSAGE,
            to_json(&Message {
                id: "m-remote".into(),
                thread_id: "today".into(),
                role: "user".into(),
                text: "theirs".into(),
            }),
        );
        let added = log.merge(&[remote_a.clone(), remote_a]);
        assert_eq!(added, 1);
        assert_eq!(log.outbox, before_outbox);
        assert_eq!(log.lamport, 5);
        assert!(
            log.world()
                .messages
                .iter()
                .any(|m| m.text == "theirs")
        );
    }

    #[test]
    fn merge_sorts_by_lamport_then_id() {
        let mut log = Log::empty("local");
        let late = remote(
            "z-9",
            "b",
            9,
            NOTE,
            to_json(&Note {
                id: "n-late".into(),
                title: "late".into(),
                body: String::new(),
            }),
        );
        let early = remote(
            "a-2",
            "a",
            2,
            NOTE,
            to_json(&Note {
                id: "n-early".into(),
                title: "early".into(),
                body: String::new(),
            }),
        );
        log.merge(&[late, early]);
        assert_eq!(
            log.events
                .iter()
                .map(|e| e.lamport)
                .collect::<Vec<_>>(),
            vec![2, 9]
        );
        assert_eq!(log.events[0].id, "a-2");
        assert_eq!(log.events[1].id, "z-9");
    }

    #[test]
    fn ack_outbox_drops_only_named_ids() {
        let mut log = Log::empty("dev");
        let first = log.append(
            NOTE,
            to_json(&Note {
                id: "n1".into(),
                title: "one".into(),
                body: String::new(),
            }),
        );
        let second = log.append(
            NOTE,
            to_json(&Note {
                id: "n2".into(),
                title: "two".into(),
                body: String::new(),
            }),
        );
        log.ack_outbox(&[first.id.clone()]);
        assert_eq!(log.outbox, vec![second.id]);
        assert_eq!(log.outbox_events().len(), 1);
        assert_eq!(log.outbox_events()[0].id, "dev-2");
    }
}
