use serde::{Deserialize, Serialize};

use crate::harness::Harness;
use crate::prompt::PromptKind;

/// A single step/tab in a multi-question CLI wizard header, e.g.
/// `← □ Tool type  □ Language  ✓ Submit →`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractiveStep {
    pub label: String,
    pub checked: bool,
    pub is_submit: bool,
}

/// One selectable option in an interactive CLI prompt (single-select, multi-select,
/// permission, trust, plan, or free-text "Other" / "Type something.").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractiveOption {
    pub index: usize,
    pub number: Option<u32>,
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub checked: bool,
    pub selected: bool,
    pub is_free_text: bool,
    pub is_submit: bool,
    pub recommended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
}

/// Structured representation of an active interactive CLI prompt parsed from a tab's
/// live terminal screen, compatible across Claude Code, Qwen4 (Claude/OpenCode/Qwen Code),
/// Antigravity, Codex, Cursor, Grok Build, and OpenCode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractivePrompt {
    /// Semantic kind: "question", "multi_select", "permission", "plan", "trust", "bypass", "choice".
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub question: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    pub multi_select: bool,
    pub selected: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<InteractiveStep>,
    pub options: Vec<InteractiveOption>,
    pub can_cancel: bool,
    pub can_submit: bool,
    pub has_tabs: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub submit_label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub footer_hint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractiveAction {
    Select(usize),
    Toggle(usize),
    Submit,
    TabNext,
    TabPrev,
    Cancel,
}

fn unbox(line: &str) -> &str {
    let t = line.trim_end();
    let t = t.strip_prefix('│').unwrap_or(t);
    let t = t.trim_end();
    t.strip_suffix('│').unwrap_or(t)
}

fn is_rule(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty()
        && t.len() >= 3
        && t.chars()
            .all(|c| matches!(c, '─' | '━' | '╌' | '-' | '═' | '▄' | '▀'))
}

fn is_pointer_char(c: char) -> bool {
    matches!(c, '❯' | '›' | '>' | '▶' | '→')
}

fn strip_pointer(s: &str) -> Option<(char, &str)> {
    let mut chars = s.chars();
    let first = chars.next()?;
    if !is_pointer_char(first) {
        return None;
    }
    let rest = chars.as_str();
    // Require whitespace after pointer so we don't confuse HTML `<div>` or `->`
    if rest.is_empty() || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((first, rest.trim_start()))
}

fn parse_checkbox_prefix(s: &str) -> Option<(bool, &str)> {
    let t = s.trim_start();
    for (pat, checked) in [
        ("[ ]", false),
        ("[x]", true),
        ("[X]", true),
        ("[×]", true), // Claude Code ASCII checkboxOn (U+00D7 multiplication sign)
        ("[✓]", true),
        ("[✔]", true),
        ("[●]", true),
        ("( )", false),
        ("(*)", true),
        ("☐", false),
        ("□", false),
        ("☒", true), // Claude Code Unicode checkboxOn (U+2612 ballot box with X)
        ("☑", true),
        ("■", true),
        ("◉", true),
        ("◯", false),
    ] {
        if let Some(rest) = t.strip_prefix(pat) {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                return Some((checked, rest.trim_start()));
            }
        }
    }
    None
}

fn parse_number_prefix(s: &str) -> Option<(u32, &str)> {
    let t = s.trim_start();
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    let after = &t[digits.len()..];
    let rest = after
        .strip_prefix(". ")
        .or_else(|| after.strip_prefix(") "))?;
    let num = digits.parse::<u32>().ok()?;
    Some((num, rest.trim_start()))
}

fn looks_like_free_text(label: &str) -> bool {
    let l = label.trim().to_ascii_lowercase();
    l.starts_with("type something")
        || l == "other"
        || l.starts_with("other ")
        || l.starts_with("other:")
        || l.starts_with("other (")
        || l.starts_with("chat about this")
        || l.contains("tell claude what to do")
        || l.contains("tell codex what to do")
        || l.contains("tell the agent what to do")
        || l.contains("something else")
        || l.starts_with("custom")
}

fn looks_like_submit(label: &str) -> bool {
    let l = label.trim().to_ascii_lowercase();
    l == "submit"
        || l == "submit answers"
        || l.starts_with("submit ")
        || l == "review"
        || l == "confirm"
        || l == "done"
        || l == "next"
        || l == "continue"
}

fn is_standalone_submit_line(
    line: &str,
    expect_pointer_col: usize,
    text_col: usize,
) -> Option<RawOpt> {
    let lead_spaces = line.chars().take_while(|c| *c == ' ').count();
    let trimmed_start = line.trim_start();
    let rest = if let Some((_, r)) = strip_pointer(trimmed_start) {
        if lead_spaces.abs_diff(expect_pointer_col) > 3 {
            return None;
        }
        r.trim()
    } else {
        if lead_spaces < expect_pointer_col || lead_spaces > text_col + 6 {
            return None;
        }
        trimmed_start.trim()
    };
    let low = rest.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "next" | "submit" | "submit answers" | "review"
    ) {
        return Some(RawOpt {
            line_idx: 0,
            number: None,
            label: rest.to_string(),
            description: String::new(),
            has_checkbox: false,
            checked: false,
            hotkey: None,
        });
    }
    None
}

