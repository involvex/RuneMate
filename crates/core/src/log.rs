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
