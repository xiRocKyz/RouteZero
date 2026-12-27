//! User-initiated release lookup. Only compare versions. Never run downloaded files.
use eframe::egui::Context;
use semver::Version;
use serde::Deserialize;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows::{
    Win32::Networking::WinHttp::*,
    core::{PCWSTR, w},
};

pub const RELEASES: &str = "https://github.com/xiRocKyz/RouteZero/releases/latest";
pub const ROCKYKIT: &str = "https://github.com/xiRocKyz/RockyKit";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub enum Check {
    #[default]
    Idle,
    Checking(mpsc::Receiver<Result<Option<Version>, String>>),
    Current,
    Available(Version),
    Failed(String),
}

impl Check {
    pub fn start(&mut self, ctx: &Context) {
        if matches!(self, Self::Checking(_)) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        *self = Self::Checking(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(latest());
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Self::Checking(rx) = self {
            *self = match rx.try_recv() {
                Ok(Ok(Some(v))) => Self::Available(v),
                Ok(Ok(None)) => Self::Current,
                Ok(Err(msg)) => Self::Failed(msg),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Self::Failed("Update check interrupted.".into())
                }
                Err(mpsc::TryRecvError::Empty) => return,
            };
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn compare(data: &[u8], installed: &str) -> Result<Option<Version>, String> {
    let release: Release = serde_json::from_slice(data).map_err(|_| "Invalid GitHub response.")?;
    let tag = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let version = Version::parse(tag).map_err(|_| "Unrecognized release version.")?;
    let local = Version::parse(installed).map_err(|_| "Unrecognized installed version.")?;
    if release.draft || release.prerelease || !version.pre.is_empty() {
        return Err("No stable version in GitHub response.".into());
    }
    Ok(version.cmp_precedence(&local).is_gt().then_some(version))
}

fn latest() -> Result<Option<Version>, String> {
    let (status, data) = fetch().map_err(|_| "Could not reach GitHub. Check your connection.")?;
    match status {
        200 => compare(&data, CURRENT),
        404 => Err("No public release found.".into()),
        403 | 429 => Err("GitHub limited the request. Try again later.".into()),
        _ => Err(format!("GitHub returned HTTP {status}.")),
    }
}

// Owned synchronous WinHTTP handles close in reverse creation order on every return.
struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> windows::core::Result<Self> {
        if raw.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn fetch() -> windows::core::Result<(u32, Vec<u8>)> {
    // SAFETY: All strings outlive their synchronous calls. The buffers and counts
    // are sized in bytes. The session, connection and request remain live during reads.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("RouteZero"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10000)?;
        let connection = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            w!("/repos/xiRocKyz/RouteZero/releases/latest"),
            PCWSTR::null(),
            PCWSTR::null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, null_mut())?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            null_mut(),
        )?;
        let mut data = Vec::new();
        let mut chunk = [0u8; 8192];
        while status == 200 && data.len() < 1024 * 1024 {
            let mut read = 0;
            WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            )?;
            if read == 0 {
                break;
            }
            data.extend_from_slice(&chunk[..read as usize]);
        }
        Ok((status, data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_releases_only() {
        let response = br#"{"tag_name":"v0.10.1","draft":false,"prerelease":false}"#;
        assert_eq!(
            compare(response, "0.9.9").unwrap().unwrap().to_string(),
            "0.10.1"
        );
        for installed in ["0.10.1", "0.10.1+build", "1.0.0"] {
            assert_eq!(compare(response, installed).unwrap(), None);
        }
        for invalid in [
            r#"{"tag_name":"v2.0.0","draft":true,"prerelease":false}"#,
            r#"{"tag_name":"v1.0.0-beta.1","draft":false,"prerelease":true}"#,
            r#"{"tag_name":"latest","draft":false,"prerelease":false}"#,
            "{}",
        ] {
            assert!(compare(invalid.as_bytes(), "0.1.0").is_err());
        }
    }
    #[test]
    #[ignore = "requires network access and a public GitHub release"]
    fn published_release() {
        let (code, body) = fetch().unwrap();
        assert_eq!(code, 200);
        let _ = compare(&body, CURRENT).unwrap();
    }
}
