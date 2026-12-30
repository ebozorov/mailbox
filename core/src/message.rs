//! Xom RFC 5322 xatni UI uchun tuzilmaga aylantirish (mail-parser yordamida).

use base64::{engine::general_purpose::STANDARD, Engine};
use mail_parser::decoders::{base64::base64_decode, quoted_printable::quoted_printable_decode};
use mail_parser::{Address, Encoding, Message, MessageParser, MessagePart, MimeHeaders, PartType};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};

use crate::config::Folder;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Addr {
    pub name: Option<String>,
    pub email: String,
}

/// Ro'yxatda ko'rinadigan qisqa ma'lumot (faqat sarlavhalardan)
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub uid: u32,
    pub folder: Folder,
    pub from: Option<Addr>,
    pub to: Vec<Addr>,
    pub subject: String,
    /// RFC 3339
    pub date: String,
    pub seen: bool,
    pub message_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    /// Xat ichidagi tartib raqami — `attachment()` shu bo'yicha topadi
    pub index: usize,
    pub name: String,
    pub size: usize,
}

/// Biriktirma mazmuni bilan (saqlash yoki qayta yuborish uchun)
#[derive(Clone, Debug)]
pub struct AttachmentData {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullMessage {
    #[serde(flatten)]
    pub summary: Summary,
    pub cc: Vec<Addr>,
    pub bcc: Vec<Addr>,
    pub reply_to: Vec<Addr>,
    /// Qoralama qayta ochilganda javob zanjiri uzilmasligi uchun
    pub in_reply_to: Option<String>,
    /// Oddiy matn (HTML'dan ham yasaladi)
    pub text: String,
    /// Xatda haqiqiy HTML qism bo'lsa
    pub html: Option<String>,
    pub attachments: Vec<Attachment>,
}

fn addrs(a: Option<&Address>) -> Vec<Addr> {
    a.map(|a| {
        a.iter()
            .filter_map(|x| {
                Some(Addr {
                    name: x.name().map(str::to_string).filter(|n| !n.is_empty()),
                    email: x.address()?.to_string(),
                })
            })
            .collect()
    })
    .unwrap_or_default()
}

/// Sarlavhalardan Summary yasaydi. `fallback_date` — serverdagi INTERNALDATE.
pub fn summary(raw: &[u8], uid: u32, folder: Folder, seen: bool, fallback_date: Option<String>) -> Summary {
    let parsed = MessageParser::default().parse_headers(raw);
    let Some(m) = parsed else {
        return Summary {
            uid,
            folder,
            from: None,
            to: vec![],
            subject: String::new(),
            date: fallback_date.unwrap_or_default(),
            seen,
            message_id: None,
        };
    };
    Summary {
        uid,
        folder,
        from: addrs(m.from()).into_iter().next(),
        to: addrs(m.to()),
        subject: m.subject().unwrap_or_default().to_string(),
        date: m.date().map(|d| d.to_rfc3339()).or(fallback_date).unwrap_or_default(),
        seen,
        message_id: m.message_id().map(str::to_string),
    }
}

pub fn full(raw: &[u8], uid: u32, folder: Folder, seen: bool, fallback_date: Option<String>) -> FullMessage {
    let summary_part = summary(raw, uid, folder, seen, fallback_date);
    let Some(m) = MessageParser::default().parse(raw) else {
        return FullMessage {
            summary: summary_part,
            cc: vec![],
            bcc: vec![],
            reply_to: vec![],
            in_reply_to: None,
            text: String::from_utf8_lossy(raw).replace("\r\n", "\n"),
            html: None,
            attachments: vec![],
        };
    };

    // Faqat xat matnining o'zi: biriktirilgan .html fayl hisobga olinmaydi
    let has_html =
        m.html_body.iter().any(|&i| m.parts.get(i as usize).is_some_and(|p| matches!(p.body, PartType::Html(_))));
    FullMessage {
        cc: addrs(m.cc()),
        bcc: addrs(m.bcc()),
        reply_to: addrs(m.reply_to()),
        in_reply_to: m.in_reply_to().as_text().map(str::to_string),
        text: m.body_text(0).map(|t| t.replace("\r\n", "\n")).unwrap_or_default(),
        html: if has_html { m.body_html(0).map(|h| inline_images(&m, &h)) } else { None },
        attachments: m
            .attachments()
            .enumerate()
            .map(|(index, p)| Attachment { index, name: attachment_name(p), size: p.len() })
            .collect(),
        summary: summary_part,
    }
}

/// Qidiruv uchun: Cc/Bcc manzillari va xat matni. `raw` oxiri kesilgan bo'lishi mumkin.
pub fn searchable(raw: &[u8]) -> (Vec<Addr>, String) {
    let Some(m) = MessageParser::default().parse(raw) else { return Default::default() };
    let mut copies = addrs(m.cc());
    copies.extend(addrs(m.bcc()));
    (copies, m.body_text(0).map(|t| t.replace("\r\n", "\n")).unwrap_or_default())
}

/// Bitta rasmga ko'p marta havola qilib xotirani to'ldirib bo'lmasligi uchun chegara
const MAX_INLINED: usize = 40 * 1024 * 1024;

fn image_mime(p: &MessagePart) -> Option<String> {
    let ct = p.content_type();
    if let Some(sub) = ct.filter(|c| c.ctype().eq_ignore_ascii_case("image")).and_then(|c| c.subtype()) {
        // Qiymat HTML atributiga tushadi
        let safe = sub.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
        return safe.then(|| format!("image/{}", sub.to_ascii_lowercase()));
    }
    // Ba'zi dasturlar rasmni application/octet-stream deb yuboradi — nomiga qaraymiz
    let guess = mime_guess::from_path(p.attachment_name()?).first()?;
    (guess.type_() == "image").then(|| guess.essence_str().to_string())
}

/// `cid:` havolalarini xat ichidagi rasmlarning o'zi (data: URL) bilan almashtiradi
fn inline_images(m: &Message, html: &str) -> String {
    // ASCII kichik harflarga o'tkazish bayt o'rinlarini o'zgartirmaydi
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    let mut inlined = 0;
    while let Some(found) = lower[pos..].find("cid:") {
        let start = pos + found;
        let id_start = start + 4;
        let id_end = html[id_start..]
            .find(|c: char| c.is_whitespace() || "\"'()<>".contains(c))
            .map_or(html.len(), |n| id_start + n);
        out.push_str(&html[pos..start]);
        let id = percent_decode_str(&html[id_start..id_end]).decode_utf8_lossy();
        let part = m.parts.iter().find(|p| p.content_id().is_some_and(|c| c.trim_matches(['<', '>']) == id));
        match part.and_then(|p| Some((image_mime(p)?, p.contents()))) {
            Some((mime, data)) if inlined + data.len() <= MAX_INLINED => {
                inlined += data.len();
                out.push_str(&format!("data:{mime};base64,"));
                STANDARD.encode_string(data, &mut out);
            }
            _ => out.push_str(&html[start..id_end]),
        }
        pos = id_end;
    }
    out.push_str(&html[pos..]);
    out
}

/// Nom xatdan keladi, unga ishonib bo'lmaydi: yo'l qismlari va boshqaruv belgilari olib tashlanadi
fn safe_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control()).collect();
    let clean = clean.trim().trim_start_matches('.');
    (!clean.is_empty()).then(|| clean.to_string())
}

