//! Service: akkaunt hayot sikli va qoralama → yuborish oqimi (GreenMail kerak, greenmail.rs ga qarang).

use std::sync::Arc;
use std::time::Duration;

use mail_core::app::{Manual, NewAccount, Service};
use mail_core::imap::ImapClient;
use mail_core::secrets::{Keyring, MemoryStore, SecretStore};
use mail_core::smtp::{AttachmentSource, Outgoing};
use mail_core::{Account, Error, Folder, Security, Server};

fn manual() -> Manual {
    Manual {
        username: String::new(),
        imap: Server::new("127.0.0.1", 3143, Security::Plain),
        smtp: Server::new("127.0.0.1", 3025, Security::Plain),
        save_sent_copy: true,
    }
}

fn tmpdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mail-core-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[tokio::test]
async fn account_lifecycle_and_draft_send() {
    if std::env::var("GREENMAIL").is_err() {
        return;
    }
    let dir = tmpdir("svc");
    let store: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let svc = Service::new(&dir, store.clone());
    assert!(svc.account().await.unwrap().is_none());
    assert!(svc.list(Folder::Inbox).await.is_err());

    // Noto'g'ri parol — hech narsa saqlanmaydi
    let bad = NewAccount {
        email: "me@example.org".into(),
        name: "Me".into(),
        password: "nope".into(),
        manual: Some(manual()),
    };
    assert!(matches!(svc.add_account(bad).await, Err(Error::Auth(_))));
    assert!(svc.account().await.unwrap().is_none());

    let ok = NewAccount {
        email: "me@example.org".into(),
        name: "Me".into(),
        password: "secret".into(),
        manual: Some(manual()),
    };
    let acct = svc.add_account(ok).await.unwrap();
    assert_eq!(acct.username, "me@example.org");
    assert_eq!(store.get("me@example.org").unwrap().as_deref(), Some("secret"));
    let saved = std::fs::read_to_string(dir.join("account.json")).unwrap();
    assert!(!saved.contains("secret"), "parol faylga yozilmasligi kerak");

    // Ilova qayta ishga tushdi: fayl + keyring'dan tiklanadi
    let svc = Service::new(&dir, store.clone());
    let subject = format!("Draft flow {}", std::process::id());
    let mut out = Outgoing { subject: subject.clone(), body: "v1".into(), ..Default::default() };
    let uid1 = svc.save_draft(out.clone(), None).await.unwrap();
    out.body = "v2".into();
    out.to = vec!["bob@example.org".into()];
    let uid2 = svc.save_draft(out.clone(), uid1).await.unwrap();
    let drafts = svc.list(Folder::Drafts).await.unwrap();
    let ours: Vec<_> = drafts.iter().filter(|m| m.subject == subject).collect();
    assert_eq!(ours.len(), 1, "eski versiya almashtirilishi kerak");
    assert_eq!(Some(ours[0].uid), uid2);

    // Biriktirma: fayldan → qoralamaga → qayta saqlangan qoralamaga (eskisi o'chadi) → yuborishga
    let file = dir.join("Ma'lumot.csv");
    std::fs::write(&file, b"a;b\n1;2\n").unwrap();
    assert!(svc.pick_file(dir.clone()).await.is_err(), "papka biriktirilmaydi");
    let picked = svc.pick_file(file.clone()).await.unwrap();
    out.bcc = vec!["bob@example.org".into()];
    out.attachments = vec![AttachmentSource::File { id: picked.id }];
    let uid3 = svc.save_draft(out.clone(), uid2).await.unwrap().unwrap();
    std::fs::remove_file(&file).unwrap();
    out.attachments = vec![AttachmentSource::Message { folder: Folder::Drafts, uid: uid3, index: 0 }];
    let uid4 = svc.save_draft(out.clone(), Some(uid3)).await.unwrap().unwrap();
    let d = svc.get(Folder::Drafts, uid4).await.unwrap();
    assert_eq!((d.bcc.len(), d.attachments[0].name.as_str()), (1, "Ma'lumot.csv"));
    out.attachments = vec![AttachmentSource::Message { folder: Folder::Drafts, uid: uid4, index: 0 }];

    svc.send(out, Some(uid4)).await.unwrap();
    assert!(svc.list(Folder::Drafts).await.unwrap().iter().all(|m| m.subject != subject));
    let mut in_sent = false;
    for _ in 0..30 {
        if svc.list(Folder::Sent).await.unwrap().iter().any(|m| m.subject == subject) {
            in_sent = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(in_sent, "Sent'da nusxa bo'lishi kerak");
    let sent = svc.list(Folder::Sent).await.unwrap().into_iter().find(|m| m.subject == subject).unwrap();
    assert_eq!(svc.get(Folder::Sent, sent.uid).await.unwrap().bcc.len(), 1, "o'z nusxamizda Bcc ko'rinadi");
    assert_eq!(svc.attachment(Folder::Sent, sent.uid, 0).await.unwrap().data, b"a;b\n1;2\n");

    // Oluvchi biriktirmani oladi, Bcc'ni ko'rmaydi
    let bob = Account {
        email: "bob@example.org".into(),
        name: String::new(),
        username: "bob@example.org".into(),
        imap: manual().imap,
        smtp: manual().smtp,
        save_sent_copy: true,
    };
    let bob = ImapClient::new(bob, "secret".into());
    let got = bob.list(Folder::Inbox, 50).await.unwrap().into_iter().find(|m| m.subject == subject).unwrap();
    let got = bob.get(Folder::Inbox, got.uid).await.unwrap();
    assert!(got.bcc.is_empty());
    assert_eq!(got.attachments.len(), 1);

    // Qidiruv lokal nusxadan: sinxronlashdan oldin matn yo'q, keyin bor va o'qilgan deb belgilanmaydi
    let word = format!("qidiruv{}", std::process::id());
    let note = Outgoing {
        to: vec!["me@example.org".into()],
        subject: format!("Note {word}"),
        body: format!("matn-{word}"),
        ..Default::default()
    };
    svc.send(note, None).await.unwrap();
    for _ in 0..30 {
        if svc.list(Folder::Inbox).await.unwrap().iter().any(|m| m.subject.contains(&word)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    svc.list(Folder::Sent).await.unwrap();
    assert!(svc.search(&format!("matn-{word}")).await.is_empty());
    svc.sync().await.unwrap();
    let hits = svc.search(&format!("matn-{word}")).await;
    assert_eq!(hits.iter().map(|h| h.summary.folder).collect::<Vec<_>>(), [Folder::Inbox, Folder::Sent]);
    assert!(!hits[0].summary.seen && hits[0].snippet.is_some());
    svc.move_to(Folder::Inbox, hits[0].summary.uid, Folder::Archive).await.unwrap();
    svc.sync().await.unwrap();
    assert!(svc.search(&word).await.iter().all(|h| h.summary.folder != Folder::Inbox));
    // Matn diskda ochiq turmaydi, kalit keyring'da
    let index = std::fs::read_to_string(dir.join("mail.json")).unwrap();
    assert!(index.contains(&word) && !index.contains(&format!("matn-{word}")));
    assert!(store.get("me@example.org#mail-key").unwrap().is_some());
    // Qayta ishga tushganda ham serversiz topiladi
    assert!(!Service::new(&dir, store.clone()).search(&format!("matn-{word}")).await.is_empty());

    svc.remove_account().await.unwrap();
    assert!(svc.search(&word).await.is_empty() && !dir.join("mail.json").exists() && !dir.join("mail").exists());
    assert!(store.get("me@example.org#mail-key").unwrap().is_none());
    assert!(svc.account().await.unwrap().is_none());
    assert!(store.get("me@example.org").unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Haqiqiy OS keyring (GNOME Keyring). Ishga tushirish: KEYRING=1 cargo test --test service
#[tokio::test]
async fn system_keyring_roundtrip() {
    if std::env::var("KEYRING").is_err() {
        return;
    }
    // Ilovadagi kabi: keyring chaqiruvlari spawn_blocking ichida (zbus o'z runtime'ini ishlatadi)
    tokio::task::spawn_blocking(|| {
        let k = Keyring::new("mailbox.test");
        let user = "roundtrip@example.org";
        k.set(user, "p@ss w0rd ✓").unwrap();
        assert_eq!(k.get(user).unwrap().as_deref(), Some("p@ss w0rd ✓"));
        k.delete(user).unwrap();
        assert!(k.get(user).unwrap().is_none());
    })
    .await
    .unwrap();
}
