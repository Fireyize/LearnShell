//! The learner's standing rules for the agents, kept with the learning data. Each turn gets the
//! rules for its agent and for every agent, after the prompt the app ships with. Agents only propose
//! rules in their messages; the screens save one when the learner says yes.

use std::fmt::Write as _;

use serde_json::Value;

use crate::{chat, library::Library};

/// How agents propose a rule, in a file the owner can edit. `{scope}` is the agent's own scope.
const PROPOSING: &str = include_str!("../prompts/rules.md");

/// Which agent a turn is for: `general`, `project` or `lesson`.
pub(crate) type Scope = &'static str;

/// How to propose a rule, then the learner's rules for `scope` and for every agent. On a server too
/// old to keep rules, the turn goes without them and `problems` says so.
pub(crate) async fn section(library: &Library, scope: Scope, problems: &mut Vec<String>) -> String {
    let rules = chat::given(
        library.request("GET", "/rules", None).await,
        "your rules",
        problems,
    );
    let mut text = format!("\n{}", PROPOSING.replace("{scope}", scope));
    text.push_str(&standing(rules.as_ref(), scope));
    text
}

/// The rules for `scope` and for every agent, in their order, under a heading that puts them above
/// the defaults. Empty when there are none.
fn standing(rules: Option<&Value>, scope: Scope) -> String {
    let mut text = String::new();
    for rule in rules.and_then(Value::as_array).into_iter().flatten() {
        if rule["scope"] == "all" || rule["scope"] == scope {
            let rule = rule["text"].as_str().unwrap_or_default().trim();
            let _ = writeln!(text, "- {}", rule.replace('\n', "\n  "));
        }
    }
    if text.is_empty() {
        return text;
    }
    format!(
        "\n## Standing rules\n\nThe learner set these rules. Follow them in everything you do; \
         where one conflicts with the defaults above, the rule wins.\n\n{text}"
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::standing;

    #[test]
    fn each_agent_gets_its_own_rules_and_the_ones_for_every_agent() {
        let rules = json!([
            { "scope": "lesson", "text": "Give one example first." },
            { "scope": "all", "text": "Answer in German.\nAlways." },
            { "scope": "general", "text": "Ask before planning." },
        ]);
        assert_eq!(
            standing(Some(&rules), "lesson"),
            "\n## Standing rules\n\nThe learner set these rules. Follow them in everything you \
             do; where one conflicts with the defaults above, the rule wins.\n\n\
             - Give one example first.\n- Answer in German.\n  Always.\n"
        );
        assert!(!standing(Some(&rules), "project").contains("example"));
        assert_eq!(standing(Some(&json!([])), "project"), "");
        assert_eq!(standing(None, "general"), "", "a server too old has none");
    }
}