fn looks_like_recommended(label: &str) -> bool {
    let l = label.to_ascii_lowercase();
    l.contains("(recommended)") || l.contains("[recommended]")
}

fn clean_recommended_label(label: &str) -> (String, bool) {
    let rec = looks_like_recommended(label);
    if !rec {
        return (label.to_string(), false);
    }
    let cleaned = label
        .replace("(Recommended)", "")
        .replace("(recommended)", "")
        .replace("[Recommended]", "")
        .replace("[recommended]", "")
        .trim()
        .to_string();
    (
        if cleaned.is_empty() {
            label.to_string()
        } else {
            cleaned
        },
        true,
    )
}

fn split_two_col_desc(s: &str) -> (String, String) {
    // Codex MCP / CLI pickers place a description after 2+ spaces on the same line,
    // e.g. `Allow                   Run the tool and continue.`
    if let Some(pos) = s.find("  ") {
        let left = s[..pos].trim();
        let right = s[pos..].trim();
        if !left.is_empty() && !right.is_empty() && right.len() >= 6 {
            return (left.to_string(), right.to_string());
        }
    }
    (s.trim().to_string(), String::new())
}

fn extract_hotkey_label(s: &str) -> (String, Option<String>) {
    let t = s.trim_end();
    if let Some(open) = t.rfind(" (") {
        if let Some(inner) = t[open + 2..].strip_suffix(')') {
            let low = inner.trim().to_ascii_lowercase();
            let valid = matches!(
                low.as_str(),
                "y" | "n" | "p" | "a" | "d" | "esc" | "tab" | "shift+tab" | "esc or n"
            );
            if valid {
                return (t[..open].trim_end().to_string(), Some(low));
            }
        }
    }
    (t.to_string(), None)
}

fn parse_step_header(line: &str) -> Option<Vec<InteractiveStep>> {
    let t = line.trim();
    if !(t.contains('←') || t.contains('→')) {
        return None;
    }
    let inner = t.trim_start_matches('←').trim_end_matches('→').trim();
    if inner.is_empty() {
        return None;
    }
    let mut steps = vec![];
    // Split on 2+ spaces or step marker characters.
    let mut cur_checked = false;
    let mut cur_text = String::new();
    let mut has_marker = false;
    let flush =
        |steps: &mut Vec<InteractiveStep>, checked: bool, text: &mut String, seen: &mut bool| {
            let lbl = text.trim().to_string();
            text.clear();
            if !lbl.is_empty() {
                let is_submit = lbl.eq_ignore_ascii_case("submit");
                steps.push(InteractiveStep {
                    label: lbl,
                    checked,
                    is_submit,
                });
                *seen = false;
            }
        };
    for ch in inner.chars() {
        match ch {
            '□' | '☐' => {
                if has_marker || !cur_text.trim().is_empty() {
                    flush(&mut steps, cur_checked, &mut cur_text, &mut has_marker);
                }
                cur_checked = false;
                has_marker = true;
            }
            '☑' | '■' | '✓' | '✔' => {
                if has_marker || !cur_text.trim().is_empty() {
                    flush(&mut steps, cur_checked, &mut cur_text, &mut has_marker);
                }
                cur_checked = true;
                has_marker = true;
            }
            _ => cur_text.push(ch),
        }
    }
    flush(&mut steps, cur_checked, &mut cur_text, &mut has_marker);
    if steps.len() >= 2 {
        Some(steps)
    } else {
        None
    }
}

fn is_footer_hint_line(line: &str) -> bool {
    let l = line.trim().to_ascii_lowercase();
    if l.is_empty() {
        return false;
    }
    l.contains("enter to select")
        || l.contains("enter to confirm")
        || l.contains("enter to submit")
        || l.contains("press enter to")
        || l.contains("esc to cancel")
        || l.contains("space to toggle")
        || l.contains("↑/↓")
        || l.contains("navigate")
        || l.contains("to confirm or esc")
}

fn has_interactive_cue(lines: &[&str], options: &[RawOpt], steps: &[InteractiveStep]) -> bool {
    if !steps.is_empty() {
        return true;
    }
    if options.iter().any(|o| o.has_checkbox) {
        return true;
    }
    if options
        .iter()
        .any(|o| looks_like_free_text(&o.label) || looks_like_recommended(&o.label))
    {
        return true;
    }
    if lines.iter().any(|l| is_footer_hint_line(l)) {
        return true;
    }
    let joined = lines.join("\n").to_ascii_lowercase();
    joined.contains("do you want to")
        || joined.contains("would you like to")
        || joined.contains("requesting permission")
        || joined.contains("run this command")
        || joined.contains("trust this folder")
        || joined.contains("trust the contents")
        || joined.contains("allow this command")
        || joined.contains("allow the ")
        || joined.contains("bypass permissions mode")
        || joined.contains("ready to execute")
        || joined.contains("choose ")
        || joined.contains("select ")
}

#[derive(Debug, Clone)]
struct RawOpt {
    line_idx: usize,
    number: Option<u32>,
    label: String,
    description: String,
    has_checkbox: bool,
    checked: bool,
    hotkey: Option<String>,
}

