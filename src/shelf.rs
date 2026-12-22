use super::*;
use std::{collections::VecDeque, io, path::Path};

fn root() -> PathBuf {
    file().with_file_name("Shelf")
}

fn stored(base: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(base).into_iter().flatten().flatten() {
        if !entry.file_name().to_string_lossy().starts_with("item-")
            || !entry.file_type().is_ok_and(|t| t.is_dir())
        {
            continue;
        }
        for f in fs::read_dir(entry.path()).into_iter().flatten().flatten() {
            if f.file_type().is_ok_and(|t| t.is_file()) {
                paths.push(f.path());
            }
        }
    }
    paths.sort_unstable_by(|a, b| b.cmp(a));
    paths
}

fn store(base: &Path, source: &Path) -> io::Result<PathBuf> {
    let name = source.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    if !source.is_file() || source.starts_with(base) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(base)?;
    let id = format!("{}-{}", Local::now().timestamp_micros(), std::process::id());
    let pending = base.join(format!("pending-{id}"));
    let dest = base.join(format!("item-{id}"));
    fs::create_dir(&pending)?;
    let copy = pending.join(name);
    if let Err(e) = fs::copy(source, &copy).and_then(|_| fs::rename(&pending, &dest)) {
        let _ = fs::remove_file(copy);
        let _ = fs::remove_dir(pending);
        return Err(e);
    }
    Ok(dest.join(name))
}

pub struct Shelf {
    pub files: Vec<PathBuf>,
    pending: VecDeque<PathBuf>,
    pub confirm: Option<PathBuf>,
}
impl Shelf {
    pub fn new() -> Self {
        Self {
            files: stored(&root()),
            pending: VecDeque::new(),
            confirm: None,
        }
    }
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }
    pub fn enqueue(&mut self, path: PathBuf, tx: &Sender<Event>, ctx: &Context) {
        if self.files.contains(&path) || self.pending.contains(&path) {
            return;
        }
        self.pending.push_back(path);
        if self.pending.len() == 1 {
            self.next(tx, ctx);
        }
    }
    fn next(&self, tx: &Sender<Event>, ctx: &Context) {
        let Some(path) = self.pending.front().cloned() else {
            return;
        };
        let tx = tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = store(&root(), &path).map_err(|e| {
                format!(
                    "Could not save {}: {e}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )
            });
            let _ = tx.send(Event::Stored(result));
            ctx.request_repaint();
        });
    }
    pub fn finish(
        &mut self,
        result: Result<PathBuf, String>,
        tx: &Sender<Event>,
        ctx: &Context,
    ) -> Result<(), String> {
        self.pending.pop_front();
        self.next(tx, ctx);
        self.files.insert(0, result?);
        Ok(())
    }
    pub fn remove(&mut self, p: &Path) -> io::Result<()> {
        if !self.files.iter().any(|v| v == p) || !p.starts_with(root()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if let Err(e) = fs::remove_file(p) {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
        self.files.retain(|v| v != p);
        if let Some(folder) = p.parent() {
            let _ = fs::remove_dir(folder);
        }
        Ok(())
    }
}
#[test]
fn independent_copies() {
    let folder = std::env::temp_dir().join(format!(
        "ravenotch-test-{}",
        Local::now().timestamp_micros()
    ));
    fs::create_dir(&folder).unwrap();
    let source = folder.join("test.txt");
    let base = folder.join("Shelf");
    fs::write(&source, "one").unwrap();
    let first = store(&base, &source).unwrap();
    fs::write(&source, "two").unwrap();
    let second = store(&base, &source).unwrap();
    fs::remove_file(source).unwrap();
    assert_eq!(fs::read_to_string(first).unwrap(), "one");
    assert_eq!(fs::read_to_string(second).unwrap(), "two");
    assert_eq!(stored(&base).len(), 2);
    fs::remove_dir_all(folder).unwrap();
}
