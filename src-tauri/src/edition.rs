//! Ultra editions. "public": AI runs only on this PC (Ollama); cloud AI keys are refused.
//! "tester": closed test; cloud AI (user's own key) after written e-mail consent. Set at build time by ULTRA_EDITION.
use crate::core::{fail, R};

pub const EDITION: &str = match option_env!("ULTRA_EDITION") {
    Some(e) => e,
    None => "tester",
};
pub const CONSENT_VERSION: &str = "2026-12-27";
const OWNER: &str = "thestreamic@gmail.com";
const OWNER_CC: &str = "technodate3@gmail.com";

pub fn is_public() -> bool {
    EDITION == "public"
}
pub fn cloud_allowed_in(edition: &str) -> bool {
    edition != "public"
}
pub fn cloud_allowed() -> bool {
    cloud_allowed_in(EDITION)
}

pub fn consent_subject() -> String {
    format!("MyDesktop Ultra closed test: AI consent v{CONSENT_VERSION}")
}
pub fn consent_body(name: &str) -> String {
    let n = name.trim();
    format!(
        "To The Streamic (Prerak Mehta). I, {n}, ask to join the MyDesktop Ultra closed test and agree:
1. Beta, free, \"as is\", for testing only, no warranty.
2. I use my own AI account/key (e.g. Groq) under that provider's terms. Text I choose to send goes from my PC to that provider. The Streamic does not receive, store or control it and is not responsible for any provider, free or paid, including logging or training on data.
3. I will not send passwords, bank/card or ID numbers, health data or other people's personal data without a lawful basis.
4. AI can be wrong. I check every answer and approve every action myself.
5. To the maximum extent the law of my country allows, The Streamic and Prerak Mehta are not liable for any loss from this beta or any AI service; total liability is limited to what I paid (EUR 0). Rights that cannot be limited by law are not affected.
6. I am 18+ and will not use it for hiring, credit, medical, legal or official decisions.
7. I will not share the tester installer.
8. I can withdraw any time (Settings > AI, or by e-mail); my consent record (name, date, version) is deleted on request.
9. Irish law applies, without removing mandatory consumer rights where I live.
Name: {n}
Consent version: {CONSENT_VERSION}"
    )
}
/// mailto to the owner (fixed recipients), never sent by the app: the user presses Send in their own mail app.
pub fn consent_mailto(name: &str) -> R<String> {
    if name.trim().chars().count() < 2 {
        return fail("Type your full name first.");
    }
    Ok(format!(
        "mailto:{OWNER}?cc={OWNER_CC}&subject={}&body={}",
        crate::desktop::pct(&consent_subject()),
        crate::desktop::pct(&consent_body(name))
    ))
}

/// Fixed list: the user's own AI in their own browser. Ultra sends nothing; it only copies text and opens the page.
pub fn own_ai_url(target: &str) -> R<&'static str> {
    Ok(match target {
        "chatgpt" => "https://chatgpt.com/",
        "gemini" => "https://gemini.google.com/app",
        "copilot" => "https://copilot.microsoft.com/",
        "claude" => "https://claude.ai/new",
        _ => return fail("Unknown AI site"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_blocks_cloud_tester_allows() {
        assert!(!cloud_allowed_in("public"));
        assert!(cloud_allowed_in("tester"));
    }
    #[test]
    fn consent_mail_goes_only_to_owner_and_needs_name() {
        assert!(consent_mailto(" ").is_err());
        let u = consent_mailto("Asha Rao").unwrap();
        assert!(u.starts_with("mailto:thestreamic@gmail.com?cc=technodate3@gmail.com&subject="));
        assert!(u.contains("Asha%20Rao"));
        assert!(u.len() < 2900, "mailto too long: {}", u.len());
        assert!(consent_body("A B").contains(CONSENT_VERSION));
    }
    #[test]
    fn own_ai_only_listed_sites() {
        assert_eq!(own_ai_url("gemini").unwrap(), "https://gemini.google.com/app");
        assert!(own_ai_url("https://evil.example").is_err());
    }
}
