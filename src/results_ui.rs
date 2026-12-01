use crate::documents::{Documents, Status, Task, Update};
use crate::export::ExportScope;
use crate::global_search::Hit;
use crate::locations::Snapshot;
use crate::snapshot::SavedScan;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{
    mpsc::{self, Receiver, TryRecvError},
    Arc,
};

#[derive(Default)]
pub struct ExportContext {
    pub sources: Vec<Snapshot>,
    pub selected: Option<usize>,
    pub folder: Option<usize>,
    pub matches: Option<(Vec<Snapshot>, Vec<Hit>)>,
    pub direct_search: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportSelection {
    Folder,
    Location,
    Matches,
    All,
}

struct ExportDraft {
    context: ExportContext,
    selection: ExportSelection,
}

impl ExportContext {
    fn scope(&self, selection: ExportSelection) -> Option<(Vec<Snapshot>, ExportScope)> {
        match selection {
            ExportSelection::Folder => Some((
                self.sources.clone(),
                ExportScope::Folder {
                    source: self.selected?,
                    folder: self.folder?,
                },
            )),
            ExportSelection::Location => {
                Some((self.sources.clone(), ExportScope::Location(self.selected?)))
            }
            ExportSelection::Matches => {
                let (matched_sources, hits) = self.matches.as_ref()?;
                let mut sources = self.sources.clone();
                let source_indexes: Vec<_> = matched_sources
                    .iter()
                    .map(|matched| {
                        if let Some(index) = sources.iter().position(|source| {
                            source.id == matched.id && source.generation == matched.generation
                        }) {
                            index
                        } else {
                            let index = sources.len();
                            sources.push(matched.clone());
                            index
                        }
                    })
                    .collect();
                let hits = hits
                    .iter()
                    .map(|hit| Hit {
                        source: source_indexes[hit.source],
                        item: hit.item,
                    })
                    .collect();
                Some((sources, ExportScope::Matches(hits)))
            }
            ExportSelection::All => {
                (!self.sources.is_empty()).then(|| (self.sources.clone(), ExportScope::All))
            }
        }
    }

