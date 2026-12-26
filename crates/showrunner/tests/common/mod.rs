use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
pub struct Temp(pub PathBuf);
impl Temp {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "room-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    pub fn sample() -> Self {
        let t = Self::new();
        let source = Path::new("../../fixtures/room");
        fs::copy(source.join("Series.toml"), t.0.join("Series.toml")).unwrap();
        fs::create_dir(t.0.join("development")).unwrap();
        for file in fs::read_dir(source.join("development")).unwrap() {
            let f = file.unwrap();
            fs::copy(f.path(), t.0.join("development").join(f.file_name())).unwrap();
        }
        t
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