fn parse_option_line(line: &str, expect_pointer_col: usize, text_col: usize) -> Option<RawOpt> {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= text_col {
        return None;
    }
    let lead_spaces = chars.iter().take_while(|c| **c == ' ').count();
    let trimmed_start = line.trim_start();

    let (_, after_ptr, body_col) = if let Some((_, rest)) = strip_pointer(trimmed_start) {
        if lead_spaces.abs_diff(expect_pointer_col) > 2 {
            return None;
        }
        (true, rest, lead_spaces + 2)
    } else {
        // Unselected option must start near `text_col` (allow +/-2 cols for 2-digit numbers or alignment)
        if lead_spaces.abs_diff(text_col) > 2 {
            return None;
        }
        (false, trimmed_start, lead_spaces)
    };
    let _ = body_col;
    if after_ptr.is_empty() {
        return None;
    }

    // Parse optional number prefix (`1. ` or `1) `) and optional checkbox (`[ ]`, `[x]`, `☐`, `☑`)
    let mut rest = after_ptr;
    let mut number = None;
    let mut has_checkbox = false;
    let mut checked = false;

    if let Some((chk, r)) = parse_checkbox_prefix(rest) {
        has_checkbox = true;
        checked = chk;
        rest = r;
    }
    if let Some((num, r)) = parse_number_prefix(rest) {
        number = Some(num);
        rest = r;
        if !has_checkbox {
            if let Some((chk, r2)) = parse_checkbox_prefix(rest) {
                has_checkbox = true;
                checked = chk;
                rest = r2;
            }
        }
    }
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (left, desc) = split_two_col_desc(rest);
    let (label, hotkey) = extract_hotkey_label(&left);
    if label.is_empty() {
        return None;
    }

    Some(RawOpt {
        line_idx: 0,
        number,
        label,
        description: desc,
        has_checkbox,
        checked,
        hotkey,
    })
}

fn looks_like_unnumbered_choice(label: &str) -> bool {
    let t = label.trim();
    if t.ends_with('?') {
        return false;
    }
    let l = t.to_ascii_lowercase();
    l.starts_with("yes")
        || l.starts_with("no")
        || l.starts_with("allow")
        || l.starts_with("always allow")
        || l.starts_with("deny")
        || l.starts_with("cancel")
        || l.starts_with("continue")
        || l.starts_with("exit")
        || l.starts_with("reject")
        || l.starts_with("run ")
        || l.starts_with("skip")
        || l.starts_with("add ")
        || l.starts_with("trust")
        || l.starts_with("submit")
        || l.starts_with("other")
        || l.starts_with("type something")
}

