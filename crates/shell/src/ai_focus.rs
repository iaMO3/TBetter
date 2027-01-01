//! Match a foreground app or a branded tab title locally. Keep one shared selection for all screens.
use crate::state::State;
use tbetter_core::config::Showing;
use tbetter_core::usage::Plan;

const BRANDS: &[(&str, &str)] = &[
    ("ChatGPT", "ChatGPT"), ("OpenAI Codex", "Codex"), ("Codex", "Codex"),
    ("Claude", "Claude"), ("Claude Code", "Claude"), ("Google Gemini", "Gemini"),
    ("Gemini", "Gemini"), ("Google AI Studio", "Google AI Studio"),
    ("Perplexity", "Perplexity"), ("Microsoft Copilot", "Copilot"), ("Copilot", "Copilot"),
    ("Grok", "Grok"), ("DeepSeek", "DeepSeek"), ("Mistral Le Chat", "Mistral"),
    ("Le Chat", "Mistral"), ("Poe", "Poe"), ("OpenCode", "OpenCode"),
    ("Cursor", "Cursor"), ("Antigravity", "Antigravity"), ("Kimi", "Kimi"),
    ("Qwen", "Qwen"), ("Meta AI", "Meta AI"), ("Windsurf", "Windsurf"),
];

fn brand(s: &str) -> Option<&'static str> {
    BRANDS.iter().find(|(label, _)| label.eq_ignore_ascii_case(s.trim())).map(|(_, name)| *name)
}

fn identify<'a>(exe: &str, app: &str, title: &str, plans: &'a [Plan]) -> Option<&'a str> {
    let leaf = exe.rsplit(['\\', '/']).next()?;
    let file = leaf.rsplit_once('.').map_or(leaf, |(name, ext)| if ext.eq_ignore_ascii_case("exe") { name } else { leaf });
    // This Windows package is the Codex client even when its executable is called ChatGPT.
    if app.starts_with("OpenAI.Codex_") || (file.eq_ignore_ascii_case("chatgpt") && exe.contains("OpenAI.Codex_")) {
        return Some("Codex");
    }
    if let Some(name) = brand(file) { return Some(name); }
    if app.eq_ignore_ascii_case("com.squirrel.AnthropicClaude.claude") { return Some("Claude"); }
    let browser = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "zen", "thorium", "browser",
        "windowsTerminal", "wezterm-gui", "alacritty", "powershell", "pwsh", "cmd", "conhost", "chrome_proxy", "msedge_proxy"]
        .iter().any(|n| n.eq_ignore_ascii_case(file));
    let named = |s: &str| plans.iter().find(|p| !p.maker.is_empty() && p.maker.eq_ignore_ascii_case(s)).map(|p| p.maker.as_str());
    if !browser { return named(file); }
    // Match complete brand segments only. A search for "how to install Claude" isn't Claude.
    title.split(['|', '—', '–', '·', '-', '•']).map(str::trim)
        .find_map(|part| brand(part).map(|s| s as &str).or_else(|| named(part)))
}

pub fn detect(st: &mut State, h: isize, title: Option<&str>) -> bool {
    if !st.cfg.ai.follow_active { return false; }
    let Some(w) = st.wins.iter().find(|w| w.hwnd == h) else { return false };
    let web = w.aumid.split('.').find(|s| s.starts_with("_crx_"))
        .and_then(|s| st.cfg.ai.web_apps.get(s)).map(String::as_str);
    let Some(name) = web.or_else(|| identify(&w.exe, &w.aumid, title.unwrap_or(&w.title), &st.accounts)) else { return false };
    if st.focus_ai.as_ref().is_some_and(|p| p.name == name) { return false; }
    st.focus_ai = Some(Plan { name: name.into(), maker: name.into(), id: name.to_ascii_lowercase(), ..Default::default() });
    true
}

/// An empty plan draws a neutral track. Never substitute another product's quota.
pub fn selected(st: &State) -> Option<&Plan> {
    if !st.cfg.ai.follow_active { return None; }
    let active = st.focus_ai.as_ref()?;
    let matches = |s: &str| brand(s).unwrap_or(s).eq_ignore_ascii_case(&active.name);
    Some(st.accounts.iter()
        .filter(|p| st.cfg.ai.accounts.get(&p.id) != Some(&Showing::Hidden))
        .filter(|p| p.id == active.id || matches(&p.maker) || matches(&p.name))
        .max_by_key(|p| (p.id == active.id, p.seen))
        .unwrap_or(active))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifies_apps_and_tabs_without_crossing_quotas() {
        for (exe, id, title, expected) in [
            ("ChatGPT.exe", "OpenAI.Codex_2p2nqsd0c76g0!App", "Claude", Some("Codex")),
            (r"C:\Apps\Claude.exe", "", "Any conversation", Some("Claude")),
            ("chrome.exe", "", "ChatGPT - Research - Google Chrome", Some("ChatGPT")),
            ("msedge.exe", "", "Conversation | Claude — Microsoft Edge", Some("Claude")),
            ("brave.exe", "", "Google Gemini - Brave", Some("Gemini")),
            ("chrome.exe", "", "How to use Claude - Search", None),
            ("notepad.exe", "", "Claude - Notes", None),
        ] {
            assert_eq!(identify(exe, id, title, &[]), expected);
        }
    }
}
