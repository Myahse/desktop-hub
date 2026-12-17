use base64::Engine;
use imap::types::Flag;
use native_tls::TlsConnector;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub struct ImapMessage {
    pub id: String,
    pub subject: String,
    pub from: String,
    pub received_at: String,
    pub is_unread: bool,
    pub preview: String,
}

pub fn normalize_app_password(value: &str) -> String {
    value.chars().filter(|c| !c.is_whitespace()).collect()
}

pub fn test_login(email: &str, app_password: &str) -> Result<(), String> {
    let mut session = open(email, app_password)?;
    let _ = session.logout();
    Ok(())
}

pub fn fetch_inbox(email: &str, app_password: &str, limit: i64) -> Result<Vec<ImapMessage>, String> {
    let mut session = open(email, app_password)?;
    let mailbox = session
        .examine("INBOX")
        .map_err(|e| format!("Could not open inbox: {e}"))?;
    let exists = mailbox.exists;
    if exists == 0 {
        let _ = session.logout();
        return Ok(Vec::new());
    }

    let take = (limit.clamp(1, 30) as u32).min(exists);
    let start = exists.saturating_sub(take) + 1;
    let seq = format!("{start}:{exists}");
    let fetches = session
        .fetch(
            &seq,
            "(FLAGS UID BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)] BODY.PEEK[TEXT]<0.4000>)",
        )
        .map_err(|e| format!("Could not read mail: {e}"))?;

    let mut out = Vec::new();
    for msg in fetches.iter().rev() {
        let headers = msg.header().map(parse_headers).unwrap_or_default();
        let env = msg.envelope();
        let subject = first_nonempty([
            headers.subject.clone(),
            env.and_then(|e| e.subject.as_ref())
                .map(|s| decode_header(&String::from_utf8_lossy(s)))
                .unwrap_or_default(),
        ])
        .unwrap_or_else(|| "(no subject)".into());
        let from = first_nonempty([
            headers.from.clone(),
            env.and_then(|e| e.from.as_ref())
                .and_then(|list| list.first())
                .map(|a| {
                    pretty_from(&format_address(
                        a.name.as_deref(),
                        a.mailbox.as_deref(),
                        a.host.as_deref(),
                    ))
                })
                .unwrap_or_default(),
        ])
        .unwrap_or_else(|| "Unknown".into());
        let received_at = first_nonempty([
            headers.date.clone(),
            env.and_then(|e| e.date.as_ref())
                .map(|s| format_mail_date(&String::from_utf8_lossy(s)))
                .unwrap_or_default(),
        ])
        .unwrap_or_default();
        let unread = msg.flags().iter().all(|f| !matches!(f, Flag::Seen));
        let id = msg
            .uid
            .map(|u| u.to_string())
            .unwrap_or_else(|| msg.message.to_string());
        out.push(ImapMessage {
            id,
            subject,
            from,
            received_at,
            is_unread: unread,
            preview: msg
                .text()
                .map(|raw| {
                    let cleaned = clean_mail_text(&String::from_utf8_lossy(raw));
                    truncate(&cleaned.replace('\n', " "), 180)
                })
                .unwrap_or_default(),
        });
        if out.len() >= take as usize {
            break;
        }
    }
    let _ = session.logout();
    Ok(out)
}

pub fn fetch_message(email: &str, app_password: &str, id: &str) -> Result<String, String> {
    let mut session = open(email, app_password)?;
    session
        .examine("INBOX")
        .map_err(|e| format!("Could not open inbox: {e}"))?;
    let fetches = session
        .uid_fetch(id, "RFC822")
        .or_else(|_| session.fetch(id, "RFC822"))
        .map_err(|e| format!("Could not open message: {e}"))?;
    let raw = fetches
        .iter()
        .next()
        .and_then(|m| m.body())
        .ok_or_else(|| "Message not found".to_string())?;
    let text = clean_mail_text(&rfc822_to_text(raw));
    let _ = session.logout();
    if text.trim().is_empty() {
        Err("This message has no readable text".into())
    } else {
        Ok(truncate(&text, 80_000))
    }
}

