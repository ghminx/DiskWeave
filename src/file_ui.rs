use crate::ui_style::{
    dialog_action, dialog_card, dialog_footer, dialog_frame, dialog_heading, ACCENT, BG, MUTED,
};
use crate::{
    file_job::Controller,
    file_ops::{Action, Collision, Outcome, Request},
};
use eframe::egui;
use std::{io, path::PathBuf};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Rename,
    Copy,
    Move,
    Recycle,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Folder => "새 폴더",
            Self::Rename => "이름 변경",
            Self::Copy => "다른 폴더에 복사",
            Self::Move => "다른 폴더로 이동",
            Self::Recycle => "휴지통으로 이동",
        }
    }
}
#[derive(Clone)]
pub struct Context {
    pub paths: Vec<PathBuf>,
    pub current: Option<PathBuf>,
    pub protected: Vec<PathBuf>,
    pub writable: bool,
}
pub struct Dialog {
    pub kind: Kind,
    pub name: String,
    pub destination: String,
    transfer_choice: bool,
    permanent_delete: bool,
    context: Context,
    expected: Option<(crate::metadata::Identity, bool)>,
}
#[derive(Default)]
pub struct FileUi {
    pub copy_requested: Option<Option<Vec<PathBuf>>>,
    pub importing: bool,
    pub drop_requested: Option<(Vec<PathBuf>, PathBuf)>,
    pub dialog: Option<Dialog>,
    pub requested: Option<(Kind, Option<Vec<PathBuf>>)>,
    pub visible: bool,
    pub error: Option<String>,
    pub replace_confirmed: bool,
}
#[derive(Clone)]
pub struct DragPayload {
    pub paths: Vec<PathBuf>,
}
impl DragPayload {
    pub fn take_on_primary_drop(
        ctx: &egui::Context,
        under_pointer: bool,
    ) -> Option<std::sync::Arc<Self>> {
        if under_pointer && ctx.input(|input| input.pointer.primary_released()) {
            egui::DragAndDrop::take_payload(ctx)
        } else {
            None
        }
    }
}

