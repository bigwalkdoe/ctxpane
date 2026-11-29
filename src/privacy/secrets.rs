const REDACTED: &str = "[REDACTED_SECRET]";

pub fn redact_secrets(content: &str) -> Option<String> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    collect_github_pats(content, &mut spans);
    collect_aws_keys(content, &mut spans);
    collect_private_key_headers(content, &mut spans);
    collect_jwts(content, &mut spans);
    collect_credit_cards(content, &mut spans);

    if spans.is_empty() {
        return None;
    }

    spans.sort_by_key(|(s, e)| (*s, *e));
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in spans {
        if let Some(last) = merged.last_mut()
            && s <= last.1
        {
            last.1 = last.1.max(e);
            continue;
        }
        merged.push((s, e));
    }

    let mut out = String::with_capacity(content.len());
    let mut cursor = 0;
    for (s, e) in merged {
        if s < cursor
            || e > content.len()
            || !content.is_char_boundary(s)
            || !content.is_char_boundary(e)
        {
            continue;
        }
        out.push_str(&content[cursor..s]);
        out.push_str(REDACTED);
        cursor = e;
    }
    out.push_str(&content[cursor..]);
    Some(out)
}

fn collect_github_pats(content: &str, spans: &mut Vec<(usize, usize)>) {
    for prefix in ["ghp_", "github_pat_"] {
        let mut rest = content;
        let mut base = 0;
        while let Some(pos) = rest.find(prefix) {
            let start = base + pos;
            let after = start + prefix.len();
            let end = content[after..]
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .map(|i| after + i)
                .unwrap_or(content.len());
            let token_len = end - start;
            let min_len = if prefix == "ghp_" { 40 } else { 20 };
            if token_len >= min_len {
                spans.push((start, end));
            }
            let next = start + prefix.len();
            base = next;
            rest = &content[next..];
        }
    }
}

fn collect_aws_keys(content: &str, spans: &mut Vec<(usize, usize)>) {
    let bytes = content.as_bytes();
    let mut i = 0;
    while i + 20 <= bytes.len() {
        if (bytes[i..].starts_with(b"AKIA") || bytes[i..].starts_with(b"ASIA"))
            && bytes[i..i + 20]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            let end = i + 20;
            let boundary_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            let start_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if boundary_ok && start_ok {
                spans.push((i, end));
            }
        }
        i += 1;
    }
}

fn collect_private_key_headers(content: &str, spans: &mut Vec<(usize, usize)>) {
    const BEGIN: &str = "-----BEGIN";
    const MARKER: &str = "PRIVATE KEY-----";
    let mut rest = content;
    let mut base = 0;
    while let Some(pos) = rest.find(BEGIN) {
        let start = base + pos;
        let after_begin = start + BEGIN.len();
        if let Some(mpos) = content[after_begin..].find(MARKER) {
            let end = after_begin + mpos + MARKER.len();
            // include full header line if it contains PRIVATE KEY
            let header = &content[start..end];
            if header.contains("PRIVATE KEY") {
                spans.push((start, end));
            }
            base = end;
            rest = &content[end..];
        } else {
            base = start + BEGIN.len();
            rest = &content[base..];
        }
    }
}

fn collect_jwts(content: &str, spans: &mut Vec<(usize, usize)>) {
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if is_b64url(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_b64url(bytes[i]) {
                i += 1;
            }
            let end = i;
            let token = &content[start..end];
            if looks_like_jwt(token) {
                let start_ok = start == 0 || !is_b64url(bytes[start - 1]);
                let end_ok = end == bytes.len() || !is_b64url(bytes[end]);
                if start_ok && end_ok {
                    spans.push((start, end));
                }
            }
        } else {
            i += 1;
        }
    }
}

fn is_b64url(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.'
}

fn looks_like_jwt(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    if parts.iter().any(|p| p.len() < 10) {
        return false;
    }
    if !parts.iter().all(|p| {
        p.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    }) {
        return false;
    }
    // High-confidence: first two segments typically start with eyJ (base64url '{"')
    parts[0].starts_with("eyJ") && parts[1].starts_with("eyJ")
}

fn collect_credit_cards(content: &str, spans: &mut Vec<(usize, usize)>) {
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut digits = Vec::new();
            let mut j = i;
            while j < bytes.len()
                && (bytes[j].is_ascii_digit() || bytes[j] == b' ' || bytes[j] == b'-')
            {
                if bytes[j].is_ascii_digit() {
                    digits.push(bytes[j] - b'0');
                }
                j += 1;
            }
            let end = j;
            if digits.len() >= 13 && digits.len() <= 19 && luhn_ok(&digits) {
                let start_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
                let end_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
                if start_ok && end_ok {
                    spans.push((start, end));
                }
            }
            i = end.max(start + 1);
        } else {
            i += 1;
        }
    }
}

fn luhn_ok(digits: &[u8]) -> bool {
    let mut sum: u32 = 0;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut val = d as u32;
        if double {
            val *= 2;
            if val > 9 {
                val -= 9;
            }
        }
        sum += val;
        double = !double;
    }
    sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_github_pat() {
        let s = "token ghp_abcdefghijklmnopqrstuvwxyzABCDEFGHIJ";
        let r = redact_secrets(s).unwrap();
        assert!(r.contains(REDACTED));
        assert!(!r.contains("ghp_"));
    }

    #[test]
    fn detects_aws_key() {
        let r = redact_secrets("key AKIAIOSFODNN7EXAMPLE").unwrap();
        assert!(!r.contains("AKIAIOSFODNN7EXAMPLE"));
    }
}