fn extract_question_and_steps(
    lines: &[&str],
    first_opt_line: usize,
) -> (Vec<InteractiveStep>, String, String, String) {
    let mut steps = vec![];
    let mut title = String::new();
    let mut question_lines: Vec<String> = vec![];
    let mut detail_lines: Vec<String> = vec![];

    let start = first_opt_line.saturating_sub(22);
    let mut step_line_idx: Option<usize> = None;
    for (idx, l) in lines[start..first_opt_line].iter().enumerate() {
        if let Some(parsed) = parse_step_header(l) {
            steps = parsed;
            step_line_idx = Some(start + idx);
        }
    }

    // Collect non-rule, non-empty text lines between the step header (or last horizontal rule)
    // and the first option line.
    let mut scan_from = step_line_idx.map(|i| i + 1).unwrap_or(start);
    if step_line_idx.is_none() {
        if let Some(rel_rule) = lines[scan_from..first_opt_line]
            .iter()
            .rposition(|l| is_rule(l) || l.trim_start().starts_with('╭'))
        {
            // Keep up to 1 line above rule if below rule is empty, otherwise start after rule
            let after_rule = scan_from + rel_rule + 1;
            if lines[after_rule..first_opt_line]
                .iter()
                .any(|l| !l.trim().is_empty())
            {
                scan_from = after_rule;
            }
        }
    }

    let mut raw_above: Vec<String> = vec![];
    for l in &lines[scan_from..first_opt_line] {
        let t = l.trim();
        if t.is_empty() || is_rule(t) || t.starts_with('╭') || t.starts_with('╰') {
            if !raw_above.is_empty() {
                raw_above.push(String::new());
            }
            continue;
        }
        // Ignore live spinner / status chrome above the dialog
        if t.starts_with('✻') || t.starts_with('✶') || t.starts_with('⠋') {
            continue;
        }
        raw_above.push(t.to_string());
    }
    while raw_above.last().is_some_and(|s| s.is_empty()) {
        raw_above.pop();
    }

    // Split into paragraphs separated by blank lines
    let mut paras: Vec<Vec<String>> = vec![];
    let mut cur: Vec<String> = vec![];
    for l in raw_above {
        if l.is_empty() {
            if !cur.is_empty() {
                paras.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(l);
        }
    }
    if !cur.is_empty() {
        paras.push(cur);
    }

    if let Some(last_p) = paras.pop() {
        question_lines = last_p;
    }
    if !paras.is_empty() {
        let first_p = paras.remove(0);
        if first_p.len() == 1 && first_p[0].len() <= 48 && !first_p[0].ends_with('?') {
            title = first_p[0].clone();
        } else {
            detail_lines.extend(first_p);
        }
        for p in paras {
            detail_lines.extend(p);
        }
    }

    let question = question_lines.join(" ").trim().to_string();
    let detail = detail_lines.join("\n").trim().to_string();
    (steps, title, question, detail)
}

/// Parse an active interactive CLI prompt from the full live terminal screen.
/// Works across Claude Code, Qwen4 (Claude/OpenCode/Qwen Code), Antigravity,
/// Codex, Cursor, Grok Build, and OpenCode.
pub fn parse_interactive_prompt(h: Harness, screen: &str) -> Option<InteractivePrompt> {
    let lines: Vec<&str> = screen.lines().map(unbox).collect();
    if lines.is_empty() {
        return None;
    }

    // First, try our rich screen-level parser (handles multi-select checkboxes,
    // multi-step headers, wrapped option descriptions, Claude/Qwen4/Agy/Codex/Grok/OpenCode).
    if let Some(rich) = parse_rich_choice_block(&lines) {
        return Some(rich);
    }

    // Fallback: wrap any harness-specific permission/trust/plan prompt parsed by `prompt_cli`
    // (especially Cursor's arrow/hotkey/bracket layout and Antigravity's narrow trust prompt).
    let base = crate::prompt_cli::parse_prompt_for(h, screen)?;
    let req = crate::prompt_cli::describe_request_for(h, screen);
    let kind_str = match base.kind {
        PromptKind::Permission => "permission",
        PromptKind::Trust => "trust",
        PromptKind::Plan => "plan",
        PromptKind::Bypass => "bypass",
        PromptKind::Other => "choice",
    };
    let footer_hint = lines
        .iter()
        .rev()
        .take(6)
        .find(|l| is_footer_hint_line(l))
        .map(|l| l.trim().to_string())
        .unwrap_or_default();

    let options: Vec<InteractiveOption> = base
        .options
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let (clean_lbl, recommended) = clean_recommended_label(&o.label);
            let hk = base
                .hotkeys
                .get(i)
                .and_then(|k| k.as_ref())
                .and_then(|bytes| hotkey_name(bytes));
            InteractiveOption {
                index: i,
                number: o.number,
                label: clean_lbl.clone(),
                description: String::new(),
                checked: false,
                selected: i == base.selected,
                is_free_text: looks_like_free_text(&clean_lbl),
                is_submit: looks_like_submit(&clean_lbl),
                recommended,
                hotkey: hk,
            }
        })
        .collect();

    let title = req.as_ref().map(|r| r.tool.clone()).unwrap_or_default();
    let detail = req.as_ref().map(|r| r.detail.clone()).unwrap_or_default();
    let question = req
        .as_ref()
        .map(|r| r.question.clone())
        .filter(|q| !q.is_empty())
        .unwrap_or_else(|| "Choose an option".into());

    let can_submit = options.iter().any(|o| o.is_submit);
    let submit_label = options
        .iter()
        .find(|o| o.is_submit)
        .map(|o| o.label.clone())
        .unwrap_or_default();

    Some(InteractivePrompt {
        kind: kind_str.into(),
        title,
        question,
        detail,
        multi_select: false,
        selected: base.selected.min(options.len().saturating_sub(1)),
        steps: vec![],
        options,
        can_cancel: true,
        can_submit,
        has_tabs: false,
        submit_label,
        footer_hint,
    })
}

