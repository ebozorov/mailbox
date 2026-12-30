//! Xat yasash va SMTP orqali yuborish (lettre).

use std::time::Duration;

use lettre::address::Envelope;
use lettre::message::header::{ContentTransferEncoding, ContentType};
use lettre::message::{Attachment, Body, Mailbox, MessageBuilder, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde::Deserialize;

use crate::config::{Account, Folder, Security};
use crate::message::AttachmentData;
use crate::{Error, Result};

/// Ko'p serverlar 25 MB atrofida cheklaydi
pub const MAX_ATTACHMENTS: usize = 25 * 1024 * 1024;

/// Biriktirma manbasi: tanlangan fayl yoki serverdagi xatning biriktirmasi (Forward, qoralama)
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AttachmentSource {
    File { id: u64 },
    Message { folder: Folder, uid: u32, index: usize },
}

/// UI'dan keladigan yangi xat
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outgoing {
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub bcc: Vec<String>,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    /// Javob berilayotgan xatning Message-ID'si (zanjir uchun)
    #[serde(default)]
    pub in_reply_to: Option<String>,
    #[serde(default)]
    pub attachments: Vec<AttachmentSource>,
}

/// Tayyor xat: SMTP uchun obyekt va Sent/Drafts'ga APPEND uchun xom baytlar
pub struct Built {
    /// Oluvchilarga ketadigan nusxa — Bcc sarlavhasisiz
    pub message: Message,
    /// O'zimizning nusxa — Bcc saqlanadi
    pub raw: Vec<u8>,
    pub message_id: String,
}

fn mailbox(s: &str) -> Result<Mailbox> {
    s.trim().parse::<Mailbox>().map_err(|_| Error::InvalidAddress(s.trim().to_string()))
}

fn mailboxes(list: &[String]) -> Result<Vec<Mailbox>> {
    list.iter().filter(|s| !s.trim().is_empty()).map(|s| mailbox(s)).collect()
}

fn finish(b: MessageBuilder, text: &str, files: &[AttachmentData]) -> Result<Message> {
    let res = if files.is_empty() {
        b.header(ContentType::TEXT_PLAIN).body(text.to_string())
    } else {
        let mut parts = MultiPart::mixed().singlepart(SinglePart::plain(text.to_string()));
        for f in files {
            let mime = ContentType::parse(&f.mime)
                .or_else(|_| ContentType::parse("application/octet-stream"))
                .map_err(|e| Error::Other(e.to_string()))?;
            // Doim base64: boshqa kodlashlarda matnli fayllarning qator oxirlari o'zgarishi mumkin
            let body = Body::new_with_encoding(f.data.clone(), ContentTransferEncoding::Base64)
                .map_err(|_| Error::Other(format!("Can't attach {}", f.name)))?;
            parts = parts.singlepart(Attachment::new(f.name.clone()).body(body, mime));
        }
        b.multipart(parts)
    };
    res.map_err(|e| Error::Other(e.to_string()))
}

fn new_message_id(account: &Account) -> String {
    let domain = account.email.rsplit_once('@').map(|(_, d)| d).unwrap_or("localhost");
    let rand: u64 = rand_u64();
    format!("{}.{:x}@{}", chrono::Utc::now().timestamp_millis(), rand, domain)
}

fn rand_u64() -> u64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    h.finish()
}