fn attachment_name(p: &MessagePart) -> String {
    p.attachment_name().and_then(safe_name).unwrap_or_else(|| {
        if matches!(p.body, PartType::Message(_)) { "message.eml" } else { "attachment" }.to_string()
    })
}

/// Biriktirmaning asl baytlari. mail-parser matnli qismlarni UTF-8'ga o'girib beradi —
/// faylni o'zgartirmaslik uchun ularni xom xatdan o'zimiz dekodlaymiz.
fn attachment_bytes(m: &Message, p: &MessagePart) -> Vec<u8> {
    if matches!(p.body, PartType::Text(_) | PartType::Html(_)) {
        if let Some(raw) = m.raw_message.get(p.offset_body as usize..p.offset_end as usize) {
            let decoded = match p.encoding {
                Encoding::Base64 => base64_decode(raw),
                Encoding::QuotedPrintable => quoted_printable_decode(raw),
                Encoding::None => Some(raw.to_vec()),
            };
            if let Some(d) = decoded {
                return d;
            }
        }
    }
    p.contents().to_vec()
}

pub fn attachment(raw: &[u8], index: usize) -> Option<AttachmentData> {
    let m = MessageParser::default().parse(raw)?;
    let p = m.attachments().nth(index)?;
    let mime = match p.content_type() {
        Some(ct) => format!("{}/{}", ct.ctype(), ct.subtype().unwrap_or("octet-stream")),
        None => "application/octet-stream".into(),
    };
    Some(AttachmentData { name: attachment_name(p), mime, data: attachment_bytes(&m, p) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &[u8] = b"From: =?UTF-8?B?QWxpIFZhbGl5ZXY=?= <ali@example.org>\r\n\
To: Bob <bob@example.org>, carol@example.org\r\n\
Subject: =?UTF-8?Q?Salom_d=C3=BCnyo?=\r\n\
Date: Tue, 17 Nov 2026 10:00:00 +0500\r\n\
Message-ID: <abc@example.org>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/alternative; boundary=\"b\"\r\n\
\r\n\
--b\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Hello plain\r\n\
--b\r\n\
Content-Type: text/html; charset=utf-8\r\n\
\r\n\
<p>Hello <b>html</b></p>\r\n\
--b--\r\n";

    #[test]
    fn decodes_headers() {
        let s = summary(RAW, 7, Folder::Inbox, false, None);
        assert_eq!(s.from, Some(Addr { name: Some("Ali Valiyev".into()), email: "ali@example.org".into() }));
        assert_eq!(s.to.len(), 2);
        assert_eq!(s.to[1].email, "carol@example.org");
        assert_eq!(s.subject, "Salom dünyo");
        assert_eq!(s.date, "2026-11-17T10:00:00+05:00");
        assert_eq!(s.message_id.as_deref(), Some("abc@example.org"));
    }

    #[test]
    fn extracts_bodies() {
        let f = full(RAW, 7, Folder::Inbox, true, None);
        assert_eq!(f.text.trim(), "Hello plain");
        assert!(f.html.unwrap().contains("<b>html</b>"));
    }

    #[test]
    fn attachment_keeps_original_bytes_and_safe_name() {
        // windows-1251 matn fayli: baytlar o'zgarmasligi kerak
        let raw = b"From: a@b.c\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/plain\r\n\r\nhi\r\n\
--b\r\nContent-Type: text/plain; charset=windows-1251\r\nContent-Transfer-Encoding: base64\r\n\
Content-Disposition: attachment; filename=\"../../.bashrc\"\r\n\r\nz/Do4uXyCg==\r\n--b--\r\n";
        let f = full(raw, 1, Folder::Inbox, true, None);
        assert_eq!(f.text.trim(), "hi");
        assert_eq!((f.attachments.len(), f.attachments[0].name.as_str()), (1, "bashrc"));
        let a = attachment(raw, 0).unwrap();
        assert_eq!(a.data, b"\xcf\xf0\xe8\xe2\xe5\xf2\n");
        assert_eq!(a.mime, "text/plain");
        assert!(attachment(raw, 1).is_none());
    }

    #[test]
    fn inlines_cid_images() {
        let raw = b"From: a@b.c\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n\
<p>\xc4\xb0</p><img src=\"cid:img1%40x\"><img src='CID:img10@x'><img src=\"cid:none\"><img src=\"cid:doc@x\">\r\n\
--b\r\nContent-Type: image/png\r\nContent-ID: <img1@x>\r\nContent-Transfer-Encoding: base64\r\n\r\nAQID\r\n\
--b\r\nContent-Type: application/octet-stream; name=\"a.gif\"\r\nContent-ID: <img10@x>\r\n\
Content-Transfer-Encoding: base64\r\n\r\nBAUG\r\n\
--b\r\nContent-Type: application/pdf\r\nContent-ID: <doc@x>\r\nContent-Transfer-Encoding: base64\r\n\r\nAQID\r\n--b--\r\n";
        let html = full(raw, 1, Folder::Inbox, true, None).html.unwrap();
        assert!(html.contains("<img src=\"data:image/png;base64,AQID\">"), "{html}");
        assert!(html.contains("<img src='data:image/gif;base64,BAUG'>"), "{html}");
        assert!(html.contains("\"cid:none\"") && html.contains("\"cid:doc@x\""), "{html}");
    }

    #[test]
    fn plain_only_has_no_html() {
        let raw = b"From: a@b.c\r\nSubject: x\r\n\r\njust text\r\n";
        let f = full(raw, 1, Folder::Inbox, true, Some("2026-01-01T00:00:00+00:00".into()));
        assert!(f.html.is_none());
        assert_eq!(f.text.trim(), "just text");
        assert_eq!(f.summary.date, "2026-01-01T00:00:00+00:00");
    }
}
