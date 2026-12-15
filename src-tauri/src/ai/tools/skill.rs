//! The tool that gives the model a recipe for a kind of question when it asks for one, so the
//! instruction stays short and the steps come when they are needed.

use serde::Deserialize;
use serde_json::json;

use super::super::agent::Tool;
use super::read;
use crate::error::{Error, Result};

/// Each skill: its name, when to take it, and its steps.
const SKILLS: [(&str, &str, &str); 1] = [(
    "sum_over_messages",
    "for a total or count over many messages, such as what was paid in a month or the sum of invoices from one sender",
    "To add up amounts from many messages:\n\
     1. Find the messages with sql, and look at a few examples of what matches: narrow the query until it holds only what the question means, not reminders, offers or copies.\n\
     2. Read the amounts from all of them with one call of collect, naming the facts to fill in, such as amount, currency and date. Do not open them one by one for it.\n\
     3. Add up the table collect made with sql, by currency. Every figure in the answer comes from that result.\n\
     4. To show or check a few of them, open one message and list the others in \"also\", all in one call.",
)];

pub(super) fn tool() -> Tool {
    let listed: Vec<String> = SKILLS.iter().map(|(name, when, _)| format!("{name}: {when}")).collect();
    Tool {
        name: "skill",
        about: format!("Gives the steps that work best for a kind of question. Take the skill that fits before you start: {}.", listed.join("; ")),
        inputs: json!({
            "type": "object",
            "properties": { "name": { "type": "string", "enum": SKILLS.map(|(name, ..)| name), "description": "The name of the skill." } },
            "required": ["name"],
        }),
    }
}

#[derive(Deserialize)]
struct Inputs {
    name: String,
}

pub(super) fn run(inputs: serde_json::Value) -> Result<String> {
    let Inputs { name } = read(inputs)?;
    SKILLS.iter().find(|(known, ..)| *known == name).map(|(.., steps)| steps.to_string()).ok_or_else(|| Error(format!("There is no skill {name}.")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::super::evaluation::mailbox;
    use super::super::offered;
    use super::super::tests::{desk, run, said};

    #[test]
    fn the_model_is_offered_skills_by_name_and_reads_the_one_it_asks_for() {
        let skill = offered(false).into_iter().find(|tool| tool.name == "skill").unwrap();
        assert!(skill.about.contains("sum_over_messages"), "{}", skill.about);
        assert_eq!(skill.inputs["properties"]["name"]["enum"], json!(["sum_over_messages"]));
        let conn = mailbox();
        let recipe = said(run(&conn, &mut desk(&conn), "skill", json!({ "name": "sum_over_messages" })));
        assert!(recipe.contains("collect") && recipe.contains("\"also\""), "{recipe}");
        let error = run(&conn, &mut desk(&conn), "skill", json!({ "name": "juggling" })).unwrap_err();
        assert_eq!(error.0, "There is no skill juggling.");
    }
}