    fn allows(&self, selection: ExportSelection) -> bool {
        match selection {
            ExportSelection::Folder => self.selected.is_some() && self.folder.is_some(),
            ExportSelection::Location => self.selected.is_some(),
            ExportSelection::Matches => self.matches.is_some(),
            ExportSelection::All => !self.sources.is_empty(),
        }
    }
}
enum Draft {
    Save(Arc<SavedScan>),
    Export {
        sources: Vec<Snapshot>,
        scope: ExportScope,
    },
}
impl Draft {
    fn task(self, path: PathBuf, overwrite: bool) -> Task {
        match self {
            Self::Save(record) => Task::Save {
                record,
                path,
                overwrite,
            },
            Self::Export { sources, scope } => Task::Export {
                sources,
                scope,
                path,
                overwrite,
            },
        }
    }
}
enum Picked {
    Write(Draft, PathBuf, bool),
    Open(PathBuf),
    Before(PathBuf),
    After(PathBuf),
    Cancelled,
    Failed(String),
}
#[derive(Default)]
pub struct ResultsUi {
    export: Option<ExportDraft>,
    pub job: Documents,
    pub compare_open: bool,
    pub before: Option<PathBuf>,
    pub after: Option<PathBuf>,
    chooser: Option<Receiver<Picked>>,
    overwrite: Option<(Draft, PathBuf)>,
    pub query: String,
    kind: Option<crate::comparison::ChangeKind>,
    folders_only: bool,
    visible: Vec<usize>,
    filter_key: Option<(String, Option<crate::comparison::ChangeKind>, bool)>,
}
fn dialog(title: &'static str, ctx: &egui::Context, width: f32) -> egui::Window<'static> {
    let rect = ctx.viewport_rect().shrink(16.0);
    let width = width.min(rect.width() - 32.0);
    egui::Window::new(title)
        .frame(crate::ui_style::dialog_frame())
        .title_frame(
            egui::Frame::new()
                .fill(crate::ui_style::SIDEBAR)
                .inner_margin(8),
        )
        .default_width(width)
        .max_width(rect.width() - 32.0)
        .max_height(rect.height() - 32.0)
        .default_pos(rect.center() - egui::vec2(width / 2.0, 160.0))
        .constrain_to(rect)
        .vscroll(true)
        .collapsible(false)
}
impl ResultsUi {
    pub fn open_export(&mut self, context: ExportContext) {
        if self.export.is_some() {
            return;
        }
        let selection = [
            ExportSelection::Matches,
            ExportSelection::Folder,
            ExportSelection::Location,
            ExportSelection::All,
        ]
        .into_iter()
        .find(|&selection| context.allows(selection));
        if let Some(selection) = selection {
            self.export = Some(ExportDraft { context, selection });
        }
    }

    pub fn busy(&self) -> bool {
        self.job.running() || self.chooser.is_some() || self.overwrite.is_some()
    }
    fn choose(&mut self, action: impl FnOnce() -> Picked + Send + 'static) {
        if self.busy() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(action());
        });
        self.chooser = Some(receiver);
    }
    fn destination(&mut self, draft: Draft, extension: &'static str, filename: &'static str) {
        self.choose(move || {
            let path = rfd::FileDialog::new()
                .set_title("저장 위치 선택")
                .add_filter(extension, &[extension])
                .set_file_name(filename)
                .save_file();
            match path {
                Some(path) => match path.try_exists() {
                    Ok(exists) => Picked::Write(draft, path, exists),
                    Err(error) => Picked::Failed(error.to_string()),
                },
                None => Picked::Cancelled,
            }
        });
    }
    pub fn poll(&mut self) -> Update {
        if let Some(receiver) = &self.chooser {
            let picked = match receiver.try_recv() {
                Ok(value) => Some(value),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Picked::Failed(
                    "파일 선택 창이 예기치 않게 종료되었습니다".into(),
                )),
            };
            if let Some(picked) = picked {
                self.chooser = None;
                match picked {
                    Picked::Write(draft, path, true) => self.overwrite = Some((draft, path)),
                    Picked::Write(draft, path, false) => self.start(draft.task(path, false)),
                    Picked::Open(path) => self.start(Task::Load(path)),
                    Picked::Before(path) => self.before = Some(path),
                    Picked::After(path) => self.after = Some(path),
                    Picked::Failed(error) => self.job.status = Status::Failed(error),
                    Picked::Cancelled => {}
                }
            }
        }
        let update = self.job.poll();
        if update == Update::ViewChanged {
            self.filter_key = None;
            self.query.clear();
            self.kind = None;
            self.folders_only = false;
        }
        update
    }
    fn start(&mut self, task: Task) {
        if let Err(error) = self.job.start(task) {
            self.job.status = Status::Failed(error.to_string());
        }
    }
    pub fn menu(
        &mut self,
        ui: &mut egui::Ui,
        scanning: bool,
        record: Option<Arc<SavedScan>>,
        available: bool,
        archived: bool,
    ) -> bool {
        let mut export_requested = false;
        ui.add_enabled_ui(!scanning && !self.busy(), |ui| {
            ui.menu_button("결과", |ui| {
                if ui
                    .add_enabled(available, egui::Button::new("내보내기…"))
                    .clicked()
                {
                    export_requested = true;
                    ui.close();
                }
                if ui
                    .add_enabled(record.is_some(), egui::Button::new("분석 결과 저장…"))
                    .clicked()
                {
                    self.destination(Draft::Save(record.unwrap()), "dwsnap", "DiskWeave.dwsnap");
                    ui.close();
                }
                if ui
                    .add_enabled(!archived, egui::Button::new("저장된 결과 열기…"))
                    .on_disabled_hover_text("현재 분석으로 돌아간 뒤 이용하세요.")
                    .clicked()
                {
                    self.choose(|| {
                        rfd::FileDialog::new()
                            .set_title("저장된 분석 결과 열기")
                            .add_filter("DiskWeave 분석 결과", &["dwsnap"])
                            .pick_file()
                            .map(Picked::Open)
                            .unwrap_or(Picked::Cancelled)
                    });
                    ui.close();
                }
                if ui
                    .add_enabled(!archived, egui::Button::new("결과 비교…"))
                    .on_disabled_hover_text("현재 분석으로 돌아간 뒤 이용하세요.")
                    .clicked()
                {
                    self.compare_open = true;
                    ui.close();
                }
            });
        });
        export_requested
    }
    pub fn status(&mut self, ui: &mut egui::Ui) {
        if self.job.running() {
            ui.horizontal_wrapped(|ui| {
                crate::ui_style::activity_indicator(ui);
                ui.label(self.job.stage());
                if ui.button("작업 취소").clicked() {
                    self.job.cancel();
                }
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        } else if self.chooser.is_some() {
            ui.label("파일 선택 창에서 위치를 선택하세요.");
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        } else {
            match &self.job.status {
                Status::Failed(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
                Status::Cancelled => {
                    ui.label("작업을 취소했습니다. 이전 결과는 유지됩니다.");
                }
                _ => {}
            }
        }
    }
    pub fn windows(&mut self, ctx: &egui::Context) {
        if let Some(mut draft) = self.export.take() {
            let mut open = true;
            let context = &draft.context;
            let mut close = false;
            dialog("CSV 내보내기", ctx, 440.0)
                .vscroll(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    egui::ScrollArea::vertical()
                        .id_salt("export_body")
                        .max_height(
                            (ctx.content_rect().height()
                                - if matches!(self.job.status, Status::Idle) {
                                    200.0
                                } else {
                                    280.0
                                })
                            .max(100.0),
                        )
                        .show(ui, |ui| {
                            ui.strong("저장 범위");
                            if context.direct_search {
                                ui.weak("직접 검색 중에는 스캔한 위치만 내보낼 수 있습니다.");
                            }
                            for (selection, label) in [
                                (ExportSelection::Folder, "현재 폴더와 하위 항목"),
                                (ExportSelection::Location, "현재 분석 대상 전체"),
                                (ExportSelection::Matches, "현재 검색 결과"),
                                (ExportSelection::All, "모든 분석 위치"),
                            ] {
                                if ui
                                    .add_enabled(
                                        context.allows(selection),
                                        egui::RadioButton::new(draft.selection == selection, label),
                                    )
                                    .clicked()
                                {
                                    draft.selection = selection;
                                }
                            }
                            if matches!(
                                draft.selection,
                                ExportSelection::Folder | ExportSelection::Location
                            ) {
                                if let Some(source) =
                                    context.selected.and_then(|id| context.sources.get(id))
                                {
                                    let folder = if draft.selection == ExportSelection::Folder {
                                        context.folder.unwrap_or(0)
                                    } else {
                                        0
                                    };
                                    let path =
                                        source.scan.folders[folder].path.display().to_string();
                                    crate::ui_style::dialog_card().show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.small("내보낼 대상");
                                        ui.add(egui::Label::new(&path).truncate())
                                            .on_hover_text(path);
                                    });
                                }
                            }
                            if context
                                .sources
                                .iter()
                                .any(|s| s.scan.error_count > 0 || s.scan.metadata_error_count > 0)
                            {
                                ui.colored_label(
                                    egui::Color32::YELLOW,
                                    "일부 항목을 읽지 못한 분석 결과입니다.",
                                );
                            }
                            ui.weak("미확인 값은 빈칸입니다. 폴더 크기는 하위 항목을 포함합니다.");
                        });
                    self.status(ui);
                    crate::ui_style::dialog_footer(ui, |ui| {
                        if ui
                            .add_enabled(
                                context.allows(draft.selection) && !self.busy(),
                                crate::ui_style::dialog_action("저장 위치 선택…", false),
                            )
                            .on_hover_text("이 창을 열었을 때의 결과를 저장합니다.")
                            .clicked()
                        {
                            let (sources, scope) = context
                                .scope(draft.selection)
                                .expect("선택 가능한 CSV 범위");
                            self.destination(
                                Draft::Export { sources, scope },
                                "csv",
                                "DiskWeave.csv",
                            );
                            close = true;
                        }
                        if ui.button("닫기").clicked() {
                            close = true;
                        }
                    });
                });
            if open && !close && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.export = Some(draft);
            }
        }
        if self.compare_open {
            let mut open = true;
            dialog("분석 결과 비교", ctx, 480.0)
                .vscroll(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    egui::ScrollArea::vertical()
                        .id_salt("comparison_inputs")
                        .max_height((ctx.content_rect().height() - 165.0).max(80.0))
                        .show(ui, |ui| {
                            ui.weak("같은 경로의 전체 분석 결과 두 개를 선택하세요.");
                            for before in [true, false] {
                                let title = if before {
                                    "기준 결과"
                                } else {
                                    "새 결과"
                                };
                                let label = if before { &self.before } else { &self.after }
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "선택한 파일 없음".into());
                                crate::ui_style::dialog_card().show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.small(title);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(
                                            ui.available_width(),
                                            ui.spacing().interact_size.y,
                                        ),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add_enabled(
                                                    !self.busy(),
                                                    egui::Button::new("찾아보기…"),
                                                )
                                                .clicked()
                                            {
                                                self.choose(move || {
                                                    rfd::FileDialog::new()
                                                        .set_title(if before {
                                                            "기준 결과 선택"
                                                        } else {
                                                            "새 결과 선택"
                                                        })
                                                        .add_filter(
                                                            "DiskWeave 분석 결과",
                                                            &["dwsnap"],
                                                        )
                                                        .pick_file()
                                                        .map(|p| {
                                                            if before {
                                                                Picked::Before(p)
                                                            } else {
                                                                Picked::After(p)
                                                            }
                                                        })
                                                        .unwrap_or(Picked::Cancelled)
                                                });
                                            }
                                            ui.with_layout(
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add(egui::Label::new(&label).truncate())
                                                        .on_hover_text(label);
                                                },
                                            );
                                        },
                                    );
                                });
                            }
                        });
                    self.status(ui);
                    crate::ui_style::dialog_footer(ui, |ui| {
                        if ui
                            .add_enabled(
                                self.before.is_some() && self.after.is_some() && !self.busy(),
                                crate::ui_style::dialog_action("비교 시작", false),
                            )
                            .clicked()
                        {
                            self.start(Task::Compare {
                                before: self.before.clone().unwrap(),
                                after: self.after.clone().unwrap(),
                            });
                            self.compare_open = false;
                        }
                        if ui.button("닫기").clicked() {
                            self.compare_open = false;
                        }
                    });
                });
            self.compare_open &= open && !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        }
        if let Some((_, path)) = &self.overwrite {
            let mut replace = false;
            let mut cancel = false;
            dialog("같은 이름의 파일이 있습니다", ctx, 420.0)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    crate::ui_style::dialog_card().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(egui::Label::new(path.display().to_string()).wrap());
                    });
                    crate::ui_style::dialog_footer(ui, |ui| {
                        replace = ui
                            .add(crate::ui_style::dialog_action("덮어쓰기", true))
                            .clicked();
                        cancel = ui.button("취소").clicked();
                    });
                });
            if replace {
                let (draft, path) = self.overwrite.take().unwrap();
                self.start(draft.task(path, true));
            }
            if cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.overwrite = None;
            }
        }
        if self.export.is_none()
            && !self.compare_open
            && (!matches!(self.job.status, Status::Idle) || self.chooser.is_some())
        {
            let mut dismiss = false;
            dialog("결과 작업", ctx, 380.0)
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -42.0))
                .default_width(380.0)
                .default_height(160.0)
                .min_height(40.0)
                .collapsible(false)
                .show(ctx, |ui| {
                    self.status(ui);
                    if !self.busy() {
                        dismiss = ui.button("확인").clicked();
                    }
                });
            if dismiss {
                self.job.status = Status::Idle;
            }
        }
    }
    pub fn comparison(&mut self, ui: &mut egui::Ui, report: &crate::comparison::Comparison) {
        use crate::comparison::ChangeKind;
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        egui::Frame::new().fill(crate::ui_style::SURFACE).inner_margin(18).show(ui,|ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!self.busy(),egui::Button::new("← 현재 분석으로 돌아가기")).clicked(){self.job.back();}
                ui.heading("분석 결과 비교");
            });
            ui.add(egui::Label::new(report.root.display().to_string()).truncate()).on_hover_text(report.root.display().to_string());
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("기준 · {}",crate::local_date::display(Some(report.before_time))));
                ui.label(format!("새 결과 · {}",crate::local_date::display(Some(report.after_time))));
            });
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("기준 {}",crate::presentation::SizeDisplay::new(report.before_bytes).text));
                ui.strong(format!("새 결과 {}",crate::presentation::SizeDisplay::new(report.after_bytes).text));
                ui.colored_label(crate::ui_style::ACCENT,format!("확인된 크기 변화 {}",signed(report.delta)));
            });
            if report.incomplete {ui.colored_label(egui::Color32::YELLOW,"누락되었거나 제외된 항목이 있습니다. 추가·삭제 여부와 폴더 크기 변화는 확인이 필요합니다.");}
            if report.volume_unverified {ui.small("드라이브 식별 정보가 없어 같은 저장 장치인지 확인하지 못했습니다. 드라이브를 교체했다면 비교 결과를 해석할 때 주의하세요.");}
            ui.small("이름 변경·이동은 추가/삭제로 표시됩니다. 할당 크기 변화는 삭제 후 확보할 공간을 뜻하지 않습니다.");
        });
        egui::ScrollArea::horizontal()
            .id_salt("comparison_controls")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        crate::ui_style::text_field(&mut self.query, 200.0)
                            .hint_text("변경된 경로 찾기"),
                    );
                    for (kind, label) in [
                        (None, "전체"),
                        (Some(ChangeKind::Added), "추가"),
                        (Some(ChangeKind::Removed), "삭제"),
                        (Some(ChangeKind::Modified), "정보 변경"),
                        (Some(ChangeKind::Review), "확인 필요"),
                    ] {
                        ui.selectable_value(&mut self.kind, kind, label);
                    }
                    ui.checkbox(&mut self.folders_only, "폴더만");
                })
            });
        let key = (self.query.clone(), self.kind, self.folders_only);
        if self.filter_key.as_ref() != Some(&key) {
            let query = self.query.to_lowercase();
            self.visible = report
                .changes
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    self.kind.is_none_or(|k| c.kind == k)
                        && (!self.folders_only || c.folder)
                        && c.path.to_string_lossy().to_lowercase().contains(&query)
                })
                .map(|(i, _)| i)
                .collect();
            self.filter_key = Some(key);
        }
        ui.small(format!(
            "변경 항목 {}개 · 폴더 크기는 하위 항목을 포함하므로 합산하지 않습니다.",
            self.visible.len()
        ));
        if self.visible.is_empty() {
            ui.weak("표시할 변경 항목이 없습니다.");
        }
        let width = ui.available_width().max(840.0);
        let path_width = (width - 600.0).max(240.0);
        egui::ScrollArea::both()
            .id_salt("comparison_list")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (w, label) in [
                        (path_width, "상대 경로"),
                        (100.0, "상태"),
                        (120.0, "기준 크기"),
                        (120.0, "새 크기"),
                        (120.0, "크기 변화"),
                        (140.0, "할당 크기 변화"),
                    ] {
                        crate::ui_style::header_cell(ui, w, label, false);
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("comparison_rows")
                    .show_rows(ui, crate::ui_style::ROW, self.visible.len(), |ui, rows| {
                        for row in rows {
                            let c = &report.changes[self.visible[row]];
                            crate::ui_style::row(ui, row, width, false, |ui| {
                                let path = if c.path.as_os_str().is_empty() {
                                    "(분석 대상 전체)".into()
                                } else {
                                    c.path.display().to_string()
                                };
                                crate::ui_style::name_cell(ui, path_width, &path, c.folder);
                                crate::ui_style::cell(ui, 100.0, c.kind.label(), false);
                                for bytes in [c.before, c.after] {
                                    crate::ui_style::cell(
                                        ui,
                                        120.0,
                                        &bytes
                                            .map(|b| crate::presentation::SizeDisplay::new(b).text)
                                            .unwrap_or_else(|| "—".into()),
                                        true,
                                    )
                                    .on_hover_text(
                                        bytes
                                            .map(|b| format!("{b} B"))
                                            .unwrap_or_else(|| "항목 없음".into()),
                                    );
                                }
                                for (w, value) in [(120.0, c.delta), (140.0, c.allocation_delta)] {
                                    crate::ui_style::cell(
                                        ui,
                                        w,
                                        &value.map(signed).unwrap_or_else(|| "확인 불가".into()),
                                        true,
                                    )
                                    .on_hover_text(
                                        value.map(|b| format!("{b:+} B")).unwrap_or_else(|| {
                                            if w==120.0 {"추가·삭제 여부의 확인이 필요해 변화량을 확정할 수 없습니다"}else{"할당 크기를 확인하지 못했거나 비교가 불확실합니다"}.into()
                                        }),
                                    );
                                }
                            })
                            .on_hover_text(report.root.join(&c.path).display().to_string());
                        }
                    });
            });
    }
}
fn signed(bytes: i128) -> String {
    format!(
        "{}{}",
        if bytes < 0 { "−" } else { "+" },
        crate::presentation::SizeDisplay::new(bytes.unsigned_abs() as u64).text
    )
}

#[cfg(test)]
#[test]
fn exporting_local_search_keeps_other_scan_originals_and_only_writes_matches() {
    let a = crate::duplicates::tests::Fixture::new();
    let b = crate::duplicates::tests::Fixture::new();
    std::fs::write(a.0.join("rows.csv"), b"selected").unwrap();
    let original = b.0.join("original.csv");
    std::fs::write(&original, b"original").unwrap();
    let a = a.snapshot();
    let mut b = b.snapshot();
    b.id = a.id + 1;
    let context = ExportContext {
        sources: vec![b, a.clone()],
        matches: Some((
            vec![a],
            vec![Hit {
                source: 0,
                item: crate::explorer::Item::File(0),
            }],
        )),
        ..Default::default()
    };
    let (sources, scope) = context.scope(ExportSelection::Matches).unwrap();
    let error = crate::export::write(&sources, &scope, &original, true, || false).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(std::fs::read(&original).unwrap(), b"original");

    let output = original.with_file_name("export.csv");
    crate::export::write(&sources, &scope, &output, false, || false).unwrap();
    let text = std::fs::read_to_string(output).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("rows.csv"));
    assert!(!text.contains("original.csv"));
}