/// `draft = true` bo'lsa qabul qiluvchisiz ham yasaladi (qoralama uchun).
/// `files` — `out.attachments`dagi manbalarning yuklangan mazmuni.
pub fn build(account: &Account, out: &Outgoing, files: &[AttachmentData], draft: bool) -> Result<Built> {
    let from = Mailbox::new(
        Some(account.name.clone()).filter(|n| !n.trim().is_empty()),
        account.email.parse().map_err(|_| Error::InvalidAddress(account.email.clone()))?,
    );
    let (to, cc, bcc) = (mailboxes(&out.to)?, mailboxes(&out.cc)?, mailboxes(&out.bcc)?);
    let no_recipients = to.is_empty() && cc.is_empty() && bcc.is_empty();
    if !draft && no_recipients {
        return Err(Error::InvalidAddress("no recipients".into()));
    }
    if files.iter().map(|f| f.data.len()).sum::<usize>() > MAX_ATTACHMENTS {
        return Err(Error::Other("Attachments are too large (25 MB at most)".into()));
    }

    let message_id = new_message_id(account);
    let mut b = Message::builder()
        .from(from.clone())
        .subject(out.subject.clone())
        .message_id(Some(format!("<{message_id}>")))
        .date_now();
    for m in &to {
        b = b.to(m.clone());
    }
    for m in &cc {
        b = b.cc(m.clone());
    }
    for m in &bcc {
        b = b.bcc(m.clone());
    }
    if let Some(id) = out.in_reply_to.as_deref().filter(|s| !s.is_empty()) {
        let id = format!("<{}>", id.trim_matches(['<', '>']));
        b = b.in_reply_to(id.clone()).references(id);
    }
    if draft && no_recipients {
        // Qabul qiluvchi yo'q qoralama: lettre envelope talab qiladi, shuning uchun o'zimizni qo'yamiz
        let me = from.email.clone();
        b = b.envelope(Envelope::new(Some(me.clone()), vec![me]).map_err(|e| Error::Other(e.to_string()))?);
    }

    let raw = finish(b.clone().keep_bcc(), &out.body, files)?.formatted();
    let message = finish(b, &out.body, files)?;
    Ok(Built { message, raw, message_id })
}

fn transport(account: &Account, password: &str) -> Result<AsyncSmtpTransport<Tokio1Executor>> {
    let s = &account.smtp;
    let builder = match s.security {
        Security::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&s.host),
        Security::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&s.host),
        Security::Plain => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&s.host)),
    }
    .map_err(|e| Error::Tls(e.to_string()))?;
    Ok(builder
        .port(s.port)
        .credentials(Credentials::new(account.username.clone(), password.to_string()))
        .timeout(Some(Duration::from_secs(30)))
        .build())
}

fn map_err(e: lettre::transport::smtp::Error, host: &str) -> Error {
    if let Some(code) = e.status() {
        // 535: autentifikatsiya rad etildi, 534: qo'shimcha xavfsizlik talab qilinadi (App Password)
        if code.to_string().starts_with("535") || code.to_string().starts_with("534") {
            return Error::Auth(e.to_string());
        }
        return Error::Smtp(e.to_string());
    }
    if e.is_transient() || e.is_permanent() {
        return Error::Smtp(e.to_string());
    }
    let msg = e.to_string();
    if msg.to_ascii_lowercase().contains("tls") || msg.to_ascii_lowercase().contains("certificate") {
        Error::Tls(msg)
    } else {
        Error::Connect(format!("{host}: {msg}"))
    }
}

/// Ulanish va login'ni tekshiradi (akkaunt qo'shishda)
pub async fn test(account: &Account, password: &str) -> Result<()> {
    let t = transport(account, password)?;
    match t.test_connection().await {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::Connect(account.smtp.host.clone())),
        Err(e) => Err(map_err(e, &account.smtp.host)),
    }
}

