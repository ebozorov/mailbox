//! Yuklangan xatlarning lokal nusxasi. Qidiruv faqat shu yerdan ishlaydi.
//!
//! - `mail.json` — ochiq indeks: from, to, mavzu, sana va xat identifikatorlari
//! - `mail/<papka>/<uid>.enc` — har bir xatning matni va Cc/Bcc'si, AES-256-GCM bilan shifrlangan.
//!   Kalit OS keyring'ida turadi, diskka yozilmaydi.
//!
//! Akkauntdan chiqilganda hammasi o'chiriladi.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aws_lc_rs::aead::{Aad, Nonce, RandomizedNonceKey, AES_256_GCM, NONCE_LEN};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex as AsyncMutex, OnceCell};

use crate::config::Folder;
use crate::message::{Addr, Summary};
use crate::{Error, Result};

const INDEX: &str = "mail.json";
const BODIES: &str = "mail";
/// Papka serverdagi holat bilan shuncha vaqtda bir solishtiriladi
const VERIFY_TTL: Duration = Duration::from_secs(600);
/// Bitta xatdan saqlanadigan matn chegarasi (belgi)
const MAX_TEXT: usize = 100_000;
const SNIPPET: usize = 120;
const SNIPPET_BEFORE: usize = 30;
pub const KEY_LEN: usize = 32;

pub const FOLDERS: [Folder; 5] = [Folder::Inbox, Folder::Drafts, Folder::Sent, Folder::Archive, Folder::Trash];

/// Shifrlanadigan qism
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Body {
    copies: Vec<Addr>,
    text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
struct Entry {
    summary: Summary,
    /// Faqat xotirada; hali yuklanmagan yoki ochilmagan bo'lsa — None
    #[serde(skip)]
    body: Option<Body>,
}

/// Qidiruv natijasi; `snippet` — so'z xat matnida topilgan bo'lsa, o'sha joydan parcha
#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    #[serde(flatten)]
    pub summary: Summary,
    pub snippet: Option<String>,
}

#[derive(Default)]
struct State {
    /// Har tozalashda oshadi: eski akkauntdan kechikib kelgan ma'lumot yozilmaydi
    epoch: u64,
    key: Option<Arc<RandomizedNonceKey>>,
    folders: HashMap<Folder, Vec<Entry>>,
    verified: HashMap<Folder, Instant>,
}

impl State {
    fn entry(&mut self, folder: Folder, uid: u32) -> Option<&mut Entry> {
        self.folders.get_mut(&folder)?.iter_mut().find(|e| e.summary.uid == uid)
    }
}

pub struct Store {
    dir: PathBuf,
    loaded: OnceCell<()>,
    state: Mutex<State>,
    /// Diskka yozish navbati; ichida — oxirgi yozilgan indeks
    disk: AsyncMutex<Vec<u8>>,
}

fn disk_err(e: impl std::fmt::Display) -> Error {
    Error::Other(format!("Can't save mail on this computer: {e}"))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f).await.map_err(disk_err)
}

/// UID papka ichida yagona, lekin UIDVALIDITY o'zgarsa boshqa xatga o'tib qoladi
fn same_mail(a: &Summary, b: &Summary) -> bool {
    a.message_id == b.message_id && a.date == b.date && a.subject == b.subject
}

fn body_path(dir: &Path, folder: Folder, uid: u32) -> PathBuf {
    dir.join(BODIES).join(folder.key()).join(format!("{uid}.enc"))
}

/// Fayl aynan shu xatga bog'lanadi: almashtirib qo'yilgan yoki eskirgan fayl ochilmaydi
fn aad(s: &Summary) -> Aad<Vec<u8>> {
    let id = (s.folder.key(), s.uid, &s.message_id, &s.date);
    Aad::from(serde_json::to_vec(&id).unwrap_or_default())
}

