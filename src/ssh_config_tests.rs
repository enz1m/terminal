use super::*;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "terminal-ssh-config-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(root.join(".ssh/config.d")).unwrap();
        Self(root)
    }
    fn write(&self, relative: &str, body: &str) {
        fs::write(self.0.join(relative), body).unwrap();
    }
    fn load(&self) -> Vec<OpenSshHost> {
        load_user_config(&self.0.join(".ssh/config"), &self.0).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
