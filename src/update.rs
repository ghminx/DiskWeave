mod install;
mod network;

pub use install::{
    finish_update, inspect_installation, read_install_result, recover_if_helper, InstallResult,
};

use serde::Deserialize;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;
use std::{ffi::OsStr, io, os::windows::ffi::OsStrExt};

use eframe::egui;

const REPOSITORY: &str = "ghminx/DiskWeave";
const MAX_PACKAGE: usize = 64 * 1024 * 1024;
const CURRENT: &str = env!("CARGO_PKG_VERSION");
type Version = [u16; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    version: Version,
    size: usize,
    digest: [u8; 32],
    download: String,
}

impl Release {
    pub fn label(&self) -> String {
        version_label(self.version)
    }

    pub fn page(&self) -> String {
        format!(
            "https://github.com/{REPOSITORY}/releases/tag/v{}",
            self.label()
        )
    }
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: usize,
    digest: Option<String>,
}

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

fn version_label([major, minor, patch]: Version) -> String {
    format!("{major}.{minor}.{patch}")
}

fn version(label: &str) -> Option<Version> {
    let mut parts = label.split('.');
    let parsed = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    (parts.next().is_none() && version_label(parsed) == label).then_some(parsed)
}

fn digest(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut hash = [0u8; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(hash)
}

fn published_update(body: &[u8], current: Version) -> io::Result<Option<Release>> {
    let releases: Vec<GithubRelease> =
        serde_json::from_slice(body).map_err(crate::output::json_error)?;
    Ok(releases
        .into_iter()
        .filter_map(|release| {
            let label = release.tag_name.strip_prefix('v')?;
            let version = version(label)?;
            if release.draft || release.prerelease || version <= current {
                return None;
            }
            let name = format!("DiskWeave-{label}-windows-x64.zip");
            let download = format!(
                "/{REPOSITORY}/releases/download/{}/{name}",
                release.tag_name
            );
            let expected = format!("https://github.com{download}");
            let asset = release.assets.into_iter().find(|asset| {
                asset.name == name
                    && asset.browser_download_url == expected
                    && (1..=MAX_PACKAGE).contains(&asset.size)
            })?;
            Some(Release {
                version,
                size: asset.size,
                digest: digest(asset.digest?.strip_prefix("sha256:")?)?,
                download,
            })
        })
        .max_by_key(|release| release.version))
}

fn check_published() -> io::Result<Option<Release>> {
    let current = version(CURRENT).ok_or_else(|| io::Error::other("현재 앱 버전 확인 실패"))?;
    let path = format!("/repos/{REPOSITORY}/releases?per_page=30");
    let body = network::get("api.github.com", &path, 2 * 1024 * 1024)?;
    published_update(&body, current)
}

#[derive(Debug, PartialEq, Eq)]
enum CheckOutcome {
    Quiet,
    Current,
    Unavailable,
    Available(Release),
}

fn check_outcome(manual: bool, result: io::Result<Option<Release>>) -> CheckOutcome {
    match result {
        Ok(Some(release)) => CheckOutcome::Available(release),
        Ok(None) if manual => CheckOutcome::Current,
        Err(_) if manual => CheckOutcome::Unavailable,
        _ => CheckOutcome::Quiet,
    }
}

enum Job {
    Check {
        manual: bool,
        result: Receiver<io::Result<Option<Release>>>,
    },
    Download {
        result: Receiver<io::Result<install::Prepared>>,
        transfer: Arc<network::Transfer>,
    },
}

#[derive(Default)]
pub struct Controller {
    job: Option<Job>,
    offer: Option<Release>,
    startup_prompt: bool,
    prepared: Option<install::Prepared>,
    status: Option<String>,
}

fn worker<T: Send + 'static>(
    ctx: &egui::Context,
    action: impl FnOnce() -> T + Send + 'static,
) -> io::Result<Receiver<T>> {
    struct Repaint(egui::Context);
    impl Drop for Repaint {
        fn drop(&mut self) {
            self.0.request_repaint();
        }
    }
    let (send, receive) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("diskweave-update".into())
        .spawn(move || {
            let _repaint = Repaint(ctx);
            let _ = send.send(action());
        })?;
    Ok(receive)
}