fn parse_rich_choice_block(lines: &[&str]) -> Option<InteractivePrompt> {
    // Search bottom-up for an active pointer line (`❯`, `›`, `>`, `▶`, `→`) in the bottom 36 lines.
    let min_line = lines.len().saturating_sub(36);
    let mut candidates: Vec<usize> = vec![];
    for i in (min_line..lines.len()).rev() {
        let t = lines[i].trim_start();
        let Some((ptr, rest)) = strip_pointer(t) else {
            continue;
        };
        if rest.trim().is_empty() {
            continue;
        }
        // Ignore the idle chat composer line immediately below a horizontal rule (e.g. `────\n❯ `)
        let under_rule = i > 0 && is_rule(lines[i - 1]);
        if under_rule
            && !rest.chars().next().is_some_and(|c| c.is_ascii_digit())
            && parse_checkbox_prefix(rest).is_none()
        {
            continue;
        }
        // Ignore shell prompt or chat user echo lines like `› What is the marker...` when there's no option block around them.
        // We validate option blocks below.
        let _ = ptr;
        candidates.push(i);
    }

    for sel_line_idx in candidates {
        let sel_line = lines[sel_line_idx];
        let ptr_col = sel_line.chars().take_while(|c| *c == ' ').count();
        let text_col = ptr_col + 2;

        let Some(mut first_opt) = parse_option_line(sel_line, ptr_col, text_col) else {
            continue;
        };
        first_opt.line_idx = sel_line_idx;
        let mut want_numbered = first_opt.number.is_some();
        let mut want_checkbox = first_opt.has_checkbox;
        let first_is_submit =
            !want_numbered && !want_checkbox && looks_like_submit(&first_opt.label);

        // Walk upward to collect preceding options and their wrapped descriptions.
        let mut above: Vec<RawOpt> = vec![];
        let mut i = sel_line_idx;
        let mut pending_desc: Vec<String> = vec![];
        while i > 0 {
            i -= 1;
            let l = lines[i];
            let trimmed = l.trim();
            if trimmed.is_empty() {
                break;
            }
            if is_rule(trimmed) {
                break;
            }
            if let Some(mut sub) = is_standalone_submit_line(l, ptr_col, text_col) {
                if want_numbered || want_checkbox {
                    sub.line_idx = i;
                    above.push(sub);
                    continue;
                }
            }
            if let Some(mut opt) = parse_option_line(l, ptr_col, text_col) {
                if first_is_submit
                    && !want_numbered
                    && !want_checkbox
                    && (opt.number.is_some() || opt.has_checkbox)
                {
                    want_numbered = opt.number.is_some();
                    want_checkbox = opt.has_checkbox;
                }
                let compatible = opt.number.is_some() == want_numbered
                    && (opt.has_checkbox == want_checkbox || want_numbered);
                if compatible && (want_numbered || want_checkbox || above.len() < 7) {
                    opt.line_idx = i;
                    if !pending_desc.is_empty() {
                        pending_desc.reverse();
                        let extra = pending_desc.join(" ");
                        if opt.description.is_empty() {
                            opt.description = extra;
                        } else {
                            opt.description = format!("{} {extra}", opt.description);
                        }
                        pending_desc.clear();
                    }
                    above.push(opt);
                    continue;
                }
            }
            let indent = l.chars().take_while(|c| *c == ' ').count();
            if indent > text_col + 1 && (want_numbered || want_checkbox) && !is_footer_hint_line(l)
            {
                pending_desc.push(trimmed.to_string());
                continue;
            }
            break;
        }
        above.reverse();

        if !want_numbered && !want_checkbox {
            above.retain(|o| looks_like_unnumbered_choice(&o.label));
            if !looks_like_unnumbered_choice(&first_opt.label) {
                continue;
            }
        }

        let mut opts: Vec<RawOpt> = above;
        let selected_idx = opts.len();
        opts.push(first_opt);

        // Walk downward to collect following options & descriptions (allowing 1 separator rule
        // before trailing numbered items like `4. Chat about this`).
        let mut j = sel_line_idx + 1;
        let mut crossed_rule = false;
        while j < lines.len() {
            let l = lines[j];
            let trimmed = l.trim();
            if trimmed.is_empty() {
                if crossed_rule {
                    break;
                }
                // Look ahead 1 line in case a numbered option or standalone Next/Submit follows a blank line
                if j + 1 < lines.len()
                    && (parse_option_line(lines[j + 1], ptr_col, text_col)
                        .is_some_and(|o| o.number.is_some() == want_numbered)
                        || is_standalone_submit_line(lines[j + 1], ptr_col, text_col).is_some())
                {
                    j += 1;
                    continue;
                }
                break;
            }
            if is_footer_hint_line(trimmed) {
                break;
            }
            if is_rule(trimmed) {
                if want_numbered && !crossed_rule {
                    // Only cross the rule if the very next non-empty line continues numbering
                    let next_opt = lines[j + 1..]
                        .iter()
                        .find(|nl| !nl.trim().is_empty())
                        .and_then(|nl| parse_option_line(nl, ptr_col, text_col));
                    if let Some(no) = next_opt {
                        let prev_num = opts.iter().rev().find_map(|o| o.number).unwrap_or(0);
                        if no.number == Some(prev_num + 1) {
                            crossed_rule = true;
                            j += 1;
                            continue;
                        }
                    }
                }
                break;
            }
            if let Some(mut sub) = is_standalone_submit_line(l, ptr_col, text_col) {
                if want_numbered || want_checkbox {
                    sub.line_idx = j;
                    opts.push(sub);
                    j += 1;
                    continue;
                }
            }
            if let Some(mut opt) = parse_option_line(l, ptr_col, text_col) {
                let compatible = opt.number.is_some() == want_numbered
                    && (opt.has_checkbox == want_checkbox || want_numbered);
                if compatible {
                    if !want_numbered && !want_checkbox && !looks_like_unnumbered_choice(&opt.label)
                    {
                        break;
                    }
                    opt.line_idx = j;
                    opts.push(opt);
                    j += 1;
                    continue;
                }
            }
            let indent = l.chars().take_while(|c| *c == ' ').count();
            if indent > text_col && (want_numbered || want_checkbox) {
                if let Some(last) = opts.last_mut() {
                    if last.description.is_empty() {
                        last.description = trimmed.to_string();
                    } else {
                        last.description = format!("{} {trimmed}", last.description);
                    }
                }
                j += 1;
                continue;
            }
            break;
        }

        if opts.len() < 2 {
            continue;
        }

        // For numbered lists, verify numbered options are strictly ascending (allowing an unnumbered
        // `Next` / `Submit` action row between `Type something` and `Chat about this`).
        if want_numbered {
            let nums: Vec<u32> = opts.iter().filter_map(|o| o.number).collect();
            let non_submit_unnumbered = opts
                .iter()
                .filter(|o| o.number.is_none() && !looks_like_submit(&o.label))
                .count();
            if nums.len() < 2
                || non_submit_unnumbered > 0
                || !nums.windows(2).all(|w| w[1] == w[0] + 1)
            {
                continue;
            }
        }

        let first_line = opts[0].line_idx;
        let (steps, title, question, detail) = extract_question_and_steps(lines, first_line);

        let tail_start = first_line.saturating_sub(14);
        let tail_slice = &lines[tail_start..];
        if !has_interactive_cue(tail_slice, &opts, &steps) {
            continue;
        }

        let multi_select = opts.iter().any(|o| o.has_checkbox);
        let has_tabs = !steps.is_empty();
        let footer_hint = lines[j..]
            .iter()
            .find(|l| is_footer_hint_line(l))
            .map(|l| l.trim().to_string())
            .unwrap_or_default();

        let screen_low = tail_slice.join("\n").to_ascii_lowercase();
        let kind = if screen_low.contains("bypass permissions mode") {
            "bypass"
        } else if screen_low.contains("trust this folder")
            || screen_low.contains("trust the contents")
            || screen_low.contains("accessing workspace")
        {
            "trust"
        } else if screen_low.contains("ready to execute") || screen_low.contains("keep planning") {
            "plan"
        } else if screen_low.contains("do you want to")
            || screen_low.contains("would you like to")
            || screen_low.contains("requesting permission")
            || screen_low.contains("run this command")
            || screen_low.contains("allow this command")
            || (screen_low.contains("allow the ") && screen_low.contains("to run tool"))
        {
            "permission"
        } else if multi_select {
            "multi_select"
        } else {
            "question"
        };

        let options: Vec<InteractiveOption> = opts
            .into_iter()
            .enumerate()
            .map(|(idx, o)| {
                let (clean_lbl, recommended) = clean_recommended_label(&o.label);
                InteractiveOption {
                    index: idx,
                    number: o.number,
                    is_free_text: looks_like_free_text(&clean_lbl),
                    is_submit: looks_like_submit(&clean_lbl),
                    label: clean_lbl,
                    description: o.description,
                    checked: o.checked,
                    selected: idx == selected_idx,
                    recommended,
                    hotkey: o.hotkey,
                }
            })
            .collect();

        let submit_label = options
            .iter()
            .find(|o| o.is_submit)
            .map(|o| o.label.clone())
            .unwrap_or_else(|| {
                if has_tabs {
                    "Next".into()
                } else {
                    "Submit".into()
                }
            });
        let can_submit = multi_select || has_tabs || options.iter().any(|o| o.is_submit);
        let can_cancel = !footer_hint.is_empty()
            || screen_low.contains("esc")
            || matches!(kind, "question" | "multi_select" | "permission" | "plan");

        return Some(InteractivePrompt {
            kind: kind.into(),
            title,
            question: if question.is_empty() {
                "Choose an option".into()
            } else {
                question
            },
            detail,
            multi_select,
            selected: selected_idx,
            steps,
            options,
            can_cancel,
            can_submit,
            has_tabs,
            submit_label,
            footer_hint,
        });
    }

    None
}

