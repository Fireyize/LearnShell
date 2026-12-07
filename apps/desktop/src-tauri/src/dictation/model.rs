//! The speech model, Parakeet Unified EN 0.6B (`Q8_0`): the copy the Handy app already downloaded
//! when there is one, otherwise one downloaded once into the app's data. Either is checked against
//! its SHA-256 before it's used.

use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use sha2::{Digest, Sha256};

const SHA256: &str = "4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795";
const FILE: &str = "parakeet-unified-en-0.6b-Q8_0.gguf";
const URL: &str = "https://huggingface.co/handy-computer/parakeet-unified-en-0.6b-gguf/resolve/main/parakeet-unified-en-0.6b-Q8_0.gguf";

/// Handy's copy: the Hugging Face cache names each file by its SHA-256.
fn handy() -> Option<PathBuf> {
    std::env::home_dir().map(|home| {
        home.join(
            ".cache/huggingface/hub/models--handy-computer--parakeet-unified-en-0.6b-gguf/blobs",
        )
        .join(SHA256)
    })
}

/// The checked model file, downloaded into `folder` first if no good copy exists. `downloading`
/// is called just before a download starts.
pub async fn find_or_download(
    folder: &Path,
    downloading: impl FnOnce(),
) -> Result<PathBuf, String> {
    let ours = folder.join(FILE);
    for path in handy().into_iter().chain([ours.clone()]) {
        let hash = File::open(&path)
            .ok()
            .and_then(|mut file| sha256(&mut file).ok());
        if hash.as_deref() == Some(SHA256) {
            return Ok(path);
        }
    }
    downloading();
    download(folder, &ours)
        .await
        .map_err(|error| format!("Couldn't download the speech model: {error}"))?;
    Ok(ours)
}

async fn download(folder: &Path, to: &Path) -> Result<(), String> {
    let http = reqwest::Client::builder()
        .user_agent(concat!("LearnShell/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = http
        .get(URL)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.to_string())?;
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let part = to.with_extension("part");
    let mut file = File::create(&part).map_err(|error| error.to_string())?;
    let mut hash = Sha256::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        hash.update(&chunk);
        file.write_all(&chunk).map_err(|error| error.to_string())?;
    }
    drop(file);
    if format!("{:x}", hash.finalize()) != SHA256 {
        let _ = std::fs::remove_file(&part);
        return Err("the file that arrived isn't the expected one".into());
    }
    std::fs::rename(&part, to).map_err(|error| error.to_string())
}

fn sha256(file: &mut impl Read) -> Result<String, String> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buffer[..read]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_like_sha256sum() {
        assert_eq!(
            sha256(&mut &b"abc"[..]).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