fn seal(key: &RandomizedNonceKey, s: &Summary, body: &Body) -> Result<Vec<u8>> {
    let mut data = serde_json::to_vec(body).map_err(disk_err)?;
    let nonce = key.seal_in_place_append_tag(aad(s), &mut data).map_err(disk_err)?;
    let mut out = nonce.as_ref().to_vec();
    out.append(&mut data);
    Ok(out)
}

fn open(key: &RandomizedNonceKey, s: &Summary, sealed: &[u8]) -> Option<Body> {
    let (nonce, data) = sealed.split_at_checked(NONCE_LEN)?;
    let mut data = data.to_vec();
    let plain = key.open_in_place(Nonce::try_assume_unique_for_key(nonce).ok()?, aad(s), &mut data).ok()?;
    serde_json::from_slice(plain).ok()
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}

/// Yozish yarmida uzilsa eski fayl butun qoladi
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// Indeksda yo'q xatlarning fayllarini o'chiradi
fn remove_orphans(dir: &Path, keep: &HashSet<PathBuf>) {
    for folder in FOLDERS {
        let Ok(files) = std::fs::read_dir(dir.join(BODIES).join(folder.key())) else { continue };
        for path in files.flatten().map(|f| f.path()) {
            if !keep.contains(&path) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

/// Belgima-belgi almashtiradi, shuning uchun o'rinlar asl matn bilan mos qoladi.
/// Apostrof turlari (oʻ, o‘, o’) bir xil hisoblanadi.
fn fold(c: char) -> char {
    match c {
        'ʻ' | 'ʼ' | '‘' | '’' | '`' => '\'',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

fn folded(s: &str) -> String {
    s.chars().map(fold).collect()
}

fn snippet(text: &str, text_folded: &str, word: &str) -> Option<String> {
    let at = text_folded[..text_folded.find(word)?].chars().count();
    let start = at.saturating_sub(SNIPPET_BEFORE);
    let part: String = text.chars().skip(start).take(SNIPPET).collect();
    let clean = part.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(if start > 0 { format!("…{clean}") } else { clean })
}

impl Entry {
    /// Barcha so'zlar xatning istalgan joyida bo'lishi kerak
    fn hit(&self, words: &[String]) -> Option<Hit> {
        let s = &self.summary;
        let mut head = s.subject.clone();
        for a in s.from.iter().chain(&s.to).chain(self.body.iter().flat_map(|b| &b.copies)) {
            head.push('\n');
            head.push_str(a.name.as_deref().unwrap_or_default());
            head.push('\n');
            head.push_str(&a.email);
        }
        let head = folded(&head);
        let text = self.body.as_ref().map(|b| b.text.as_str()).unwrap_or_default();
        let body = folded(text);
        let mut only_in_body = None;
        for w in words {
            if head.contains(w.as_str()) {
                continue;
            }
            if !body.contains(w.as_str()) {
                return None;
            }
            only_in_body = only_in_body.or(Some(w));
        }
        Some(Hit { summary: s.clone(), snippet: only_in_body.and_then(|w| snippet(text, &body, w)) })
    }
}

impl Store {
    pub fn new(dir: &Path) -> Self {
        Store { dir: dir.into(), loaded: OnceCell::new(), state: Mutex::default(), disk: AsyncMutex::default() }
    }

    async fn load(&self) {
        self.loaded
            .get_or_init(|| async {
                // Fayl yo'q yoki buzuq bo'lsa bo'sh boshlaymiz — hammasi serverdan qayta yuklanadi
                if let Ok(bytes) = tokio::fs::read(self.dir.join(INDEX)).await {
                    if let Ok(folders) = serde_json::from_slice(&bytes) {
                        self.state.lock().unwrap().folders = folders;
                    }
                }
            })
            .await;
    }

    pub async fn epoch(&self) -> u64 {
        self.load().await;
        self.state.lock().unwrap().epoch
    }

    pub fn unlocked(&self) -> bool {
        self.state.lock().unwrap().key.is_some()
    }

    /// Kalitni o'rnatadi va saqlangan matnlarni xotiraga ochadi. Ochilmagan fayl
    /// yo'q hisoblanadi — matni serverdan qayta yuklanadi.
    pub async fn unlock(&self, epoch: u64, key: &[u8; KEY_LEN]) -> Result<()> {
        self.load().await;
        let key = Arc::new(RandomizedNonceKey::new(&AES_256_GCM, key).map_err(disk_err)?);
        let summaries: Vec<Summary> =
            self.state.lock().unwrap().folders.values().flatten().map(|e| e.summary.clone()).collect();
        let (dir, k) = (self.dir.clone(), key.clone());
        let opened = blocking(move || {
            let read = |s: Summary| {
                let sealed = std::fs::read(body_path(&dir, s.folder, s.uid)).ok()?;
                open(&k, &s, &sealed).map(|b| (s, b))
            };
            summaries.into_iter().filter_map(read).collect::<Vec<_>>()
        })
        .await?;

        let mut st = self.state.lock().unwrap();
        if st.epoch != epoch {
            return Ok(());
        }
        for (s, body) in opened {
            if let Some(e) = st.entry(s.folder, s.uid).filter(|e| e.body.is_none() && same_mail(&e.summary, &s)) {
                e.body = Some(body);
            }
        }
        st.key = Some(key);
        Ok(())
    }

    /// Serverdagi eng yangi xatlar ro'yxati. Undan eskilari joyida qoladi — ular
    /// ro'yxat oynasidan chiqib ketgan, xolos; ularni `verify` tekshiradi.
    pub fn set_list(&self, epoch: u64, folder: Folder, list: &[Summary]) {
        let mut st = self.state.lock().unwrap();
        if st.epoch != epoch {
            return;
        }
        let oldest = list.iter().map(|s| s.uid).min().unwrap_or(u32::MAX);
        let (older, window): (Vec<Entry>, Vec<Entry>) =
            st.folders.remove(&folder).unwrap_or_default().into_iter().partition(|e| e.summary.uid < oldest);
        let mut window: HashMap<u32, Entry> = window.into_iter().map(|e| (e.summary.uid, e)).collect();
        let mut entries: Vec<Entry> = list
            .iter()
            .map(|s| {
                let kept = window.remove(&s.uid).filter(|e| same_mail(&e.summary, s));
                Entry { summary: s.clone(), body: kept.and_then(|e| e.body) }
            })
            .collect();
        entries.extend(older);
        st.folders.insert(folder, entries);
    }

    pub fn stale(&self, folder: Folder) -> bool {
        self.state.lock().unwrap().verified.get(&folder).is_none_or(|t| t.elapsed() > VERIFY_TTL)
    }

    /// Papkaga yangi xat tushdi — keyingi sinxronlashda ro'yxati qayta olinsin
    pub fn mark_stale(&self, folder: Folder) {
        self.state.lock().unwrap().verified.remove(&folder);
    }

    pub fn mark_verified(&self, epoch: u64, folder: Folder) {
        let mut st = self.state.lock().unwrap();
        if st.epoch == epoch {
            st.verified.insert(folder, Instant::now());
        }
    }

    /// Ro'yxatga kirmaydigan eski xatlar
    pub fn older(&self, folder: Folder, list: &[Summary]) -> Vec<u32> {
        let listed: HashSet<u32> = list.iter().map(|s| s.uid).collect();
        let st = self.state.lock().unwrap();
        st.folders.get(&folder).into_iter().flatten().map(|e| e.summary.uid).filter(|u| !listed.contains(u)).collect()
    }

    /// Tekshirilgan eski xatlardan serverda qolmaganlarini o'chiradi, o'qilganlik belgisini yangilaydi
    pub fn verify(&self, epoch: u64, folder: Folder, checked: &[u32], found: &[Summary]) {
        let mut st = self.state.lock().unwrap();
        if st.epoch != epoch {
            return;
        }
        let found: HashMap<u32, &Summary> = found.iter().map(|s| (s.uid, s)).collect();
        let checked: HashSet<u32> = checked.iter().copied().collect();
        if let Some(entries) = st.folders.get_mut(&folder) {
            entries.retain_mut(|e| {
                if !checked.contains(&e.summary.uid) {
                    return true;
                }
                let on_server = found.get(&e.summary.uid).filter(|s| same_mail(s, &e.summary));
                on_server.inspect(|s| e.summary.seen = s.seen).is_some()
            });
        }
    }

    pub fn missing(&self, folder: Folder) -> Vec<u32> {
        let st = self.state.lock().unwrap();
        st.folders.get(&folder).into_iter().flatten().filter(|e| e.body.is_none()).map(|e| e.summary.uid).collect()
    }

    /// Xat matnini shifrlab, o'z fayliga yozadi
    pub async fn set_text(&self, epoch: u64, folder: Folder, uid: u32, copies: Vec<Addr>, text: &str) -> Result<()> {
        let body = Body { copies, text: text.chars().take(MAX_TEXT).collect() };
        let _disk = self.disk.lock().await;
        let (key, summary) = {
            let mut st = self.state.lock().unwrap();
            if st.epoch != epoch {
                return Ok(());
            }
            let key = st.key.clone().ok_or_else(|| disk_err("the encryption key is not loaded"))?;
            let Some(e) = st.entry(folder, uid) else { return Ok(()) };
            (key, e.summary.clone())
        };
        let sealed = seal(&key, &summary, &body)?;
        let path = body_path(&self.dir, folder, uid);
        blocking(move || {
            private_dir(path.parent().unwrap_or(&path))?;
            write_private(&path, &sealed)
        })
        .await?
        .map_err(disk_err)?;

        let mut st = self.state.lock().unwrap();
        if let Some(e) = st.entry(folder, uid).filter(|e| same_mail(&e.summary, &summary)) {
            e.body = Some(body);
        }
        Ok(())
    }

    pub fn set_seen(&self, folder: Folder, uid: u32, seen: bool) {
        let mut st = self.state.lock().unwrap();
        if let Some(e) = st.entry(folder, uid) {
            e.summary.seen = seen;
        }
    }

    pub fn remove(&self, folder: Folder, uid: u32) {
        if let Some(l) = self.state.lock().unwrap().folders.get_mut(&folder) {
            l.retain(|e| e.summary.uid != uid);
        }
    }

    pub async fn search(&self, query: &str) -> Vec<Hit> {
        self.load().await;
        let words: Vec<String> = folded(query).split_whitespace().map(str::to_string).collect();
        if words.is_empty() {
            return vec![];
        }
        let st = self.state.lock().unwrap();
        let mut out: Vec<Hit> = vec![];
        for folder in FOLDERS {
            for hit in st.folders.get(&folder).into_iter().flatten().filter_map(|e| e.hit(&words)) {
                // Gmail'da Archive = "All Mail": boshqa papkada topilgan xatni takrorlamaymiz
                let repeated = folder == Folder::Archive
                    && hit.summary.message_id.is_some()
                    && out.iter().any(|h| h.summary.message_id == hit.summary.message_id);
                if !repeated {
                    out.push(hit);
                }
            }
        }
        out
    }

    /// Indeksni yozadi va undan tushib qolgan xatlarning fayllarini o'chiradi
    pub async fn save(&self, epoch: u64) -> Result<()> {
        let mut written = self.disk.lock().await;
        let (json, keep) = {
            let st = self.state.lock().unwrap();
            if st.epoch != epoch {
                return Ok(());
            }
            let mails = st.folders.values().flatten().map(|e| &e.summary);
            let keep: HashSet<PathBuf> = mails.map(|s| body_path(&self.dir, s.folder, s.uid)).collect();
            (serde_json::to_vec(&st.folders).map_err(disk_err)?, keep)
        };
        if *written == json {
            return Ok(());
        }
        let (dir, data) = (self.dir.clone(), json.clone());
        blocking(move || {
            write_private(&dir.join(INDEX), &data)?;
            remove_orphans(&dir, &keep);
            Ok::<_, std::io::Error>(())
        })
        .await?
        .map_err(disk_err)?;
        *written = json;
        Ok(())
    }

    /// Akkaunt almashdi yoki o'chirildi
    pub async fn clear(&self) -> Result<()> {
        self.load().await;
        let mut written = self.disk.lock().await;
        written.clear();
        {
            let mut st = self.state.lock().unwrap();
            *st = State { epoch: st.epoch + 1, ..State::default() };
        }
        let index = self.dir.join(INDEX);
        let removed = [
            tokio::fs::remove_file(&index).await,
            tokio::fs::remove_file(index.with_extension("tmp")).await,
            tokio::fs::remove_dir_all(self.dir.join(BODIES)).await,
        ];
        for r in removed {
            if let Err(e) = r {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(Error::Other(format!("Can't delete saved mail: {e}")));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; KEY_LEN] = [7; KEY_LEN];

    fn mail(folder: Folder, uid: u32, subject: &str) -> Summary {
        Summary {
            uid,
            folder,
            from: Some(Addr { name: Some("Aziza Karimova".into()), email: "aziza@example.org".into() }),
            to: vec![Addr { name: None, email: "bob@example.org".into() }],
            subject: subject.into(),
            date: "2026-01-01T00:00:00Z".into(),
            seen: false,
            message_id: Some(format!("{subject}@x")),
        }
    }

    fn inbox(uid: u32, subject: &str) -> Summary {
        mail(Folder::Inbox, uid, subject)
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mail-core-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    async fn unlocked(d: &Path, key: &[u8; KEY_LEN]) -> (Store, u64) {
        let s = Store::new(d);
        let e = s.epoch().await;
        s.unlock(e, key).await.unwrap();
        (s, e)
    }

    #[tokio::test]
    async fn searches_every_field_and_folder() {
        let d = dir("search");
        let (s, e) = unlocked(&d, &KEY).await;
        s.set_list(e, Folder::Inbox, &[inbox(1, "Toʻlov haqida"), inbox(2, "Other")]);
        s.set_list(e, Folder::Sent, &[mail(Folder::Sent, 1, "Plan")]);
        s.set_list(e, Folder::Archive, &[mail(Folder::Archive, 9, "Other")]);
        let cc = vec![Addr { name: Some("Carol".into()), email: "c@example.org".into() }];
        let long = format!("{}\nİstanbul ОТЧЁТ tayyor", "x ".repeat(100));
        s.set_text(e, Folder::Sent, 1, cc, &long).await.unwrap();

        assert_eq!(s.search("AZIZA").await.len(), 3, "arxivdagi nusxa takrorlanmaydi");
        assert_eq!(s.search("bob@example").await.len(), 3);
        assert_eq!(s.search("to'lov").await[0].summary.uid, 1);
        assert_eq!(s.search("carol").await[0].summary.folder, Folder::Sent);
        let hit = &s.search("plan отчёт").await[0];
        let snip = hit.snippet.as_deref().unwrap();
        assert!(snip.starts_with('…') && snip.contains("ОТЧЁТ tayyor"), "{snip}");
        assert!(s.search("plan yo'q").await.is_empty());
        assert!(s.search("  ").await.is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[tokio::test]
    async fn bodies_are_encrypted_per_mail() {
        let d = dir("crypt");
        let (s, e) = unlocked(&d, &KEY).await;
        s.set_list(e, Folder::Inbox, &[inbox(2, "Mavzu"), inbox(1, "Boshqa")]);
        let cc = || vec![Addr { name: None, email: "yashirin@example.org".into() }];
        s.set_text(e, Folder::Inbox, 1, cc(), "maxfiy matn").await.unwrap();
        s.set_text(e, Folder::Inbox, 2, cc(), "maxfiy matn").await.unwrap();
        s.save(e).await.unwrap();

        let index = std::fs::read_to_string(d.join(INDEX)).unwrap();
        assert!(index.contains("Mavzu") && index.contains("aziza@example.org"));
        assert!(!index.contains("maxfiy") && !index.contains("yashirin"), "{index}");
        let (one, two) = (body_path(&d, Folder::Inbox, 1), body_path(&d, Folder::Inbox, 2));
        let (a, b) = (std::fs::read(&one).unwrap(), std::fs::read(&two).unwrap());
        assert!(a != b && !a.windows(6).any(|w| w == b"maxfiy") && !a.windows(8).any(|w| w == b"yashirin"));
        #[cfg(unix)]
        for (path, mode) in [(d.join(INDEX), 0o600), (one.clone(), 0o600), (d.join(BODIES), 0o700)] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, mode, "{path:?}");
        }

        // Kalitsiz faqat sarlavhalar; kalit bilan matn ham
        let s = Store::new(&d);
        assert_eq!((s.search("mavzu").await.len(), s.search("maxfiy").await.len()), (1, 0));
        assert_eq!(unlocked(&d, &KEY).await.0.search("maxfiy").await.len(), 2);

        // Boshqa kalit, almashtirilgan yoki buzilgan fayl ochilmaydi — qayta yuklanadi
        assert_eq!(unlocked(&d, &[8; KEY_LEN]).await.0.missing(Folder::Inbox), [2, 1]);
        std::fs::write(&two, &a).unwrap();
        std::fs::write(&one, &a[..5]).unwrap();
        assert_eq!(unlocked(&d, &KEY).await.0.missing(Folder::Inbox), [2, 1]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[tokio::test]
    async fn keeps_older_mail_until_server_drops_it() {
        let d = dir("older");
        let (s, e) = unlocked(&d, &KEY).await;
        s.set_list(e, Folder::Inbox, &[inbox(3, "c"), inbox(2, "b"), inbox(1, "a")]);
        for uid in 1..=3 {
            s.set_text(e, Folder::Inbox, uid, vec![], "matn").await.unwrap();
        }
        // 1 va 2 oynadan chiqdi, 4 o'chirilgan 3 ning o'rniga keldi
        let list = [inbox(5, "e"), inbox(3, "yangi")];
        s.set_list(e, Folder::Inbox, &list);
        assert_eq!(s.search("matn").await.len(), 2);
        assert_eq!(s.missing(Folder::Inbox), [5, 3], "UID boshqa xatga o'tsa eski matn qolmaydi");
        let older = s.older(Folder::Inbox, &list);
        assert_eq!(older, [2, 1]);
        s.verify(e, Folder::Inbox, &older, &[Summary { seen: true, ..inbox(1, "a") }]);
        s.save(e).await.unwrap();
        let hits = s.search("matn").await;
        assert!(hits.len() == 1 && hits[0].summary.uid == 1 && hits[0].summary.seen);
        assert!(!body_path(&d, Folder::Inbox, 2).exists() && body_path(&d, Folder::Inbox, 1).exists());

        s.clear().await.unwrap();
        assert!(!d.join(INDEX).exists() && !d.join(BODIES).exists() && !s.unlocked());
        // Eski akkauntdan kechikkan javob
        s.set_list(e, Folder::Inbox, &[inbox(1, "late")]);
        s.set_text(e, Folder::Inbox, 1, vec![], "late").await.unwrap();
        s.save(e).await.unwrap();
        assert!(s.search("late").await.is_empty() && !d.join(INDEX).exists() && !d.join(BODIES).exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