fn rfc822_to_text(raw: &[u8]) -> String {
    if let Ok(mail) = mailparse::parse_mail(raw) {
        let text = extract_mail_text(&mail);
        if !text.trim().is_empty() {
            return text;
        }
    }
    html_to_readable(&String::from_utf8_lossy(raw))
}

fn extract_mail_text(mail: &mailparse::ParsedMail<'_>) -> String {
    let mut plain = Vec::new();
    let mut html = Vec::new();
    collect_bodies(mail, &mut plain, &mut html);
    let plain = plain
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .map(|s| clean_mail_text(&s));
    let html = html
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .map(|h| clean_mail_text(&html_to_readable(&h)));
    match (plain, html) {
        (Some(p), Some(h)) => {
            if looks_like_labeled_post(&p) || readability_score(&p) >= readability_score(&h) {
                p
            } else {
                h
            }
        }
        (Some(p), None) => p,
        (None, Some(h)) => h,
        (None, None) => String::new(),
    }
}

fn collect_bodies(mail: &mailparse::ParsedMail<'_>, plain: &mut Vec<String>, html: &mut Vec<String>) {
    let mime = mail.ctype.mimetype.to_ascii_lowercase();
    if mime == "text/plain" {
        if let Ok(body) = mail.get_body() {
            plain.push(body);
        }
    } else if mime == "text/html" {
        if let Ok(body) = mail.get_body() {
            html.push(body);
        }
    }
    for part in &mail.subparts {
        collect_bodies(part, plain, html);
    }
}

pub fn html_to_readable(html: &str) -> String {
    let chars: Vec<char> = html.chars().collect();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    let mut skip = false;
    while i < chars.len() {
        if chars[i] == '<' {
            let rest: String = chars[i..].iter().take(20).collect::<String>().to_ascii_lowercase();
            if rest.starts_with("<script") || rest.starts_with("<style") {
                skip = true;
            }
            if rest.starts_with("</script") || rest.starts_with("</style") {
                skip = false;
            }
            if rest.starts_with("<br")
                || rest.starts_with("</p")
                || rest.starts_with("</div")
                || rest.starts_with("</tr")
                || rest.starts_with("</h")
                || rest.starts_with("</li")
            {
                if !skip {
                    out.push('\n');
                }
            }
            while i < chars.len() && chars[i] != '>' {
                i += 1;
            }
            i += 1;
            continue;
        }
        if !skip {
            out.push(chars[i]);
        }
        i += 1;
    }
    decode_entities(&out)
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .split("\n\n\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn clean_mail_text(input: &str) -> String {
    let stripped = strip_mail_chrome(input);
    if let Some(formatted) = format_labeled_post(&stripped) {
        return formatted;
    }
    unwrap_hard_wraps(&stripped)
}

fn strip_mail_chrome(text: &str) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        let lower = t.to_ascii_lowercase();
        if t == "--" || t == "—" || t == "- -" {
            break;
        }
        if lower.starts_with("manage subscriptions")
            || lower.starts_with("unsubscribe")
            || lower.starts_with("add a comment")
            || lower.contains("oneclickunsubscribe")
            || lower.starts_with("view this email")
            || lower.starts_with("view in browser")
            || lower.starts_with("this email was sent")
            || lower.starts_with("https://subscribe.wordpress.com/")
        {
            break;
        }
        if t.starts_with("https://subscribe.") {
            continue;
        }
        lines.push(t.to_string());
    }
    lines.join("\n")
}