pub async fn send(account: &Account, password: &str, built: &Built) -> Result<()> {
    let t = transport(account, password)?;
    t.send(built.message.clone()).await.map(|_| ()).map_err(|e| map_err(e, &account.smtp.host))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Server;

    fn acct() -> Account {
        Account {
            email: "me@example.org".into(),
            name: "Me".into(),
            username: "me@example.org".into(),
            imap: Server::new("imap.example.org", 993, Security::Tls),
            smtp: Server::new("smtp.example.org", 465, Security::Tls),
            save_sent_copy: true,
        }
    }

    #[test]
    fn builds_reply() {
        let out = Outgoing {
            to: vec!["Bob <bob@example.org>".into()],
            subject: "Re: Salom".into(),
            body: "Javob matni".into(),
            in_reply_to: Some("abc@example.org".into()),
            ..Default::default()
        };
        let b = build(&acct(), &out, &[], false).unwrap();
        let raw = String::from_utf8(b.raw).unwrap();
        assert!(raw.contains("To: Bob <bob@example.org>"));
        assert!(raw.contains("In-Reply-To: <abc@example.org>"));
        assert!(raw.contains(&format!("Message-ID: <{}>", b.message_id)));
    }

    /// Qoralama saqlanib qayta ochilganda Cc va javob zanjiri yo'qolmasligi kerak
    #[test]
    fn draft_roundtrip_keeps_cc_and_thread() {
        let out = Outgoing {
            to: vec!["\"Doe, John\" <john@example.org>".into()],
            cc: vec!["carol@example.org".into()],
            in_reply_to: Some("abc@example.org".into()),
            ..Default::default()
        };
        let raw = build(&acct(), &out, &[], true).unwrap().raw;
        let m = crate::message::full(&raw, 1, crate::Folder::Drafts, true, None);
        assert_eq!(m.summary.to[0].name.as_deref(), Some("Doe, John"));
        assert_eq!(m.cc[0].email, "carol@example.org");
        assert_eq!(m.in_reply_to.as_deref(), Some("abc@example.org"));
        assert!(m.html.is_none() && m.attachments.is_empty() && m.bcc.is_empty());
    }

    #[test]
    fn bcc_is_hidden_from_recipients() {
        let out = Outgoing { bcc: vec!["secret@example.org".into()], ..Default::default() };
        let b = build(&acct(), &out, &[], false).unwrap();
        assert!(!String::from_utf8(b.message.formatted()).unwrap().contains("secret@example.org"));
        assert_eq!(b.message.envelope().to()[0].to_string(), "secret@example.org");
        let own = crate::message::full(&b.raw, 1, crate::Folder::Sent, true, None);
        assert_eq!(own.bcc[0].email, "secret@example.org");
    }

    #[test]
    fn attachments_roundtrip() {
        let file = |name: &str, mime: &str, data: &[u8]| AttachmentData {
            name: name.into(),
            mime: mime.into(),
            data: data.to_vec(),
        };
        let files = [
            file("Ҳисобот №1, yakuniy.pdf", "application/pdf", &[0, 255, 13, 10, 10, 0]),
            file("notes.txt", "text/plain", b"a\nb\r\nc\n"),
            file("page.html", "text/html", "<p>ў</p>\n".as_bytes()),
            file("empty.bin", "not a mime", b""),
        ];
        let out = Outgoing { body: "matn".into(), ..Default::default() };
        let raw = build(&acct(), &out, &files, true).unwrap().raw;
        let m = crate::message::full(&raw, 1, crate::Folder::Drafts, true, None);
        assert_eq!(m.text.trim(), "matn");
        assert!(m.html.is_none(), "HTML biriktirma xat matni emas");
        assert_eq!(m.attachments.len(), files.len());
        for (i, f) in files.iter().enumerate() {
            let a = crate::message::attachment(&raw, i).unwrap();
            assert_eq!((&a.name, &a.data), (&f.name, &f.data));
        }
        let big = [file("big", "application/zip", &vec![0; MAX_ATTACHMENTS + 1])];
        assert!(build(&acct(), &out, &big, true).is_err());
    }

    #[test]
    fn requires_recipient_unless_draft() {
        let out = Outgoing { subject: "x".into(), ..Default::default() };
        assert!(build(&acct(), &out, &[], false).is_err());
        assert!(build(&acct(), &out, &[], true).is_ok());
    }

    #[test]
    fn rejects_bad_address() {
        let out = Outgoing { to: vec!["not an address".into()], ..Default::default() };
        assert!(matches!(build(&acct(), &out, &[], false), Err(Error::InvalidAddress(_))));
    }
}
