use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Pinned to a revision so the hash below stays true when the repository changes.
const URL: &str = "https://huggingface.co/sakasegawa/Haas-ja-v1.5-GGUF/resolve/ddee7137f2df76c246607664c136d2a29aba30a2/Haas-629M-ja-v1.5-Q4_K.gguf";
pub const SIZE: u64 = 379_360_544;
const SHA256: &str = "7b3070e07c37450d1d66a9bf90d7edb7d753e653aa2f40038f57bb9fed594daf";

pub fn fetch(dest: &Path, progress: impl FnMut(u64)) -> Result<(), String> {
    // The OS's own TLS and certificate store, so networks that inspect HTTPS
    // with a locally trusted certificate still work.
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent = ureq::Agent::config_builder().tls_config(tls).build().new_agent();
    let mut response = agent.get(URL).call().map_err(|e| e.to_string())?;
    let body = response.body_mut().with_config().limit(SIZE).reader();
    save(body, dest, SHA256, progress)
}

/// Writes beside `dest` first and moves it into place only once the hash
/// matches, so an interrupted or damaged download never looks like a model.
pub fn save(from: impl Read, dest: &Path, sha256: &str, progress: impl FnMut(u64)) -> Result<(), String> {
    let part = dest.with_extension("part");
    let written = dest.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| copy(from, &part, progress));
    let result = match written {
        Ok(hash) if hash == sha256 => fs::rename(&part, dest).map_err(|e| e.to_string()),
        Ok(_) => Err("ダウンロードしたファイルが壊れていました。".into()),
        Err(e) => Err(e.to_string()),
    };
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn copy(mut from: impl Read, to: &Path, mut progress: impl FnMut(u64)) -> io::Result<String> {
    let mut file = File::create(to)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1 << 16];
    let mut done = 0;
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        done += n as u64;
        progress(done);
    }
    file.sync_all()?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Read};
    use std::path::PathBuf;

    const HELLO_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    fn place(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mikotoba-download-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("sub").join("model.gguf")
    }

    fn leftovers(dest: &Path) -> Vec<String> {
        std::fs::read_dir(dest.parent().unwrap())
            .map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn keeps_the_file_when_the_hash_matches() {
        let dest = place("ok");
        let mut seen = vec![];
        save(&b"hello"[..], &dest, HELLO_SHA256, |done| seen.push(done)).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
        assert_eq!(leftovers(&dest), ["model.gguf"]);
        assert_eq!(seen.last(), Some(&5));
    }

    #[test]
    fn leaves_nothing_when_the_hash_differs() {
        let dest = place("bad");
        assert!(save(&b"hellO"[..], &dest, HELLO_SHA256, |_| {}).is_err());
        assert!(leftovers(&dest).is_empty());
    }

    /// Downloads the real 380 MB model: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn fetches_the_pinned_model() {
        let dest = place("real");
        fetch(&dest, |_| {}).unwrap();
        assert_eq!(std::fs::metadata(&dest).unwrap().len(), SIZE);
        std::fs::remove_file(&dest).unwrap();
    }

    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("connection reset"))
        }
    }

    #[test]
    fn leaves_nothing_when_the_connection_drops() {
        let dest = place("broken");
        assert!(save(Broken, &dest, HELLO_SHA256, |_| {}).unwrap_err().contains("connection reset"));
        assert!(leftovers(&dest).is_empty());
    }
}