fn labeled_field(line: &str) -> Option<(String, String)> {
    let (key_raw, value) = line.split_once(':')?;
    let key = key_raw.trim();
    let value = value.trim();
    if key.is_empty() || value.is_empty() || key.len() > 24 || key.contains("http") {
        return None;
    }
    if !key
        .chars()
        .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '_')
    {
        return None;
    }
    let known = [
        "post",
        "title",
        "url",
        "link",
        "permalink",
        "posted",
        "date",
        "author",
        "by",
        "tags",
        "categories",
        "category",
    ];
    let padded = key_raw.contains("  ");
    if known.iter().any(|n| key.eq_ignore_ascii_case(n)) || padded {
        Some((key.to_string(), value.to_string()))
    } else {
        None
    }
}

fn looks_like_labeled_post(text: &str) -> bool {
    text.lines().filter(|l| labeled_field(l).is_some()).count() >= 3
}

fn format_labeled_post(text: &str) -> Option<String> {
    if !looks_like_labeled_post(text) {
        return None;
    }
    let mut fields = Vec::new();
    let mut rest_start = 0usize;
    for (i, line) in text.lines().enumerate() {
        if let Some(field) = labeled_field(line) {
            fields.push(field);
            rest_start = i + 1;
            continue;
        }
        if fields.len() >= 3 {
            rest_start = i;
            break;
        }
        if !line.trim().is_empty() {
            return None;
        }
    }
    let get = |names: &[&str]| -> Option<&str> {
        fields
            .iter()
            .find(|(k, _)| names.iter().any(|n| k.eq_ignore_ascii_case(n)))
            .map(|(_, v)| v.as_str())
    };
    let title = get(&["Post", "Title", "Subject"])?;
    let url = get(&["URL", "Link", "Permalink"]).unwrap_or("");
    let posted = get(&["Posted", "Date"]).unwrap_or("");
    let author = get(&["Author", "By"]).unwrap_or("");

    let mut body_lines = Vec::new();
    for line in text.lines().skip(rest_start) {
        let t = line.trim();
        let lower = t.to_ascii_lowercase();
        if lower.starts_with("continue reading")
            || lower.starts_with("read more")
            || labeled_field(t).is_some()
        {
            continue;
        }
        if !t.is_empty() {
            body_lines.push(t);
        }
    }
    let body = unwrap_hard_wraps(&body_lines.join("\n"));

    let mut out = title.trim().to_string();
    let meta = [author, posted]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if !meta.is_empty() {
        out.push_str("\n\n");
        out.push_str(&meta);
    }
    if !body.is_empty() {
        out.push_str("\n\n");
        out.push_str(&body);
    }
    if !url.is_empty() {
        out.push_str("\n\n");
        out.push_str(url);
    }
    Some(out.trim().to_string())
}

fn unwrap_hard_wraps(text: &str) -> String {
    let mut paras = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            if !current.is_empty() {
                paras.push(std::mem::take(&mut current).trim().to_string());
            }
            continue;
        }
        if t.starts_with("http://") || t.starts_with("https://") {
            if !current.is_empty() {
                paras.push(std::mem::take(&mut current).trim().to_string());
            }
            paras.push(t.to_string());
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(t);
    }
    if !current.is_empty() {
        paras.push(current.trim().to_string());
    }
    paras.join("\n\n")
}

