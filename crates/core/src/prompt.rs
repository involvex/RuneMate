//! Assemble the messages a turn sends to the provider.

use crate::model::World;
use crate::provider::ChatMessage;

pub fn assemble(world: &World, agent_id: &str, thread_id: &str) -> Vec<ChatMessage> {
    let mut system = String::new();
    if let Some(agent) = world.agents.iter().find(|agent| agent.id == agent_id) {
        system.push_str(agent.system.trim());
        system.push_str("\n");
        for skill_id in &agent.skill_ids {
            if let Some(skill) = world.skills.iter().find(|skill| &skill.id == skill_id) {
                system.push_str(&format!(
                    "\n# Skill: {}\n{}\n",
                    skill.name,
                    skill.body.trim()
                ));
            }
        }
        for memory in &world.memories {
            let tagged = memory.tags.iter().any(|tag| tag == &agent.memory_scope);
            if agent.memory_scope == "all" || tagged {
                system.push_str(&format!(
                    "\n# Memory: {}\n{}\n",
                    memory.title,
                    memory.body.trim()
                ));
            }
        }
    }
    let mut messages = vec![ChatMessage::system(system)];
    for message in world
        .messages
        .iter()
        .filter(|message| message.thread_id == thread_id)
    {
        messages.push(ChatMessage {
            role: message.role.clone(),
            content: message.text.clone(),
            tool_call_id: String::new(),
            tool_calls: Vec::new(),
        });
    }
    messages
}

pub fn daily_summary_request(world: &World) -> String {
    let mut text = String::from(
        "Write a short daily summary for the user. Mention open tasks and anything notable in the recent traces. Use plain sentences.\n\nOpen tasks:\n",
    );
    let mut any_task = false;
    for task in world.tasks.iter().filter(|task| !task.done) {
        any_task = true;
        text.push_str("- ");
        text.push_str(&task.title);
        text.push('\n');
    }
    if !any_task {
        text.push_str("- none\n");
    }
    text.push_str("\nRecent traces:\n");
    let traces: Vec<_> = world
        .traces
        .iter()
        .filter(|trace| !trace.hidden)
        .rev()
        .take(12)
        .collect();
    if traces.is_empty() {
        text.push_str("- none\n");
    } else {
        for trace in traces.into_iter().rev() {
            text.push_str("- ");
            text.push_str(&trace.title);
            text.push('\n');
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::Log;
    use crate::model::{MEMORY, MemoryNote, SKILL, Skill, to_json};

    #[test]
    fn prompt_includes_attached_skill_and_memory() {
        let mut log = Log::bootstrap("device");
        log.append(
            SKILL,
            to_json(&Skill {
                id: "ship".into(),
                name: "Ship".into(),
                body: "Prefer small patches.".into(),
                source: "local".into(),
            }),
        );
        log.append(
            MEMORY,
            to_json(&MemoryNote {
                id: "m1".into(),
                title: "Editor".into(),
                body: "The user writes Rust.".into(),
                tags: vec!["all".into()],
            }),
        );
        let mut world = log.world();
        world.agents[0].skill_ids = vec!["ship".into()];
        let messages = assemble(&world, "mate", "today");
        assert_eq!(messages[0].role, "system");
        assert!(messages[0].content.contains("Prefer small patches."));
        assert!(messages[0].content.contains("The user writes Rust."));
        let summary = daily_summary_request(&world);
        assert!(summary.contains("Open tasks"));
    }

    #[test]
    fn prompt_filters_memory_by_agent_scope() {
        let mut log = Log::bootstrap("device");
        log.append(
            MEMORY,
            to_json(&MemoryNote {
                id: "m-rust".into(),
                title: "Rust".into(),
                body: "Prefer idiomatic Rust.".into(),
                tags: vec!["rust".into()],
            }),
        );
        log.append(
            MEMORY,
            to_json(&MemoryNote {
                id: "m-writing".into(),
                title: "Writing".into(),
                body: "Keep prose short.".into(),
                tags: vec!["writing".into()],
            }),
        );
        let mut world = log.world();
        world.agents[0].memory_scope = "rust".into();
        let messages = assemble(&world, "mate", "today");
        assert!(messages[0].content.contains("Prefer idiomatic Rust."));
        assert!(!messages[0].content.contains("Keep prose short."));
    }
}