fn completed<T>(result: &Receiver<io::Result<T>>) -> Option<io::Result<T>> {
    match result.try_recv() {
        Ok(value) => Some(value),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            Some(Err(io::Error::other("업데이트 작업이 중단됐습니다")))
        }
    }
}

impl Controller {
    pub fn record_startup_result(&mut self, result: String) {
        self.status = Some(result);
    }

    pub fn check(&mut self, ctx: &egui::Context, manual: bool) {
        if let Some(Job::Check {
            manual: visible, ..
        }) = &mut self.job
        {
            *visible |= manual;
            return;
        }
        if self.job.is_some() || self.prepared.is_some() {
            return;
        }
        match worker(ctx, check_published) {
            Ok(result) => {
                self.job = Some(Job::Check { manual, result });
                if manual {
                    self.status = None;
                }
            }
            Err(_) if manual => self.report_unavailable(),
            Err(_) => {}
        }
    }

    fn report_unavailable(&mut self) {
        self.status =
            Some("업데이트를 확인하지 못했습니다. 인터넷 연결을 확인한 뒤 다시 시도하세요.".into());
    }

    pub fn poll(&mut self) {
        match self.job.as_ref() {
            Some(Job::Check { manual, result }) => {
                let Some(result) = completed(result) else {
                    return;
                };
                let startup = !*manual;
                let outcome = check_outcome(*manual, result);
                self.job = None;
                match outcome {
                    CheckOutcome::Available(release) => {
                        self.offer = Some(release);
                        self.startup_prompt = startup;
                        self.status = None;
                    }
                    CheckOutcome::Current => {
                        self.offer = None;
                        self.startup_prompt = false;
                        self.status = Some("설치할 새 버전이 없습니다.".into());
                    }
                    CheckOutcome::Unavailable => self.report_unavailable(),
                    CheckOutcome::Quiet => {}
                }
            }
            Some(Job::Download { result, transfer }) => {
                let Some(result) = completed(result) else {
                    return;
                };
                let cancelled = transfer.cancelled();
                self.job = None;
                if cancelled {
                    self.status = Some("업데이트 다운로드를 취소했습니다.".into());
                } else {
                    match result {
                        Ok(prepared) => self.prepared = Some(prepared),
                        Err(e) => {
                            self.status = Some(format!("업데이트를 준비하지 못했습니다. {e}"))
                        }
                    }
                }
            }
            None => {}
        }
    }