fn hotkey_name(bytes: &[u8]) -> Option<String> {
    match bytes {
        b"\x1b" => Some("esc".into()),
        b"\t" => Some("tab".into()),
        b"\x1b[Z" => Some("shift+tab".into()),
        [b] if b.is_ascii_alphanumeric() => Some((*b as char).to_ascii_lowercase().to_string()),
        _ => None,
    }
}

fn hotkey_bytes(name: &str) -> Option<Vec<u8>> {
    match name.trim().to_ascii_lowercase().as_str() {
        "esc" => Some(vec![0x1b]),
        "tab" => Some(vec![b'\t']),
        "shift+tab" => Some(b"\x1b[Z".to_vec()),
        "esc or n" => Some(b"n".to_vec()),
        s if s.len() == 1 && s.bytes().all(|b| b.is_ascii_alphanumeric()) => {
            Some(s.as_bytes().to_vec())
        }
        _ => None,
    }
}

fn arrow_moves(from: usize, to: usize, app_cursor: bool) -> Vec<u8> {
    let (up, down): (&[u8], &[u8]) = if app_cursor {
        (b"\x1bOA", b"\x1bOB")
    } else {
        (b"\x1b[A", b"\x1b[B")
    };
    let mut out = vec![];
    if to > from {
        for _ in 0..(to - from) {
            out.extend_from_slice(down);
        }
    } else {
        for _ in 0..(from - to) {
            out.extend_from_slice(up);
        }
    }
    out
}

/// Compute the exact raw PTY keystrokes needed to perform `action` on `prompt`.
pub fn keys_for_action(
    prompt: &InteractivePrompt,
    action: InteractiveAction,
    app_cursor: bool,
) -> Vec<u8> {
    match action {
        InteractiveAction::Cancel => vec![0x1b],
        InteractiveAction::Submit => {
            // If the prompt has an explicit `Next` / `Submit` / `Submit answers` row,
            // move cursor directly to that row and press Enter!
            // (In Claude Code's MultiSelect, pressing Enter on a checkbox option only toggles it.)
            if let Some(sub) = prompt.options.iter().find(|o| o.is_submit) {
                let mut out = arrow_moves(prompt.selected, sub.index, app_cursor);
                out.push(b'\r');
                return out;
            }
            if prompt.multi_select && prompt.has_tabs {
                return if app_cursor {
                    b"\x1bOC".to_vec()
                } else {
                    b"\x1b[C".to_vec()
                };
            }
            vec![b'\r']
        }
        InteractiveAction::TabNext => {
            if app_cursor {
                b"\x1bOC".to_vec()
            } else {
                b"\x1b[C".to_vec()
            }
        }
        InteractiveAction::TabPrev => {
            if app_cursor {
                b"\x1bOD".to_vec()
            } else {
                b"\x1b[D".to_vec()
            }
        }
        InteractiveAction::Toggle(idx) => {
            let target = idx.min(prompt.options.len().saturating_sub(1));
            let mut out = arrow_moves(prompt.selected, target, app_cursor);
            out.push(b' ');
            out
        }
        InteractiveAction::Select(idx) => {
            let target = idx.min(prompt.options.len().saturating_sub(1));
            if prompt.multi_select {
                let mut out = arrow_moves(prompt.selected, target, app_cursor);
                out.push(b' ');
                return out;
            }
            if let Some(hk) = prompt.options.get(target).and_then(|o| o.hotkey.as_deref()) {
                if let Some(bytes) = hotkey_bytes(hk) {
                    return bytes;
                }
            }
            let mut out = arrow_moves(prompt.selected, target, app_cursor);
            out.push(b'\r');
            out
        }
    }
}