fn readability_score(text: &str) -> i32 {
    let words = text.split_whitespace().count() as i32;
    let urls = text.matches("http").count() as i32;
    let labels = text.lines().filter(|l| labeled_field(l).is_some()).count() as i32;
    words.saturating_sub(urls * 6).saturating_sub(labels * 10)
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn truncate(value: &str, max: usize) -> String {
    let mut out: String = value.chars().take(max).collect();
    if value.chars().count() > max {
        out.push('…');
    }
    out
}

fn open(
    email: &str,
    app_password: &str,
) -> Result<imap::Session<native_tls::TlsStream<TcpStream>>, String> {
    let addr = ("imap.gmail.com", 993)
        .to_socket_addrs()
        .map_err(|e| format!("Could not resolve Gmail IMAP: {e}"))?
        .next()
        .ok_or_else(|| "Could not resolve Gmail IMAP host".to_string())?;
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(8))
        .map_err(|e| format!("Could not reach Gmail IMAP (timeout): {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(12)));
    let tls = TlsConnector::builder()
        .build()
        .map_err(|e| format!("TLS setup failed: {e}"))?;
    let tls_stream = tls
        .connect("imap.gmail.com", stream)
        .map_err(|e| format!("Could not reach Gmail IMAP: {e}"))?;
    let client = imap::Client::new(tls_stream);
    client
        .login(email.trim(), &normalize_app_password(app_password))
        .map_err(|(e, _)| {
            format!(
                "Gmail login failed ({e}). Use a 16-character App password from myaccount.google.com/apppasswords — not your normal Gmail password, and not Google Cloud."
            )
        })
}

#[derive(Default)]
struct ParsedHeaders {
    from: String,
    subject: String,
    date: String,
}

fn parse_headers(raw: &[u8]) -> ParsedHeaders {
    let unfolded = unfold_headers(&String::from_utf8_lossy(raw));
    let mut out = ParsedHeaders::default();
    for line in unfolded.lines() {
        if let Some(value) = header_line(line, "from") {
            out.from = pretty_from(&decode_header(&value));
        } else if let Some(value) = header_line(line, "subject") {
            out.subject = decode_header(&value);
        } else if let Some(value) = header_line(line, "date") {
            out.date = format_mail_date(&value);
        }
    }
    out
}

fn header_line(line: &str, name: &str) -> Option<String> {
    let (key, rest) = line.split_once(':')?;
    if !key.eq_ignore_ascii_case(name) {
        return None;
    }
    Some(rest.trim().to_string())
}

fn unfold_headers(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for (i, line) in raw.lines().enumerate() {
        if i > 0 && line.starts_with([' ', '\t']) {
            out.push(' ');
            out.push_str(line.trim());
        } else {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(line.trim_end());
        }
    }
    out
}

fn format_address(name: Option<&[u8]>, mailbox: Option<&[u8]>, host: Option<&[u8]>) -> String {
    let name = name
        .map(|n| decode_header(&String::from_utf8_lossy(n)))
        .unwrap_or_default();
    let mailbox = mailbox
        .map(|m| String::from_utf8_lossy(m).into_owned())
        .unwrap_or_default();
    let host = host
        .map(|h| String::from_utf8_lossy(h).into_owned())
        .unwrap_or_default();
    let email = if mailbox.is_empty() {
        String::new()
    } else if host.is_empty() {
        mailbox
    } else {
        format!("{mailbox}@{host}")
    };
    if name.is_empty() {
        email
    } else if email.is_empty() {
        name
    } else {
        format!("{name} <{email}>")
    }
}

fn pretty_from(value: &str) -> String {
    let s = value.trim().trim_matches('"').trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(start) = s.find('<') {
        let name = s[..start]
            .trim()
            .trim_matches('"')
            .trim()
            .trim_matches('\'')
            .trim();
        let email = s[start + 1..]
            .trim()
            .trim_end_matches('>')
            .trim();
        if !name.is_empty() {
            name.to_string()
        } else {
            email.to_string()
        }
    } else {
        s.to_string()
    }
}

fn format_mail_date(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc2822(trimmed) {
        return dt.format("%d %b %H:%M").to_string();
    }
    trimmed.to_string()
}

fn first_nonempty<const N: usize>(values: [String; N]) -> Option<String> {
    values.into_iter().find(|s| !s.trim().is_empty())
}

fn decode_header(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut out = String::new();
    while i < bytes.len() {
        if let Some((consumed, decoded)) = decode_encoded_word(&bytes[i..]) {
            out.push_str(&decoded);
            i += consumed;
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if decode_encoded_word(&bytes[j..]).is_some() {
                i = j;
            }
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_encoded_word(input: &[u8]) -> Option<(usize, String)> {
    if input.len() < 6 || input[0] != b'=' || input[1] != b'?' {
        return None;
    }
    let charset_end = input[2..].iter().position(|&b| b == b'?')? + 2;
    let enc_end = input[charset_end + 1..].iter().position(|&b| b == b'?')? + charset_end + 1;
    let text_end = input[enc_end + 1..]
        .windows(2)
        .position(|w| w == b"?=")?
        + enc_end
        + 1;
    let charset = std::str::from_utf8(&input[2..charset_end]).ok()?;
    let encoding = std::str::from_utf8(&input[charset_end + 1..enc_end]).ok()?;
    let text = &input[enc_end + 1..text_end];
    let raw = match encoding.to_ascii_uppercase().as_str() {
        "B" => decode_b(text)?,
        "Q" => decode_q(text),
        _ => return None,
    };
    let decoded = decode_charset(charset, &raw);
    Some((text_end + 2, decoded))
}

fn decode_b(text: &[u8]) -> Option<Vec<u8>> {
    let clean: Vec<u8> = text
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut padded = String::from_utf8(clean).ok()?;
    while padded.len() % 4 != 0 {
        padded.push('=');
    }
    base64::engine::general_purpose::STANDARD
        .decode(padded.as_bytes())
        .ok()
}

fn decode_q(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            b'_' => {
                out.push(b' ');
                i += 1;
            }
            b'=' if i + 2 < text.len() => {
                let hex = std::str::from_utf8(&text[i + 1..i + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                } else {
                    out.push(text[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

fn decode_charset(charset: &str, raw: &[u8]) -> String {
    let encoding = encoding_rs::Encoding::for_label(charset.as_bytes())
        .unwrap_or(encoding_rs::UTF_8);
    encoding.decode_without_bom_handling(raw).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_q_and_b() {
        assert_eq!(
            decode_header("=?UTF-8?Q?R=C3=A9union_demain?="),
            "Réunion demain"
        );
        assert_eq!(
            decode_header("=?UTF-8?B?Qm9uam91cg==?="),
            "Bonjour"
        );
    }

    #[test]
    fn pretty_from_strips_brackets() {
        assert_eq!(
            pretty_from(&decode_header("=?UTF-8?Q?Jean?= <jean@gmail.com>")),
            "Jean"
        );
        assert_eq!(pretty_from("jean@gmail.com"), "jean@gmail.com");
    }

    #[test]
    fn html_becomes_plain_text() {
        assert_eq!(
            html_to_readable("<p>Hello</p><p>World<br>there</p>"),
            "Hello\nWorld\nthere"
        );
    }

    #[test]
    fn wordpress_newsletter_becomes_article() {
        let raw = r#"Post       : Titech MEXT Scholarship 2027 in Japan | Fully Funded | Japanese Government Scholarship
URL        : https://www.opportunitiescircle.com/titech-mext-scholarship-in-japan/
Posted     : September 17, 2026 at 6:00 pm
Author     : opportunities circle4
Tags       : Fully funded, MEXT, Scholarship
Categories : Masters scholarships, Phd scholarships

Applications are open for the MEXT Scholarship 2027 at the Tokyo Institute of Technology (Titech). International students from all over the world are eligible.

Continue reading ( https://www.opportunitiescircle.com/titech-mext-scholarship-in-japan/ )

Add a comment to this post: https://www.opportunitiescircle.com/titech-mext-scholarship-in-japan/#respond

--


Manage Subscriptions
https://subscribe.wordpress.com/?key=abc
"#;
        let cleaned = clean_mail_text(raw);
        assert!(cleaned.starts_with("Titech MEXT Scholarship 2027"));
        assert!(cleaned.contains("Applications are open for the MEXT Scholarship 2027"));
        assert!(cleaned.contains("https://www.opportunitiescircle.com/titech-mext-scholarship-in-japan/"));
        assert!(!cleaned.contains("Tags"));
        assert!(!cleaned.contains("Manage Subscriptions"));
        assert!(!cleaned.contains("Unsubscribe"));
        assert!(!cleaned.contains("Categories"));
    }
}