    pub fn start_if_ready(&mut self, ctx: &egui::Context, idle: bool) -> bool {
        if !idle {
            return false;
        }
        let Some(prepared) = &mut self.prepared else {
            return false;
        };
        match prepared.advance() {
            Ok(true) => {
                self.prepared = None;
                self.offer = None;
                self.startup_prompt = false;
                self.status = Some("업데이트를 적용하고 다시 시작합니다.".into());
                true
            }
            Ok(false) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                false
            }
            Err(e) => {
                self.prepared = None;
                self.status = Some(format!("업데이트를 시작하지 못했습니다. {e}"));
                false
            }
        }
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        if self.job.is_some() || self.prepared.is_some() {
            return;
        }
        let Some(release) = self.offer.clone() else {
            return;
        };
        self.status = None;
        let transfer = Arc::new(network::Transfer::new());
        let download = Arc::clone(&transfer);
        match worker(ctx, move || install::prepare(&release, &download)) {
            Ok(result) => self.job = Some(Job::Download { result, transfer }),
            Err(e) => self.status = Some(format!("업데이트를 시작하지 못했습니다. {e}")),
        }
    }

    fn download_status(&self, ui: &mut egui::Ui) -> bool {
        let Some(Job::Download { transfer, .. }) = &self.job else {
            return false;
        };
        let total = self.offer.as_ref().expect("다운로드 중인 릴리스").size;
        let progress = transfer.received() as f32 / total as f32;
        ui.add(egui::ProgressBar::new(progress).show_percentage());
        if transfer.cancelled() {
            ui.small("다운로드 취소 중…");
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        !transfer.cancelled()
    }

    fn cancel_download(&self) {
        if let Some(Job::Download { transfer, .. }) = &self.job {
            transfer.cancel();
        }
    }

    pub fn show_startup_prompt(&mut self, ctx: &egui::Context, idle: bool) -> bool {
        use crate::ui_style;

        let Some(release) = self.offer.as_ref().filter(|_| self.startup_prompt) else {
            return false;
        };
        let downloading = matches!(self.job, Some(Job::Download { .. }));
        let mut download_cancellable = false;
        let waiting = self.prepared.is_some();
        let dialog = egui::Modal::new(egui::Id::unique("startup_update"))
            .frame(ui_style::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 48.0).clamp(220.0, 350.0));
                ui.horizontal(|ui| {
                    let (badge, _) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    ui.painter().rect_filled(badge, 7.0, ui_style::SELECTED);
                    ui.painter().text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        "↻",
                        egui::FontId::proportional(20.0),
                        ui_style::ACCENT,
                    );
                    ui.heading("업데이트가 있습니다");
                });
                ui.add_space(8.0);
                ui.label(format!("DiskWeave {}로 업데이트할까요?", release.label()));
                ui.small("업데이트가 끝나면 앱이 다시 시작됩니다.");
                if downloading {
                    download_cancellable = self.download_status(ui);
                } else if waiting && idle {
                    ui.small("업데이트를 시작하는 중…");
                } else if !idle {
                    ui.small("진행 중인 작업이 끝나면 업데이트할 수 있습니다.");
                } else if let Some(status) = &self.status {
                    ui.colored_label(egui::Color32::LIGHT_RED, status);
                }
                ui_style::dialog_footer(ui, |ui| {
                    let update = ui
                        .add_enabled(
                            idle && self.job.is_none() && !waiting,
                            ui_style::dialog_action("업데이트", false),
                        )
                        .clicked();
                    let cancel = ui
                        .add_enabled(
                            !downloading || download_cancellable,
                            egui::Button::new("취소"),
                        )
                        .clicked();
                    (cancel, update)
                })
            });
        let (cancel, update) = dialog.inner;
        if downloading && cancel {
            self.cancel_download();
        } else if !downloading && (cancel || dialog.should_close()) {
            self.startup_prompt = false;
            self.prepared = None;
        } else if update {
            self.start_download(ctx);
        }
        true
    }

    pub fn show_settings(&mut self, ui: &mut egui::Ui, idle: bool) {
        let downloading = matches!(self.job, Some(Job::Download { .. }));
        let checking = matches!(self.job, Some(Job::Check { .. }));
        let manual_check = matches!(self.job, Some(Job::Check { manual: true, .. }));
        let waiting = self.prepared.is_some();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !manual_check && !downloading && !waiting,
                    egui::Button::new("업데이트 확인"),
                )
                .clicked()
            {
                self.check(ui.ctx(), true);
            }
            if self.offer.is_some()
                && ui
                    .add_enabled(
                        idle && !downloading && !waiting && !checking,
                        egui::Button::new("업데이트하고 다시 시작").fill(crate::ui_style::SELECTED),
                    )
                    .clicked()
            {
                self.start_download(ui.ctx());
            }
        });
        if let Some(release) = &self.offer {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("새 버전 {}", release.label()));
                ui.hyperlink_to("릴리스 보기", release.page());
            });
        }
        if downloading {
            let cancellable = self.download_status(ui);
            if ui
                .add_enabled(cancellable, egui::Button::new("다운로드 취소"))
                .clicked()
            {
                self.cancel_download();
            }
        } else if checking {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.small("업데이트 확인 중…");
            });
        } else if waiting || self.offer.is_some() && !idle {
            ui.small("진행 중인 작업이 끝나면 업데이트할 수 있습니다.");
            if waiting && ui.button("업데이트 취소").clicked() {
                self.prepared = None;
            }
        }
        if let Some(status) = &self.status {
            ui.small(status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_check_cannot_be_replaced_by_a_second_download() {
        let (send, result) = mpsc::channel();
        let mut controller = Controller {
            job: Some(Job::Check {
                manual: true,
                result,
            }),
            offer: Some(Release {
                version: [2, 0, 0],
                size: 8192,
                digest: [1; 32],
                download: "/test".into(),
            }),
            ..Controller::default()
        };
        controller.start_download(&egui::Context::default());
        assert!(matches!(controller.job, Some(Job::Check { .. })));
        send.send(Ok(None)).unwrap();
        controller.poll();
        assert!(controller.job.is_none());
    }

    #[test]
    fn cancelled_and_disconnected_downloads_clear_the_job_for_retry() {
        for cancel in [false, true] {
            let (send, result) = mpsc::channel();
            let transfer = Arc::new(network::Transfer::new());
            let mut controller = Controller {
                job: Some(Job::Download { result, transfer }),
                ..Controller::default()
            };
            if cancel {
                controller.cancel_download();
            }
            drop(send);
            controller.poll();
            assert!(controller.job.is_none());
            assert!(controller.prepared.is_none());
            let expected = if cancel {
                "다운로드를 취소"
            } else {
                "작업이 중단"
            };
            assert!(controller.status.unwrap().contains(expected));
        }
    }

    #[test]
    fn startup_offer_opens_a_dismissible_prompt_and_keeps_the_settings_offer() {
        let ctx = egui::Context::default();
        crate::ui_style::apply(&ctx);
        let release = Release {
            version: [1, 0, 2],
            size: 8192,
            digest: [1; 32],
            download: "/test".into(),
        };
        for manual in [false, true] {
            let (send, result) = mpsc::channel();
            send.send(Ok(Some(release.clone()))).unwrap();
            let mut controller = Controller {
                job: Some(Job::Check { manual, result }),
                ..Controller::default()
            };
            controller.poll();
            let mut draw = |events: Vec<_>, expected| {
                let mut frame = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(480.0, 320.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| assert_eq!(controller.show_startup_prompt(ui.ctx(), true), expected),
                );
                frame.textures_delta.clear();
                frame.shapes
            };
            draw(vec![], !manual);
            if !manual {
                let shapes = draw(vec![], true);
                let cancel = shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == "취소" => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .expect("취소 버튼이 표시되어야 함");
                draw(vec![egui::Event::PointerMoved(cancel)], true);
                for pressed in [true, false] {
                    draw(
                        vec![egui::Event::PointerButton {
                            pos: cancel,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        true,
                    );
                }
                draw(vec![], false);
            }
            assert_eq!(controller.offer, Some(release.clone()));
            assert!(controller.job.is_none());
        }
    }

    #[test]
    fn unreachable_connection_is_silent_on_startup_and_reported_on_request() {
        let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let offline = || network::request("127.0.0.1", port, "/releases", 1024).map(|_| None);
        assert_eq!(check_outcome(false, offline()), CheckOutcome::Quiet);
        assert_eq!(check_outcome(true, offline()), CheckOutcome::Unavailable);
        assert_eq!(check_outcome(true, Ok(None)), CheckOutcome::Current);
    }

    #[test]
    fn offers_the_highest_newer_verified_windows_package() {
        let entry = |label: &str, draft, prerelease, digest: Option<String>, origin: &str| {
            let name = format!("DiskWeave-{label}-windows-x64.zip");
            serde_json::json!({
                "tag_name": format!("v{label}"), "draft": draft, "prerelease": prerelease,
                "assets":[{
                    "name": name, "size": 8192, "digest": digest,
                    "browser_download_url": format!("{origin}/{REPOSITORY}/releases/download/v{label}/{name}")
                }]
            })
        };
        let checksum = Some(format!("sha256:{}", "01".repeat(32)));
        let origin = "https://github.com";
        let entries = vec![
            entry("0.1.16", false, true, checksum.clone(), origin),
            entry("2.0.0", true, false, checksum.clone(), origin),
            entry("1.3.0", false, true, checksum.clone(), origin),
            entry("1.2.0", false, false, None, origin),
            entry(
                "1.1.0",
                false,
                false,
                checksum.clone(),
                "https://elsewhere.invalid",
            ),
            entry("1.0.1", false, false, checksum.clone(), origin),
            entry("1.0.0", false, false, checksum, origin),
        ];
        let body = serde_json::to_vec(&entries).unwrap();
        let offered = published_update(&body, [1, 0, 0]).unwrap().unwrap();
        assert_eq!(offered.version, [1, 0, 1]);
        assert_eq!(offered.digest, [1; 32]);
        assert_eq!(
            offered.page(),
            "https://github.com/ghminx/DiskWeave/releases/tag/v1.0.1"
        );
        assert!(published_update(&body, [1, 0, 1]).unwrap().is_none());
    }
}