/// Keystrokes to activate a custom free-text option (returns `(pre_keys, needs_enter_before_text)`).
pub fn pre_keys_for_custom(
    prompt: &InteractivePrompt,
    idx: usize,
    app_cursor: bool,
) -> (Vec<u8>, bool) {
    let target = idx.min(prompt.options.len().saturating_sub(1));
    let opt = prompt.options.get(target);
    let is_inline_type = opt
        .map(|o| o.label.to_ascii_lowercase().starts_with("type something"))
        .unwrap_or(false);
    if let Some(hk) = opt.and_then(|o| o.hotkey.as_deref()) {
        if let Some(bytes) = hotkey_bytes(hk) {
            return (bytes, false);
        }
    }
    let mut out = arrow_moves(prompt.selected, target, app_cursor);
    if !is_inline_type {
        out.push(b'\r');
    }
    (out, !is_inline_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/tests/fixtures/screens/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn parses_qwen_claude_multiselect_wizard_from_user_screenshot() {
        let screen = "\
──────────────────────────────────────────────────────────────
 ← □ Tool type  □ Language  ✓ Submit →
What kind of hacking tools should I build in /Users/dan/hack?
> 1. [ ] Security / pentest kit
         CLI tools for recon, port scanning, HTTP probing,
         enumeration, header checks, etc. (Python or shell)
  2. [ ] Web hacking tools
         A small web app or single-page tool — e.g. a scanner,
         playground, or request builder
  3. [ ] Generic utility scripts
         A grab-bag of handy daily-driver scripts (file helpers)
  4. [ ] Type something.
";
        let p = parse_interactive_prompt(Harness::Qwen, screen).expect("must parse multi-select");
        assert_eq!(p.kind, "multi_select");
        assert!(p.multi_select);
        assert!(p.has_tabs);
        assert_eq!(p.steps.len(), 3);
        assert_eq!(p.steps[0].label, "Tool type");
        assert!(!p.steps[0].checked);
        assert_eq!(p.steps[1].label, "Language");
        assert_eq!(p.steps[2].label, "Submit");
        assert!(p.steps[2].checked);
        assert!(p.steps[2].is_submit);
        assert_eq!(
            p.question,
            "What kind of hacking tools should I build in /Users/dan/hack?"
        );
        assert_eq!(p.options.len(), 4);
        assert_eq!(p.selected, 0);
        assert_eq!(p.options[0].label, "Security / pentest kit");
        assert!(p.options[0].description.contains("port scanning"));
        assert!(p.options[0].description.contains("Python or shell"));
        assert!(!p.options[0].checked);
        assert!(p.options[0].selected);
        assert_eq!(p.options[1].label, "Web hacking tools");
        assert!(p.options[1].description.contains("request builder"));
        assert_eq!(p.options[3].label, "Type something.");
        assert!(p.options[3].is_free_text);

        // Toggling option 2 (index 1) sends Down + Space
        assert_eq!(
            keys_for_action(&p, InteractiveAction::Toggle(1), false),
            b"\x1b[B "
        );
        // Switching step tab sends Right arrow
        assert_eq!(
            keys_for_action(&p, InteractiveAction::TabNext, false),
            b"\x1b[C"
        );
    }

    #[test]
    fn parses_claude_ask_question_fixture() {
        let p = parse_interactive_prompt(Harness::Claude, &fixture("ask_question"))
            .expect("must parse ask_question fixture");
        assert_eq!(p.kind, "question");
        assert!(!p.multi_select);
        assert_eq!(p.steps.len(), 2);
        assert!(p.question.contains("How should I open it for the test?"));
        assert_eq!(p.options.len(), 4);
        assert_eq!(p.options[0].label, "Allow only this Mac's IP");
        assert!(p.options[0].description.contains("public address"));
        assert_eq!(p.options[1].label, "Open to everyone");
        assert!(p.options[2].is_free_text);
        assert_eq!(p.options[3].label, "Chat about this");
        assert!(p.options[3].is_free_text);
        assert_eq!(
            keys_for_action(&p, InteractiveAction::Select(1), false),
            b"\x1b[B\r"
        );
    }

    #[test]
    fn parses_all_other_harness_prompts() {
        // Antigravity permission
        let agy = parse_interactive_prompt(Harness::Antigravity, &fixture("antigravity_approval"))
            .expect("antigravity_approval");
        assert_eq!(agy.kind, "permission");
        assert_eq!(agy.options.len(), 4);
        assert_eq!(agy.options[0].label, "Yes, run command");

        // Antigravity ask_question with Recommended + Other
        let agy_q = "\
Which test framework should we configure?
> 1. Vitest (Recommended)
     Fast Vite-native runner with TypeScript support
  2. Jest
     Classic test runner
  3. Other

  ↑/↓ Navigate · Enter to select · Esc to cancel
";
        let p = parse_interactive_prompt(Harness::Antigravity, agy_q).expect("agy ask_question");
        assert_eq!(p.kind, "question");
        assert_eq!(p.options.len(), 3);
        assert_eq!(p.options[0].label, "Vitest");
        assert!(p.options[0].recommended);
        assert!(p.options[0].description.contains("Vite-native"));
        assert!(p.options[2].is_free_text);

        // Codex MCP two-column approval
        let cdx = parse_interactive_prompt(Harness::Codex, &fixture("codex_mcp_approval"))
            .expect("codex_mcp_approval");
        assert_eq!(cdx.kind, "permission");
        assert_eq!(cdx.options.len(), 4);
        assert_eq!(cdx.options[0].label, "Allow");
        assert!(cdx.options[0].description.contains("Run the tool"));

        // Cursor approval (hotkey fallback)
        let cur = parse_interactive_prompt(Harness::Cursor, &fixture("cursor_approval"))
            .expect("cursor_approval");
        assert_eq!(cur.kind, "permission");
        assert!(cur.options.len() >= 3);
        assert_eq!(cur.options[0].hotkey.as_deref(), Some("y"));
        assert_eq!(
            keys_for_action(&cur, InteractiveAction::Select(0), false),
            b"y"
        );

        // Grok permission
        let grk = parse_interactive_prompt(Harness::Grok, &fixture("grok_permission"))
            .expect("grok_permission");
        assert_eq!(grk.kind, "permission");
        assert_eq!(grk.options.len(), 4);
        assert_eq!(grk.options[0].label, "Allow once");

        // Claude plan approval
        let plan = parse_interactive_prompt(Harness::Claude, &fixture("plan_approval"))
            .expect("plan_approval");
        assert_eq!(plan.kind, "plan");
        assert_eq!(plan.options.len(), 3);
    }

    #[test]
    fn parses_claude_checked_multiplication_glyph_and_next_submit_row() {
        let screen = "\
──────────────────────────────────────────────────────────────
 ← □ Tool type  □ Language  ✓ Submit →
What kind of hacking tools should I build in /Users/dan/hack?
> 1. [×] Security / pentest kit
         CLI tools for recon, port scanning
  2. [ ] Web hacking tools
         A small web app or single-page tool
  3. ☒ Generic utility scripts
         Daily-driver scripts
  4. [ ] JS/canvas doodads
         Interactive graphics
  5. Type something
     Next
──────────────────────────────────────────────────────────────
  6. Chat about this
";
        let p = parse_interactive_prompt(Harness::Qwen, screen)
            .expect("must parse checked multi-select");
        assert!(p.multi_select);
        assert!(
            p.options[0].checked,
            "must recognize Claude [×] (U+00D7) as checked"
        );
        assert!(!p.options[1].checked);
        assert!(
            p.options[2].checked,
            "must recognize Claude ☒ (U+2612) as checked"
        );
        assert_eq!(p.options[4].label, "Type something");
        assert!(
            p.options[4].description.is_empty(),
            "Next must NOT be swallowed as description of Type something"
        );
        assert_eq!(p.options[5].label, "Next");
        assert!(p.options[5].is_submit);
        assert_eq!(p.options[6].label, "Chat about this");
        assert_eq!(p.submit_label, "Next");
        // Pressing Submit moves cursor down 5 times from index 0 to index 5 (`Next`), then Enter!
        assert_eq!(
            keys_for_action(&p, InteractiveAction::Submit, false),
            b"\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\r"
        );
    }

    #[test]
    fn no_false_positives_on_ready_working_or_done_screens() {
        for (h, name) in [
            (Harness::Claude, "input_ready"),
            (Harness::Claude, "working"),
            (Harness::Claude, "security_notes"),
            (Harness::Codex, "codex_ready"),
            (Harness::Codex, "codex_working"),
            (Harness::Codex, "codex_done"),
            (Harness::Codex, "codex_exit"),
            (Harness::Antigravity, "antigravity_ready"),
            (Harness::Antigravity, "antigravity_working"),
            (Harness::Antigravity, "antigravity_done"),
            (Harness::Cursor, "cursor_ready"),
            (Harness::Cursor, "cursor_working"),
            (Harness::Cursor, "cursor_done"),
            (Harness::Grok, "grok_ready"),
            (Harness::Grok, "grok_working"),
            (Harness::Grok, "grok_done_1069"),
            (Harness::OpenCode, "opencode_ready"),
            (Harness::OpenCode, "opencode_working"),
        ] {
            let res = parse_interactive_prompt(h, &fixture(name));
            assert!(res.is_none(), "false positive on {name} ({h:?}): {res:#?}");
        }
    }
}