pub fn drop_hint(ui: &egui::Ui, response: &egui::Response) {
    if response.dnd_hover_payload::<DragPayload>().is_some() {
        ui.painter().rect_stroke(
            response.rect,
            4.0,
            egui::Stroke::new(2.0, crate::ui_style::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
}

fn show_path(ui: &mut egui::Ui, path: &std::path::Path) {
    if let (Some(name), Some(parent)) = (path.file_name(), path.parent()) {
        ui.add(egui::Label::new(egui::RichText::new(name.to_string_lossy()).strong()).wrap());
        ui.add(
            egui::Label::new(egui::RichText::new(parent.display().to_string()).color(MUTED)).wrap(),
        );
    } else {
        ui.add(egui::Label::new(path.display().to_string()).wrap());
    }
}

fn path_preview(ui: &mut egui::Ui, path: &std::path::Path) {
    let path = path.display().to_string();
    ui.add(egui::Label::new(&path).truncate())
        .on_hover_text(path);
}

fn path_card(ui: &mut egui::Ui, label: &str, path: &std::path::Path) {
    dialog_card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.small(label);
        path_preview(ui, path);
    });
}

impl FileUi {
    pub fn route_drop(
        &mut self,
        paths: Vec<PathBuf>,
        context: Context,
    ) -> io::Result<Option<Vec<PathBuf>>> {
        if !self.importing {
            return Ok(Some(paths));
        }
        if paths.is_empty() {
            return Err(io::Error::other("가져올 항목을 선택하세요"));
        }
        let mut context = context;
        context.paths = paths;
        self.begin(Kind::Copy, context)?;
        self.dialog.as_mut().unwrap().transfer_choice = true;
        self.importing = false;
        Ok(None)
    }
    pub fn folder_drop(&mut self, destination: PathBuf, context: Context) -> io::Result<()> {
        self.begin(Kind::Copy, context)?;
        let dialog = self.dialog.as_mut().unwrap();
        dialog.destination = destination.display().to_string();
        dialog.transfer_choice = true;
        Ok(())
    }

    pub fn begin(&mut self, kind: Kind, context: Context) -> io::Result<()> {
        if !context.writable {
            return Err(io::Error::other(
                "현재 파일을 다시 분석한 뒤 변경할 수 있습니다. 저장된 결과는 조회 전용입니다",
            ));
        }
        if (kind == Kind::Rename && context.paths.len() != 1)
            || (matches!(kind, Kind::Copy | Kind::Move | Kind::Recycle) && context.paths.is_empty())
            || (kind == Kind::Folder && context.current.is_none())
        {
            return Err(io::Error::other(
                "작업할 파일·폴더와 현재 위치를 확인하세요",
            ));
        }
        let name = if kind == Kind::Rename {
            context.paths[0]
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            "새 폴더".into()
        };
        let destination = context
            .current
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        self.dialog = Some(Dialog {
            kind,
            name,
            destination,
            transfer_choice: false,
            permanent_delete: false,
            context,
            expected: None,
        });
        self.visible = false;
        self.error = None;
        self.replace_confirmed = false;
        Ok(())
    }
    pub fn begin_search_recycle(
        &mut self,
        context: Context,
        identity: crate::metadata::Identity,
        directory: bool,
    ) -> io::Result<()> {
        self.begin(Kind::Recycle, context)?;
        self.dialog.as_mut().unwrap().expected = Some((identity, directory));
        Ok(())
    }
    pub fn request(&self) -> io::Result<Request> {
        let d = self
            .dialog
            .as_ref()
            .ok_or_else(|| io::Error::other("파일 작업을 먼저 선택하세요"))?;
        let action = match d.kind {
            Kind::Folder => {
                crate::file_ops::validate_name(d.name.as_ref())?;
                Action::NewFolder {
                    parent: d.context.current.clone().unwrap(),
                    name: d.name.clone().into(),
                }
            }
            Kind::Rename => {
                crate::file_ops::validate_name(d.name.as_ref())?;
                Action::Rename {
                    name: d.name.clone().into(),
                }
            }
            Kind::Recycle => Action::Delete {
                permanent: d.permanent_delete,
            },
            Kind::Copy | Kind::Move => {
                if d.destination.trim().is_empty() {
                    return Err(io::Error::other("목적지 폴더를 지정하세요"));
                }
                if d.kind == Kind::Move {
                    Action::Move {
                        destination: d.destination.clone().into(),
                    }
                } else {
                    Action::Copy {
                        destination: d.destination.clone().into(),
                    }
                }
            }
        };
        Ok(Request {
            action,
            paths: if d.kind == Kind::Folder {
                vec![]
            } else {
                d.context.paths.clone()
            },
            protected: d.context.protected.clone(),
        })
    }
    pub fn menu(
        &mut self,
        ui: &mut egui::Ui,
        enabled: bool,
        paths: Option<Vec<PathBuf>>,
        count: usize,
        has_folder: bool,
    ) {
        crate::ui_style::menu_spacing(ui);
        if crate::ui_style::menu_action(
            ui,
            if count > 1 {
                "선택한 경로 복사"
            } else {
                "경로 복사"
            },
            count > 0,
        )
        .clicked()
        {
            self.copy_requested = Some(paths.clone());
            ui.close();
        }
        ui.separator();
        for kind in [
            Kind::Folder,
            Kind::Copy,
            Kind::Rename,
            Kind::Move,
            Kind::Recycle,
        ] {
            if kind == Kind::Folder {
                ui.small("만들기 · 복사");
            }
            if kind == Kind::Rename {
                ui.separator();
                ui.small("원본 변경");
            }
            if kind == Kind::Recycle {
                ui.separator();
            }
            let available = enabled
                && match kind {
                    Kind::Folder => has_folder,
                    Kind::Rename => count == 1,
                    Kind::Copy | Kind::Move | Kind::Recycle => count > 0,
                };
            let label = if kind == Kind::Recycle {
                "삭제…"
            } else {
                kind.label()
            };
            if crate::ui_style::menu_action(ui, label, available).clicked() {
                self.requested = Some((kind, paths.clone()));
                ui.close();
            }
        }
        ui.separator();
        if crate::ui_style::menu_action(ui, "파일 가져오기…", enabled).clicked() {
            self.importing = true;
            ui.close();
        }
    }
    pub fn blocked(&self, job: &Controller) -> bool {
        self.dialog.is_some() || self.importing || job.busy()
    }
    pub fn show(&mut self, ctx: &egui::Context, job: &mut Controller) {
        let viewport = ctx.content_rect();
        let width = (viewport.width() - 54.0).clamp(180.0, 520.0);
        let body_height = (viewport.height() - 148.0).max(64.0);
        if self.importing {
            egui::Modal::new(egui::Id::unique("file_import"))
                .frame(dialog_frame())
                .show(ctx, |ui| {
                    ui.set_width(width);
                    dialog_heading(ui, "파일 가져오기", false, false);
                    ui.add_space(8.0);
                    dialog_card().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "탐색기에서 파일·폴더를 이 창으로 끌어다 놓으세요.",
                                )
                                .strong(),
                            )
                            .wrap(),
                        );
                    });
                    dialog_footer(ui, |ui| {
                        if ui.button("취소").clicked() {
                            self.importing = false;
                        }
                    });
                });
        }
        if let Some(d) = &mut self.dialog {
            let mut submit = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::unique("file_operation_input"))
                .frame(dialog_frame())
                .show(ctx, |ui| {
                    ui.set_width(width);
                    let deleting = d.kind == Kind::Recycle;
                    let title = if deleting && d.permanent_delete {
                        "영구 삭제"
                    } else if d.transfer_choice {
                        "파일 복사·이동"
                    } else {
                        d.kind.label()
                    };
                    dialog_heading(ui, title, d.kind == Kind::Folder, deleting);
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .max_height(if deleting {
                            (body_height - 72.0).max(48.0)
                        } else {
                            body_height
                        })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            if d.transfer_choice {
                                dialog_card().inner_margin(3.0).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let half = (ui.available_width()
                                            - ui.spacing().item_spacing.x)
                                            / 2.0;
                                        for (kind, label) in
                                            [(Kind::Copy, "복사"), (Kind::Move, "이동")]
                                        {
                                            let selected = d.kind == kind;
                                            let label = egui::RichText::new(label)
                                                .strong()
                                                .color(if selected { BG } else { MUTED });
                                            let fill = if selected {
                                                ACCENT
                                            } else {
                                                egui::Color32::TRANSPARENT
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(label)
                                                        .fill(fill)
                                                        .min_size(egui::vec2(half, 30.0)),
                                                )
                                                .clicked()
                                            {
                                                d.kind = kind;
                                            }
                                        }
                                    });
                                });
                            }
                            if d.kind == Kind::Folder {
                                ui.strong("생성 위치");
                                if let Some(parent) = &d.context.current {
                                    dialog_card().show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.add(
                                            egui::Label::new(parent.display().to_string()).wrap(),
                                        );
                                    });
                                }
                            } else {
                                let label = if matches!(d.kind, Kind::Copy | Kind::Move) {
                                    "원본"
                                } else {
                                    "대상"
                                };
                                if d.context.paths.len() == 1 {
                                    ui.strong(label);
                                } else {
                                    ui.strong(format!("{label} {}개", d.context.paths.len()));
                                }
                                dialog_card().show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    egui::ScrollArea::vertical()
                                        .max_height(84.0)
                                        .id_salt("operation_sources")
                                        .show(ui, |ui| {
                                            for path in &d.context.paths {
                                                show_path(ui, path);
                                            }
                                        });
                                });
                            }
                            match d.kind {
                                Kind::Copy | Kind::Move => {
                                    ui.strong("대상 폴더");
                                    let choose = ui
                                        .horizontal(|ui| {
                                            let picker = egui::Button::new("폴더 선택…")
                                                .min_size(egui::vec2(90.0, 32.0));
                                            let width = (ui.available_width()
                                                - 96.0
                                                - ui.spacing().item_spacing.x)
                                                .max(64.0);
                                            ui.add(crate::ui_style::text_field(
                                                &mut d.destination,
                                                width,
                                            ))
                                            .on_hover_text(&d.destination);
                                            ui.add(picker).clicked()
                                        })
                                        .inner;
                                    if choose {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .set_title("목적지 폴더 선택")
                                            .pick_folder()
                                        {
                                            d.destination = path.display().to_string();
                                        }
                                    }
                                }
                                Kind::Recycle => {}
                                Kind::Rename | Kind::Folder => {
                                    ui.strong(if d.kind == Kind::Rename {
                                        "새 이름"
                                    } else {
                                        "폴더 이름"
                                    });
                                    ui.add(crate::ui_style::text_field(&mut d.name, f32::INFINITY));
                                }
                            }
                            if let Some(error) = &self.error {
                                ui.colored_label(egui::Color32::from_rgb(255, 145, 140), error);
                            }
                        });
                    if deleting {
                        ui.add_space(8.0);
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.small("폴더를 삭제하면 하위 항목도 함께 삭제됩니다.");
                            ui.checkbox(&mut d.permanent_delete, "영구 삭제");
                            if d.permanent_delete {
                                ui.colored_label(
                                    egui::Color32::LIGHT_RED,
                                    "휴지통을 거치지 않습니다. 작업을 되돌릴 수 없습니다.",
                                );
                            }
                        });
                    }
                    dialog_footer(ui, |ui| {
                        let action = match d.kind {
                            Kind::Folder => "생성 확인",
                            Kind::Rename => "이름 변경 확인",
                            Kind::Copy => "복사 확인",
                            Kind::Move => "이동 확인",
                            Kind::Recycle if d.permanent_delete => "영구 삭제 실행",
                            Kind::Recycle => "휴지통으로 이동",
                        };
                        submit = ui.add(dialog_action(action, deleting)).clicked();
                        cancel = ui.button("취소").clicked();
                    });
                });
            if cancel {
                self.dialog = None;
            }
            if submit && !cancel {
                let expected = self.dialog.as_ref().and_then(|dialog| dialog.expected);
                match self.request().and_then(|request| {
                    if matches!(request.action, Action::Delete { .. }) {
                        job.delete_confirmed(request, expected)
                    } else {
                        job.prepare(request, expected)
                    }
                }) {
                    Ok(()) => {
                        self.dialog = None;
                        self.visible = true;
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        }
        if !self.visible {
            return;
        }
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        let confirming = job.phase == crate::file_job::Phase::Confirming;
        let working = job.working();
        let deletion_status = job.permanent_delete.filter(|_| working).map(|permanent| {
            let stage = match (job.phase, permanent) {
                (crate::file_job::Phase::Running, true) => "영구 삭제 중",
                (crate::file_job::Phase::Running, false) => "휴지통으로 이동 중",
                (phase, _) => phase.label(),
            };
            (stage, permanent, job.elapsed(), job.progress())
        });
        let status_height = if working || job.report.is_some() {
            220.0
        } else {
            140.0
        };
        let mut contents = |ui: &mut egui::Ui| {
            if let Some(plan) = &job.plan {
                dialog_heading(
                    ui,
                    plan.action.label(),
                    matches!(plan.action, Action::NewFolder { .. }),
                    false,
                );
            } else if job.report.is_none() {
                if job.phase == crate::file_job::Phase::Idle {
                    ui.weak("진행 중인 작업이 없습니다.");
                } else {
                    ui.heading(job.phase.label());
                }
            }
            if let Some(error) = &job.error {
                dialog_card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(egui::Label::new(error).wrap());
                });
            }
            if working {
                let p = job.progress();
                ui.horizontal(|ui| {
                    crate::ui_style::activity_indicator(ui);
                    ui.label(format!("경과 {:.1}초", job.elapsed()));
                });
                ui.add(egui::Label::new(p.current.display().to_string()).wrap());
                if p.total > 0 {
                    ui.label(format!("선택 항목 {} / {}개", p.completed, p.total));
                }
                if p.bytes_total > 0 {
                    ui.add(
                        egui::ProgressBar::new(
                            (p.bytes_done as f64 / p.bytes_total as f64).clamp(0.0, 1.0) as f32,
                        )
                        .text(format!(
                            "현재 파일 {} / {}",
                            crate::presentation::SizeDisplay::new(p.bytes_done).text,
                            crate::presentation::SizeDisplay::new(p.bytes_total).text
                        )),
                    );
                }
            }
            if let Some(plan) = &mut job.plan {
                let compares_paths = matches!(
                    plan.action,
                    Action::Copy { .. } | Action::Move { .. } | Action::Rename { .. }
                );
                let single_change = compares_paths && plan.items.len() == 1;
                if plan.items.len() > 1 {
                    ui.strong(format!("대상 {}개", plan.items.len()));
                    if compares_paths {
                        ui.columns(2, |columns| {
                            columns[0].small("원본");
                            columns[1].small("대상 경로");
                        });
                    }
                }
                let row_height = if single_change { 146.0 } else { 84.0 };
                egui::ScrollArea::vertical()
                    .id_salt("operation_plan")
                    .max_height((viewport.height() - 220.0).clamp(84.0, 260.0))
                    .show_rows(ui, row_height, plan.items.len(), |ui, rows| {
                        for row in rows {
                            ui.vertical(|ui| {
                                ui.set_min_height(row_height);
                                let item = &plan.items[row];
                                if single_change {
                                    let destination_label = if item.existing.is_some() {
                                        "대상 경로"
                                    } else {
                                        "변경 후"
                                    };
                                    path_card(ui, "원본", &item.path);
                                    ui.add_space(8.0);
                                    path_card(ui, destination_label, &item.destination);
                                } else if compares_paths {
                                    ui.columns(2, |columns| {
                                        path_preview(&mut columns[0], &item.path);
                                        path_preview(&mut columns[1], &item.destination);
                                    });
                                } else {
                                    path_preview(ui, &item.destination);
                                }
                                if let Some(issue) = &item.issue {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(issue)
                                                .color(egui::Color32::from_rgb(255, 145, 140)),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(issue);
                                } else if let Some(existing) = &item.existing {
                                    let mut choice = item.collision;
                                    egui::ComboBox::from_id_salt(("operation_collision", row))
                                        .selected_text(match choice {
                                            Collision::Skip => "건너뛰기",
                                            Collision::KeepBoth => "다른 이름으로 보관",
                                            Collision::Replace => "파일 바꾸기",
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(
                                                &mut choice,
                                                Collision::Skip,
                                                "건너뛰기",
                                            );
                                            ui.selectable_value(
                                                &mut choice,
                                                Collision::KeepBoth,
                                                "다른 이름으로 보관",
                                            );
                                            if !existing.directory
                                                && item
                                                    .source
                                                    .as_ref()
                                                    .is_some_and(|s| !s.directory)
                                            {
                                                ui.selectable_value(
                                                    &mut choice,
                                                    Collision::Replace,
                                                    "파일 바꾸기",
                                                );
                                            }
                                        });
                                    if choice == Collision::Replace {
                                        ui.small(format!("기존 파일: {} B", existing.bytes));
                                    }
                                    if choice != item.collision {
                                        if let Err(error) = plan.resolve(row, choice) {
                                            self.error = Some(error.to_string());
                                        }
                                    }
                                }
                                ui.separator();
                            });
                        }
                    });
                let replace = plan.items.iter().any(|i| i.collision == Collision::Replace);
                if replace {
                    ui.checkbox(
                        &mut self.replace_confirmed,
                        "표시된 기존 파일을 바꾸는 데 동의합니다",
                    );
                }
                dialog_footer(ui, |ui| {
                    confirm = ui
                        .add_enabled(
                            !replace || self.replace_confirmed,
                            dialog_action(plan.action.label(), replace),
                        )
                        .clicked();
                    cancel = ui.button("취소").clicked();
                });
            }
            if let Some(report) = &job.report {
                let succeeded = report.items.iter().filter(|i| i.succeeded()).count();
                let skipped = report
                    .items
                    .iter()
                    .filter(|i| i.outcome == Outcome::Skipped)
                    .count();
                let failed = report
                    .items
                    .iter()
                    .filter(|i| matches!(i.outcome, Outcome::Failed(_)))
                    .count();
                let cancelled = report
                    .items
                    .iter()
                    .filter(|i| i.outcome == Outcome::Cancelled)
                    .count();
                let pending = report
                    .items
                    .iter()
                    .filter(|i| i.outcome == Outcome::NotProcessed)
                    .count();
                let title = if job.phase == crate::file_job::Phase::Cancelled {
                    "파일 작업 취소됨"
                } else if failed > 0 {
                    if succeeded == 0 {
                        "파일 작업 실패"
                    } else {
                        "일부 파일 작업 실패"
                    }
                } else if skipped > 0 {
                    "건너뛴 항목이 있습니다"
                } else {
                    "파일 작업 완료"
                };
                dialog_card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let title_color = if failed > 0 {
                        egui::Color32::LIGHT_RED
                    } else {
                        crate::ui_style::TEXT
                    };
                    ui.heading(egui::RichText::new(title).color(title_color));
                    if let Some(action) = &report.action {
                        ui.weak(action.label());
                    }
                    ui.label(format!(
                        "완료 {succeeded} · 건너뜀 {skipped} · 실패 {failed}"
                    ));
                    if cancelled + pending > 0 {
                        ui.label(format!("취소 {cancelled} · 미처리 {pending}"));
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("operation_results")
                    .max_height(260.0)
                    .show_rows(ui, 84.0, report.items.len(), |ui, rows| {
                        for row in rows {
                            let item = &report.items[row];
                            ui.vertical(|ui| {
                                ui.set_min_height(84.0);
                                let path = item.source.as_deref().unwrap_or(&item.destination);
                                let name = path.file_name().unwrap_or(path.as_os_str());
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(name.to_string_lossy()).strong(),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(path.display().to_string());
                                let outcome = match &item.outcome {
                                    Outcome::Completed => "완료",
                                    Outcome::Skipped => "건너뜀",
                                    Outcome::Cancelled => "취소됨",
                                    Outcome::NotProcessed => "미처리",
                                    Outcome::Failed(error) => error,
                                };
                                let detail = item.note.as_deref().unwrap_or(outcome);
                                let color = if matches!(item.outcome, Outcome::Failed(_)) {
                                    egui::Color32::LIGHT_RED
                                } else {
                                    crate::ui_style::TEXT
                                };
                                ui.add(
                                    egui::Label::new(egui::RichText::new(detail).color(color))
                                        .truncate(),
                                )
                                .on_hover_text(detail);
                                path_preview(ui, path);
                                if item.source.is_some()
                                    && !matches!(report.action, Some(Action::Delete { .. }))
                                {
                                    let target = format!("→ {}", item.destination.display());
                                    ui.add(egui::Label::new(&target).truncate())
                                        .on_hover_text(target);
                                }
                                ui.separator();
                            });
                        }
                    });
            }
        };
        if confirming {
            let modal = egui::Modal::new(egui::Id::unique("file_operation_confirm"))
                .frame(dialog_frame())
                .show(ctx, |ui| {
                    ui.set_width(width);
                    contents(ui);
                });
            cancel |= modal.should_close();
        } else {
            let cancel_from_status = egui::Window::new("파일 작업")
                .id(egui::Id::unique("file_operation_status"))
                .open(&mut open)
                .default_pos(egui::pos2(
                    (ctx.content_rect().width() - width) * 0.5,
                    (ctx.content_rect().height() - 300.0).max(20.0) * 0.5,
                ))
                .frame(dialog_frame())
                .scroll([false, !working])
                .default_width(width)
                .default_height(status_height)
                .max_width(width)
                .max_height((ctx.content_rect().height() - 70.0).max(260.0))
                .resizable(true)
                .collapsible(false)
                .show(ctx, |ui| {
                    if working {
                        if let Some((stage, permanent, elapsed, p)) = &deletion_status {
                            let measurable = p.total > 0 && (*permanent || p.total > 1);
                            ui.heading(*stage);
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if measurable {
                                    let percent = p.completed.saturating_mul(100) / p.total;
                                    let detail = if *permanent {
                                        "삭제"
                                    } else {
                                        "선택 항목 처리"
                                    };
                                    ui.label(format!(
                                        "{detail} {} / {}개 · {percent}%",
                                        p.completed, p.total
                                    ));
                                }
                                ui.small(format!("경과 {elapsed:.1}초"));
                            });
                            ui.add_space(6.0);
                            if measurable {
                                ui.add(
                                    egui::ProgressBar::new(p.completed as f32 / p.total as f32)
                                        .desired_height(6.0)
                                        .fill(ACCENT),
                                );
                            } else {
                                crate::ui_style::activity_bar(ui);
                            }
                            ui.add_space(6.0);
                            if !p.current.as_os_str().is_empty() {
                                path_preview(ui, &p.current);
                            }
                            ui.add_space(6.0);
                        } else {
                            let footer_height = ui.spacing().interact_size.y + 36.0;
                            egui::ScrollArea::vertical()
                                .max_height((ui.available_height() - footer_height).max(26.0))
                                .show(ui, contents);
                        }
                        ui.small("이미 완료한 변경은 유지됩니다.");
                        dialog_footer(ui, |ui| ui.button("남은 작업 취소").clicked())
                    } else {
                        contents(ui);
                        false
                    }
                })
                .and_then(|window| window.inner)
                .unwrap_or(false);
            cancel |= cancel_from_status;
        }
        if cancel || (!open && job.busy()) {
            job.cancel();
        } else if confirm {
            if let Err(e) = job.confirm() {
                self.error = Some(e.to_string());
            }
        }
        self.visible = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_file_operation_keeps_its_reason_visible() {
        let ctx = egui::Context::default();
        crate::ui_style::apply(&ctx);
        let mut state = FileUi {
            visible: true,
            ..Default::default()
        };
        let mut job = Controller::default();
        job.phase = crate::file_job::Phase::Finished;
        job.report = Some(crate::file_ops::Report {
            action: Some(Action::Delete { permanent: false }),
            items: vec![crate::file_ops::ItemResult {
                source: Some("C:\\fixture\\link".into()),
                destination: std::path::PathBuf::new(),
                outcome: Outcome::Failed("연결된 경로는 변경할 수 없습니다".into()),
                note: None,
            }],
            ..Default::default()
        });
        for time in [0.0, 2.0] {
            let mut frame = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 500.0),
                    )),
                    ..Default::default()
                },
                |_| state.show(&ctx, &mut job),
            );
            frame.textures_delta.clear();
            if time > 1.0 {
                let bounds = |label| {
                    frame.shapes.iter().find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            shape.clip_rect.contains_rect(rect).then_some(rect)
                        }
                        _ => None,
                    })
                };
                let summary = bounds("파일 작업 실패").unwrap();
                let name = bounds("link").unwrap();
                let reason = bounds("연결된 경로는 변경할 수 없습니다").unwrap();
                let path = bounds(r"C:\fixture\link").unwrap();
                assert!(summary.bottom() < name.top());
                assert!(name.bottom() < reason.top() && reason.bottom() < path.top());
            }
        }
        assert!(state.visible);
    }

    #[test]
    fn file_operation_dialogs_fit_a_small_viewport() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 320.0));
        for kind in [
            None,
            Some(Kind::Folder),
            Some(Kind::Rename),
            Some(Kind::Copy),
            Some(Kind::Move),
            Some(Kind::Recycle),
        ] {
            let ctx = egui::Context::default();
            crate::ui_style::apply(&ctx);
            let mut state = FileUi::default();
            let mut job = Controller::default();
            if let Some(kind) = kind {
                state
                    .begin(
                        kind,
                        Context {
                            paths: vec![PathBuf::from(format!(
                                "C:\\fixture\\{}",
                                "긴이름".repeat(70)
                            ))],
                            current: Some("C:\\fixture".into()),
                            protected: vec![],
                            writable: true,
                        },
                    )
                    .unwrap();
            } else {
                state.importing = true;
            }
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(0.0),
                ..Default::default()
            };
            ctx.run_ui(input.clone(), |_| state.show(&ctx, &mut job))
                .textures_delta
                .clear();
            input.time = Some(1.0);
            let mut output = ctx.run_ui(input, |_| state.show(&ctx, &mut job));
            output.textures_delta.clear();
            let visible = |label| {
                output.shapes.iter().any(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        let rect = text.visual_bounding_rect();
                        screen.contains_rect(rect) && shape.clip_rect.contains_rect(rect)
                    }
                    _ => false,
                })
            };
            let title = kind.map_or("파일 가져오기", Kind::label);
            assert!(visible(title), "{title}");
            assert!(visible("취소"), "{title}");
            if let Some(label) = match kind {
                None => None,
                Some(Kind::Folder) => Some("생성 확인"),
                Some(Kind::Rename) => Some("이름 변경 확인"),
                Some(Kind::Copy) => Some("복사 확인"),
                Some(Kind::Move) => Some("이동 확인"),
                Some(Kind::Recycle) => Some("영구 삭제"),
            } {
                assert!(visible(label), "{title}");
            }
        }
    }

    #[test]
    fn deletion_defaults_to_recycle_each_time_and_blocks_saved_results() {
        let root = std::env::temp_dir().join(format!(
            "diskweave-ui-confirm-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("keep"), b"keep").unwrap();
        let mut state = FileUi::default();
        let context = Context {
            paths: vec![root.join("keep")],
            current: Some(root.clone()),
            protected: vec![root.clone()],
            writable: true,
        };
        state.begin(Kind::Recycle, context.clone()).unwrap();
        assert!(matches!(
            state.request().unwrap().action,
            Action::Delete { permanent: false }
        ));
        state.dialog.as_mut().unwrap().permanent_delete = true;
        assert!(matches!(
            state.request().unwrap().action,
            Action::Delete { permanent: true }
        ));
        state.begin(Kind::Recycle, context.clone()).unwrap();
        assert!(matches!(
            state.request().unwrap().action,
            Action::Delete { permanent: false }
        ));
        let mut saved = context;
        saved.writable = false;
        assert!(state.begin(Kind::Recycle, saved).is_err());
        assert_eq!(std::fs::read(root.join("keep")).unwrap(), b"keep");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn external_and_internal_drops_choose_management_only_after_explicit_import_or_folder_drop() {
        let context = Context {
            paths: vec![],
            current: Some("C:\\fixture".into()),
            protected: vec!["C:\\fixture".into()],
            writable: true,
        };
        let paths = vec![
            PathBuf::from("C:\\other\\a.bin"),
            PathBuf::from("C:\\other\\b.bin"),
        ];
        let mut ui = FileUi::default();
        assert_eq!(
            ui.route_drop(paths.clone(), context.clone()).unwrap(),
            Some(paths.clone())
        );
        assert!(ui.dialog.is_none());
        ui.importing = true;
        assert!(ui
            .route_drop(paths.clone(), context.clone())
            .unwrap()
            .is_none());
        assert_eq!(ui.request().unwrap().paths, paths);
        ui.dialog.as_mut().unwrap().kind = Kind::Move;
        assert!(matches!(ui.request().unwrap().action, Action::Move { .. }));
        let mut ui = FileUi::default();
        ui.folder_drop(
            "C:\\fixture\\to".into(),
            Context {
                paths: paths.clone(),
                ..context.clone()
            },
        )
        .unwrap();
        assert_eq!(ui.dialog.as_ref().unwrap().destination, "C:\\fixture\\to");
        assert_eq!(ui.request().unwrap().paths, paths);
        let mut readonly = context;
        readonly.writable = false;
        let mut ui = FileUi {
            importing: true,
            ..Default::default()
        };
        assert!(ui.route_drop(vec!["C:\\file".into()], readonly).is_err());
        assert!(ui.dialog.is_none());
    }
    #[test]
    fn management_dialog_keeps_selection_and_blocks_saved_or_invalid_contexts() {
        let context = Context {
            paths: vec!["C:\\fixture\\a.bin".into()],
            current: Some("C:\\fixture".into()),
            protected: vec!["C:\\fixture".into()],
            writable: true,
        };
        let mut ui = FileUi::default();
        ui.begin(Kind::Rename, context.clone()).unwrap();
        assert_eq!(ui.dialog.as_ref().unwrap().name, "a.bin");
        let request = ui.request().unwrap();
        assert_eq!(request.paths, context.paths);
        ui.begin(Kind::Copy, context.clone()).unwrap();
        assert!(matches!(
            ui.request().unwrap().action,
            crate::file_ops::Action::Copy { .. }
        ));
        let mut saved = context.clone();
        saved.writable = false;
        assert!(FileUi::default().begin(Kind::Rename, saved).is_err());
        let mut multiple = context;
        multiple.paths.push("C:\\fixture\\b.bin".into());
        assert!(FileUi::default().begin(Kind::Rename, multiple).is_err());
    }
}
