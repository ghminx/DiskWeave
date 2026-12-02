"use strict";

const $ = (selector) => document.querySelector(selector);
const slash = String.fromCharCode(92);
const path = (...parts) => parts.join(slash);
const home = path("D:", "Workspace");
const folders = [
  { name: "Projects", size: 42160, files: 31804, dirs: 6248, color: "#1a5880" },
  { name: "Media", size: 27820, files: 15438, dirs: 1015, color: "#17666d" },
  { name: "Reports", size: 16180, files: 2068, dirs: 189, color: "#565387" },
  { name: "Archive", size: 9420, files: 8940, dirs: 502, color: "#795a37" },
];
const sample = [
  ...folders.map((folder) => ({ ...folder, folder: true, parent: home, date: "2026-11-25" })),
  { name: "보고서.pdf", parent: path(home, "Reports"), size: 12.4, date: "2026-11-28" },
  { name: "발표 자료.pptx", parent: path(home, "Reports"), size: 42.3, date: "2026-11-27" },
  { name: "실험 결과.csv", parent: path(home, "Reports"), size: 4.8, date: "2026-11-26" },
  { name: "검토 메모.txt", parent: path(home, "Reports"), size: .02, date: "2026-11-24" },
  { name: "프로젝트 A", parent: path(home, "Projects"), folder: true, size: 19800, date: "2026-11-28", files: 7163, dirs: 632 },
  { name: "디자인 시안.psd", parent: path(home, "Projects"), size: 820, date: "2026-11-28" },
  { name: "소개 영상.mp4", parent: path(home, "Media"), size: 8600, date: "2026-11-25" },
  { name: "제품 이미지.png", parent: path(home, "Media"), size: 38, date: "2026-11-23" },
  { name: "2026-10 백업.zip", parent: path(home, "Archive"), size: 6600, date: "2026-10-31" },
  { name: "보고서-사본.pdf", parent: path(home, "Archive"), size: 12.4, date: "2026-11-13" },
  { name: "회의 보고서.pdf", parent: path("D:", "Downloads"), size: 7.2, date: "2026-11-29" },
  { name: "지난달 보고서.pdf", parent: path("E:", "Backups"), size: 9.1, date: "2026-10-31" },
];
const scenes = [
  ["start", "첫 시작 화면", "disk", "앱을 처음 열면 스캔 대상만 설정할 수 있습니다.", "폴더를 선택하거나 경로를 입력한 뒤 스캔을 시작해 보세요."],
  ["explorer", "폴더·파일 탐색", "folder", "폴더 트리에서 위치를 바꾸고 파일 목록과 공간 지도를 함께 살펴봅니다.", "폴더를 더블클릭하거나 공간 지도에서 타일을 선택해 보세요."],
  ["scan", "스캔 시작과 진행", "scan", "상단 막대와 파일·폴더 수로 진행 상황을 확인합니다.", "스캔은 상단 버튼으로 취소할 수 있습니다."],
  ["search", "파일 검색", "search", "파일 목록 위 검색창에서 검색 범위를 선택합니다.", "Ctrl+F로 검색창에 이동합니다. 다른 폴더나 내 PC 전체는 검색을 눌러 시작합니다."],
  ["analytics", "용량 분석·중복 검사", "chart", "같은 분석 결과를 대용량 파일, 확장자, 중복 그룹 관점으로 살펴봅니다.", "대용량 파일, 확장자, 중복 파일 탭을 전환해 보세요."],
  ["menu", "선택 항목과 작업 메뉴", "menu", "열기·복사·원본 변경을 작업 메뉴에서 선택합니다.", "목록 행을 우클릭하거나 ‘선택 항목 작업’을 눌러 보세요."],
  ["transfer", "파일 복사·이동", "copy", "원본과 대상 폴더를 확인하고, 실행 전에 작업 내용을 검토합니다.", "복사와 이동을 바꿔 보고, 대상 폴더를 선택한 뒤 확인해 보세요."],
  ["rename", "이름 변경", "rename", "파일명만 입력하면 기존 확장자를 유지합니다.", "‘회의 메모’, ‘검토 메모.pdf’, ‘보고서.pdf’를 입력해 각각 확인해 보세요."],
  ["recycle", "휴지통으로 이동", "trash", "대상 파일을 확인한 뒤 실행하며, 시연 목록에 결과가 반영됩니다.", "대상을 확인하고 ‘휴지통으로 이동’을 눌러 보세요."],
  ["results", "결과 저장·비교", "save", "스냅샷을 저장·비교하거나 파일 목록을 CSV로 내보냅니다.", "결과 메뉴에서 스냅샷 비교 또는 CSV 내보내기를 눌러 보세요."],
  ["settings", "설정", "settings", "왼쪽 메뉴에서 자동 갱신, 스캔, 검색, 화면 표시를 설정합니다.", "검색 메뉴에서 다른 앱에서도 검색 열기를 켜고 적용한 뒤, 닫고 Ctrl+Alt+Space를 눌러 보세요."],
];

const icons = {
  folder: '<path d="M3 7V5h6l2 2h10v12H3z"/>',
  file: '<path d="M6 3h8l4 4v14H6zM14 3v5h4M9 12h6m-6 4h6"/>',
  search: '<circle cx="10" cy="10" r="5.5"/><path d="m14 14 5 5"/>',
  scan: '<path d="M8 3H3v5m13-5h5v5m0 8v5h-5M3 16v5h5M3 12h18"/>',
  chart: '<path d="M4 20V4m0 16h16M8 16v-5m5 5V7m5 9v-8"/>',
  menu: '<path d="M5 6h14M5 12h14M5 18h14"/>',
  copy: '<rect x="8" y="7" width="12" height="14" rx="2"/><path d="M16 7V3H4v14h4"/>',
  trash: '<path d="M4 6h16M9 6V3h6v3M6 6l1 14h10l1-14M10 10v6m4-6v6"/>',
  save: '<path d="M4 4h13l3 3v13H4zM8 4v6h8V4M8 20v-6h8v6"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="m10 3-1 3-3 1-3 3 2 2-1 4 3 3 3-1 2 3 4-1 1-3 3-1 1-4-3-2 1-3-3-3-3 1z"/>',
  clock: '<circle cx="12" cy="12" r="8"/><path d="M12 7v5l3 2"/>',
  disk: '<ellipse cx="12" cy="6" rx="8" ry="3"/><path d="M4 6v12c0 4 16 4 16 0V6M4 12c0 4 16 4 16 0"/>',
  map: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M12 3v18m0-11h9M3 15h9"/>',
  split: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/>',
  tab: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18"/>',
  arrow: '<path d="M3 12h17m-6-6 6 6-6 6"/>',
  rename: '<path d="m4 17 12-12 3 3L7 20H4z"/>',
};
const icon = (name) => '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">' + icons[name] + '</svg>';
const escape = (value) => String(value).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const number = (value) => (value || 0).toLocaleString("ko-KR");
const size = (value) => value >= 1024 ? (value / 1024).toFixed(1) + " GiB" : value < .1 && value > 0 ? (value * 1024).toFixed(1) + " KiB" : value.toFixed(1) + " MiB";
const key = (row) => path(row.parent, row.name);
const namePart = (value) => value.split(slash).pop();
const inTree = (position, root) => position === root || position.startsWith(root.endsWith(slash) ? root : root + slash);
const summary = (root) => {
  const known = root === home ? folders : folders.filter((folder) => path(home, folder.name) === root);
  if (known.length) return known.reduce((totals, row) => ({
    size: totals.size + row.size, files: totals.files + row.files, dirs: totals.dirs + row.dirs,
  }), { size: 0, files: 0, dirs: 0 });
  const rows = data.filter((row) => inTree(row.parent, root));
  return { size: rows.reduce((bytes, row) => bytes + (row.folder ? 0 : row.size), 0), files: rows.filter((row) => !row.folder).length, dirs: rows.filter((row) => row.folder).length };
};
const preferences = { refresh: true, admin: false, workers: "자동", global: false, shortcut: "Ctrl+Alt+Space", background: false, map: true };
const searchScopes = [["folder", "현재 폴더 안에서"], ["root", "현재 스캔 위치 전체"], ["all", "스캔한 위치 모두"], ["elsewhere", "다른 폴더 지정"], ["pc", "내 PC 전체"]];
let data, state, draft, quick, timer, searchTimer, toastTimer, pending, snapshots;

function initialize() {
  data = sample.map((row) => ({ ...row }));
  clearInterval(searchTimer);
  state = { folder: home, root: home, scanPath: home, selected: "", tab: "files", query: "", scope: "folder", searchFolder: "", searchKind: "all", searchMode: "name", directSearch: null, previousSearch: null, history: [home], index: 0, largeFirst: true, folders: [home], split: "", settings: { ...preferences }, map: true, duplicate: false, scanned: true, elapsed: "7.18초", drive: "D:" };
  snapshots = [
    snapshot("2026-11-23 · Workspace", home, data.filter((row) => row.name !== "보고서.pdf")),
    snapshot("2026-11-29 · Workspace", home, data),
  ];
}

const scene = () => scenes.find((item) => item[0] === location.hash.slice(1)) || scenes[0];
function stepScene(direction) {
  const next = scenes[scenes.indexOf(scene()) + direction];
  if (next) location.hash = next[0];
}
const button = (label, action, variant = "", extra = "") => '<button type="button" class="' + variant + '" data-action="' + action + '" ' + extra + '>' + label + '</button>';
const menuButton = (label, action, mark, risk = false) => button(icon(mark) + escape(label), action, risk ? "risk" : "");
const option = (value, label, selected) => '<option value="' + value + '"' + (value === selected ? " selected" : "") + ">" + label + "</option>";
const item = () => data.find((row) => key(row) === state.selected);
function selectDemoFile() {
  const file = data.find((row) => row.name === "보고서.pdf") || data.find((row) => !row.folder && row.parent.startsWith(home));
  if (file) {
    navigate(file.parent);
    state.selected = key(file);
  }
  return file;
}
function navigate(position, remember = true) {
  if (state.previousSearch) closeDirectSearch();
  if (position !== state.folder && remember) {
    state.history.splice(state.index + 1);
    state.history.push(position);
    state.index = state.history.length - 1;
  }
  state.folder = position;
  state.selected = "";
  state.query = "";
  state.tab = "files";
  resetDirectSearch();
}

function status(message) {
  clearTimeout(toastTimer);
  const toast = $("#toast");
  toast.textContent = message;
  toast.hidden = false;
  toastTimer = setTimeout(() => { toast.hidden = true; }, 2800);
}
function closeDialog() {
  clearInterval(timer);
  $("#dialog").close();
  pending = null;
  quick = null;
}
function showDialog(title, mark, body, footer, options = {}) {
  const dialog = $("#dialog");
  dialog.className = options.wide ? "wide" : "";
  dialog.innerHTML = '<header class="dialog-head"><span class="dialog-badge' + (options.risk ? ' risk' : '') + '">' + icon(mark) + '</span><h2 id="dialog-title">' + escape(title) + '</h2>' + button("×", "close", "close", 'aria-label="닫기"') + '</header><div class="dialog-body">' + body + '</div><footer class="dialog-footer">' + footer + "</footer>";
  if (!dialog.open) dialog.showModal();
}
const input = (id, value, label, placeholder = "") => '<input id="' + id + '" value="' + escape(value) + '" aria-label="' + label + '" placeholder="' + placeholder + '">';
const card = (title, subtitle) => '<div class="path-card"><strong>' + escape(title) + '</strong>' + (subtitle ? '<small>' + escape(subtitle) + '</small>' : '') + '</div>';

const usesDirectSearch = () => ["elsewhere", "pc"].includes(state.scope);
const hasSearchResultsTab = () => !usesDirectSearch() && Boolean(state.query.trim());

function resetDirectSearch() {
  clearInterval(searchTimer);
  state.directSearch = null;
}

function matchingRows(text, scope, kind = "all", mode = "name", folder = state.searchFolder) {
  const query = text.trim().toLowerCase();
  if (!query) return [];
  const target = folder.toLowerCase();
  return data.filter((row) => {
    const inScope = scope === "pc" ||
      (scope === "folder" ? inTree(row.parent, state.folder) :
        scope === "elsewhere" ? inTree(row.parent.toLowerCase(), target) :
        inTree(row.parent, state.root) || (scope === "all" && inTree(row.parent, path("E:", "Backups"))));
    const kindMatches = kind === "all" || (kind === "folders" ? Boolean(row.folder) : !row.folder);
    return inScope && kindMatches && (mode === "path" ? key(row) : row.name).toLowerCase().includes(query);
  });
}

function filteredRows() {
  if (usesDirectSearch()) return state.directSearch?.rows || [];
  const rows = hasSearchResultsTab() ? matchingRows(state.query, state.scope, "all", state.query.includes(slash) ? "path" : "name") : folderRows();
  return rows.sort((a, b) => (state.largeFirst ? b.size - a.size : a.size - b.size));
}
const folderRows = () => data.filter((row) => row.parent === state.folder);
function rowsMarkup(rows, matches = false) {
  if (!rows.length) return '<p class="empty">' + (matches ? "검색 결과가 없습니다." : "이 폴더에 표시할 항목이 없습니다.") + '</p>';
  const total = Math.max(1, rows.reduce((sum, row) => sum + row.size, 0));
  return '<div class="list-scroll"><table><thead><tr><th>이름</th><th class="numeric">' +
    button("크기 " + (state.largeFirst ? "↓" : "↑"), "sort", "column-sort") +
    '</th><th class="numeric">비중</th><th>수정 날짜</th><th>' + (matches ? '전체 경로' : '파일 수') +
    '</th></tr></thead><tbody>' + rows.map((row) =>
      '<tr tabindex="0" aria-label="' + escape(row.name) + '" data-row="' + escape(key(row)) + '" class="' + (key(row) === state.selected ? "selected" : "") +
      '"><td><span class="file-name">' + icon(row.folder ? "folder" : "file") + '<span class="file-label">' + escape(row.name) +
      '</span></span></td><td class="numeric">' + size(row.size) + '</td><td class="numeric"><span class="ratio" title="' +
      (row.size / total * 100).toFixed(0) + '%"><i style="width:' + row.size / total * 100 + '%"></i></span></td><td>' +
      row.date + '</td><td>' + (matches ? escape(key(row)) : row.folder ? number(row.files) : "—") + '</td></tr>').join("") + '</tbody></table></div>';
}
function analyticsMarkup() {
  if (usesDirectSearch()) {
    const rows = filteredRows();
    if (!rows.length) return state.directSearch?.phase === "done" ? rowsMarkup(rows, true) : "";
    return '<div class="list-scroll"><table><thead><tr><th>이름</th><th>종류</th><th>전체 경로</th></tr></thead><tbody>' + rows.map((row) =>
      '<tr tabindex="0" aria-label="' + escape(row.name) + '" data-row="' + escape(key(row)) + '"' + (state.selected === key(row) ? ' class="selected"' : '') + '><td><span class="file-name">' +
      icon(row.folder ? "folder" : "file") + '<span class="file-label">' + escape(row.name) + '</span></span></td><td>' + (row.folder ? '폴더' : '파일') + '</td><td>' + escape(key(row)) + '</td></tr>').join("") + '</tbody></table></div>';
  }
  if (state.tab === "largest") {
    const top = data.filter((row) => !row.folder && inTree(row.parent, state.root))
      .sort((a, b) => b.size - a.size).slice(0, 6);
    if (!state.largeFirst) top.sort((a, b) => a.size - b.size);
    return rowsMarkup(top);
  }
  if (state.tab === "extensions") return '<div class="analytics">' + [[".mp4", 53, "8.4 GiB"], [".zip", 40, "6.4 GiB"], [".psd", 5, "820 MiB"], [".pdf", 2, "24.8 MiB"]].map(([type, percent, bytes]) =>
    '<div class="extension-row"><strong>' + type + '</strong><span class="ratio"><i style="width:' + percent + '%"></i></span><span>' + bytes + '</span></div>').join("") + '</div>';
  if (state.tab === "duplicates") return '<div class="analytics">' + (state.duplicate ?
    '<details open class="group"><summary>동일 내용 2개 · 12.4 MiB</summary><p class="notice">보고서.pdf · 보고서-사본.pdf</p>' + button("분석에서 보기", "duplicate-open") + '</details>' :
    '<p class="notice">현재 분석 위치에서 파일 크기와 내용을 비교합니다.</p>' + button("중복 검사 시작", "duplicate-start", "primary")) + '</div>';
  return state.tab === "matches" ? rowsMarkup(filteredRows(), true) : rowsMarkup(folderRows().sort((a, b) => state.largeFirst ? b.size - a.size : a.size - b.size));
}
function detailMarkup() {
  const row = item();
  const folder = summary(state.folder);
  const properties = row ? [["크기", size(row.size)], ["수정 날짜", row.date], ["종류", row.folder ? "폴더" : "파일"]] :
    [["크기", size(folder.size)], ["파일", number(folder.files)], ["하위 폴더", number(folder.dirs)]];
  return '<div class="pane-title">' + (row ? "선택 항목" : "현재 폴더") + '</div><div class="detail-body"><div class="detail-card">' +
    icon(!row || row.folder ? "folder" : "file") + '<strong>' + escape(row ? row.name : namePart(state.folder)) + '</strong><small>' +
    escape(row ? row.parent : state.folder) + '</small></div><dl class="properties">' +
    properties.map(([label, value]) => '<div><dt>' + label + '</dt><dd>' + value + '</dd></div>').join("") + '</dl></div>';
}
function splitMarkup() {
  if (!state.split) return "";
  const right = data.filter((row) => row.parent === state.split);
  return '<aside class="split-pane"><div class="split-info">' + icon("split") + '<span title="' + escape(state.split) + '">오른쪽 · ' +
    escape(namePart(state.split)) + '</span>' + button("전환", "switch-split") + button("×", "close-split", "", 'aria-label="오른쪽 닫기"') +
    '</div>' + (right.length ? '<ul>' + right.map((row) => '<li>' + icon(row.folder ? "folder" : "file") + '<span>' + escape(row.name) + '</span></li>').join("") +
    '</ul>' : '<p class="empty">비어 있는 폴더</p>') + '</aside>';
}

function analysisTabs() {
  const tabs = [["files", "폴더·파일"], ["matches", "검색 결과"], ["largest", "대용량 파일"], ["extensions", "확장자"], ["duplicates", "중복 파일"]];
  return tabs.filter(([tab]) => tab !== "matches" || hasSearchResultsTab()).map(([tab, label]) =>
    button(label, "tab", !usesDirectSearch() && state.tab === tab ? "active" : "", 'data-tab="' + tab + '" aria-pressed="' + (!usesDirectSearch() && state.tab === tab) + '"')).join("");
}

function searchControls() {
  const direct = usesDirectSearch();
  return '<div class="searchbar"><label class="search-field">' + icon("search") + input("file-search", state.query, "파일·폴더 검색", direct ? "파일·폴더 검색" : "파일·폴더 이름 검색") + '</label>' +
    '<select id="scope" aria-label="검색 범위">' + searchScopes.map(([scope, label]) => option(scope, label, state.scope)).join("") + '</select></div>' +
    (state.scope === "elsewhere" ? '<div class="scope-path">' + input("search-folder", state.searchFolder, "검색할 폴더", "검색할 폴더 경로") + button("폴더 선택", "search-pick") + '</div>' : "") +
    (direct ? '<div class="search-options">' + [["all", "모두"], ["files", "파일"], ["folders", "폴더"]].map(([kind, label]) =>
      button(label, "search-kind", kind === state.searchKind ? "active" : "", 'data-kind="' + kind + '" aria-pressed="' + (kind === state.searchKind) + '"')).join("") +
      '<select id="search-mode" aria-label="검색 기준">' + option("name", "이름", state.searchMode) + option("path", "전체 경로", state.searchMode) + '</select></div>' +
      '<div class="search-options">' + button("검색", "search-start", "primary", 'id="direct-submit"') + button("검색 닫기", "search-close") + '</div>' : "") +
    '<div class="search-feedback"><span id="search-message" role="status"></span><span id="search-time"></span>' +
    button("중지", "search-stop", "", 'id="search-stop" hidden') + '</div>';
}

function refreshSearchStatus() {
  const label = $("#search-message");
  if (!label) return;
  const text = state.query.trim();
  const search = state.directSearch;
  let message = "";
  if (usesDirectSearch()) {
    message = directSearchMessage(search, state.scope);
    $("#direct-submit").disabled = !text || search?.phase === "running";
  } else if (hasSearchResultsTab()) {
    message = "검색 완료 · " + filteredRows().length + "건";
  } else if (state.settings.refresh) {
    message = "목록 자동 갱신";
  }
  if (label.textContent !== message) label.textContent = message;
  label.classList.toggle("live", message === "목록 자동 갱신");
  $("#search-time").textContent = search?.elapsed ? "경과 " + (search.elapsed / 1000).toFixed(1) + "초" : "";
  $("#search-stop").hidden = search?.phase !== "running";
  label.parentElement.hidden = !message;
}

function directSearchMessage(search, scope) {
  const count = search?.rows?.length || 0;
  if (search?.error) return search.error;
  if (search?.phase === "running") return "검색 중 · " + count + "건 발견";
  if (search?.phase === "stopped") return "검색 중지됨 · " + count + "건";
  if (search?.phase === "done") return "검색 완료 · " + count + "건";
  return scope === "pc" ? "검색 시 로컬 고정 드라이브 탐색" : "검색을 누르면 폴더 탐색 시작";
}

function refreshSearch() {
  $(".panel-tabs").innerHTML = analysisTabs();
  refreshRows();
  refreshSearchStatus();
}

function startSearch() {
  if (!usesDirectSearch() || !state.query.trim() || state.directSearch?.phase === "running") return;
  if (state.scope === "elsewhere" && !/^[a-z]:\\/i.test(state.searchFolder)) {
    state.directSearch = { error: "검색할 폴더를 지정하세요.", rows: [] };
    refreshSearchStatus();
    $("#search-folder").focus();
    return;
  }
  state.selected = "";
  state.directSearch = { phase: "running", rows: [], elapsed: 0 };
  const matches = matchingRows(state.query, state.scope, state.searchKind, state.searchMode);
  searchTimer = runDemoSearch(matches, state.directSearch, () => { refreshRows(); refreshSearchStatus(); });
  refreshSearch();
}

function runDemoSearch(matches, search, update) {
  const started = performance.now();
  matches.sort((a, b) => a.name.localeCompare(b.name, "ko"));
  const interval = setInterval(() => {
    search.elapsed = performance.now() - started;
    search.rows = matches.slice(0, Math.floor(matches.length * Math.min(1, search.elapsed / 720)));
    if (search.elapsed >= 720) {
      search.phase = "done";
      clearInterval(interval);
    }
    update();
  }, 120);
  return interval;
}

function closeDirectSearch() {
  resetDirectSearch();
  Object.assign(state, state.previousSearch);
  state.previousSearch = null;
  state.selected = "";
}

function renderApp() {
  const logo = '<img src="../assets/brand/diskweave-icon.png" alt=""><span>Disk<span class="brand-blue">Weave</span></span>';
  const totals = summary(state.root);
  const rootFolders = data.filter((row) => row.folder && row.parent === state.root);
  const stats = [["disk", "분석 완료", size(totals.size)], ["file", "파일", number(totals.files) + "개"], ["folder", "폴더", number(totals.dirs) + "개"], ["clock", "소요 시간", state.elapsed]];
  $("#app").innerHTML = '<div class="app-title"><div class="app-brand">' + logo + '</div><div class="toolbar">' +
    button(icon("settings"), "settings", "", 'aria-label="설정" title="설정"') + '</div></div>' +
    '<div class="scanbar"><label for="scan-path">스캔 대상</label><div class="drive-holder">' + button(state.drive + " ⌄", "drive") +
    '</div>' + input("scan-path", state.scanPath, "스캔 대상") + button("폴더 선택", "pick") + button("스캔 시작", "scan-confirm", "primary") + '</div>' +
    '<div class="stats">' + stats.map(([mark, label, value]) => '<div class="stat"><div class="stat-icon">' + icon(mark) + '</div><div><span>' + label + '</span><strong>' + value + '</strong></div></div>').join("") + '</div>' +
    '<div class="workspace"><aside class="tree"><div class="pane-title">폴더 탐색</div><div class="tree-items">' +
    button(icon("folder") + '<span class="folder-name">' + escape(namePart(state.root) || state.root) + '</span>', "folder", "tree-row" + (state.folder === state.root ? " selected" : ""), 'data-folder="' + escape(state.root) + '"') +
    rootFolders.map((folder) => button(icon("folder") + '<span class="folder-name">' + escape(folder.name) + '</span><span class="folder-size">' + size(folder.size) + '</span>', "folder", "tree-row child" + (state.folder === key(folder) ? " selected" : ""), 'data-folder="' + escape(key(folder)) + '"')).join("") +
    '</div></aside><section class="list-pane" aria-label="폴더와 파일 목록">' +
    (state.folders.length > 1 ? '<div class="folder-tabs">' + state.folders.map((position) => button(escape(namePart(position)), "folder", state.folder === position ? "active" : "", 'data-folder="' + escape(position) + '"')).join("") + button("탭 닫기", "close-tab") + '</div>' : "") +
    '<div class="pathbar">' + button("←", "back", "", 'aria-label="뒤로"' + (state.index === 0 ? " disabled" : "")) +
    button("→", "forward", "", 'aria-label="앞으로"' + (state.index >= state.history.length - 1 ? " disabled" : "")) +
    button("↑", "up", "", 'aria-label="상위 폴더"' + (state.folder === state.root ? " disabled" : "")) +
    '<span class="path" title="' + escape(state.folder) + '">' + escape(state.folder) + '</span></div>' +
    '<div class="panel-tabs" aria-label="분석 화면">' + analysisTabs() + '</div>' + searchControls() +
    '<div class="list-grid' + (state.split ? ' has-split' : '') + '"><div id="rows">' + analyticsMarkup() + '</div>' + splitMarkup() + '</div><div class="list-status"><span id="row-status"></span>' + button("선택 항목 작업 ⌄", "menu") + '</div></section>' +
    '<aside class="detail" id="detail">' + detailMarkup() + '</aside></div>' +
    '<section class="map"><div class="map-head">' + icon("map") + '<strong>공간 지도</strong>' + button(state.map ? "접기 ↑" : "펼치기 ↓", "map") +
    '</div>' + (state.map ? '<div class="map-tiles">' + (rootFolders.length ? rootFolders.map((folder) =>
      button('<strong>' + escape(folder.name) + '</strong><small>' + size(folder.size) + '</small>', "folder", "tile", 'data-folder="' + escape(key(folder)) + '" style="--tile:' + (folder.color || "#1a5880") + '"')).join("") :
      '<p class="empty">표시할 하위 폴더가 없습니다.</p>') + '</div>' : "") + '</section>';
  if (state.progress || !state.scanned) {
    $(".stats").hidden = true;
    if (state.progress) {
      $(".toolbar").querySelectorAll("button").forEach((control) => { control.disabled = true; });
      $(".scanbar").querySelectorAll("button,input").forEach((control) => { control.disabled = true; });
      $(".scanbar").lastElementChild.outerHTML = button("스캔 취소", "scan-stop", "primary");
      $(".stats").insertAdjacentHTML("afterend", '<div class="scan-progress" role="status"><div class="scan-track" aria-hidden="true"><i></i></div><div class="scan-counts"><strong>스캔 중</strong><span id="scan-bytes"></span><span id="scan-files"></span><span id="scan-folders"></span><span id="scan-time"></span></div></div>');
    }
    $(".tree-items").innerHTML = state.progress ? '<div class="tree-row selected">' + icon("folder") + escape(state.scanPath) + '</div><div id="scan-tree"></div>' : '<p class="empty">등록된 분석 위치가 없습니다.</p>';
    $(".list-pane").innerHTML = state.progress ? '<div class="scan-preview"><strong>폴더를 찾고 있습니다</strong><p>스캔이 끝나면 크기순으로 정렬합니다.</p></div><div id="scan-found"></div>' : '<div class="first-empty"><span class="stat-icon">' + icon("scan") + '</span><strong>분석 결과가 없습니다</strong><p>상단에서 드라이브나 폴더를 선택하세요.</p></div>';
    $("#detail").innerHTML = state.progress ? '<div class="pane-title">스캔 미리보기</div><div class="detail-body">' + card(state.scanPath, "진행 중인 폴더") + '</div>' : '<div class="pane-title">현재 폴더</div>';
    $(".map").innerHTML = '<div class="map-head">' + icon("map") + '<strong>공간 지도</strong><span class="muted">스캔이 끝나면 표시됩니다.</span></div>';
  } else {
    updateStatus();
    refreshSearchStatus();
  }
}
function updateStatus() {
  const rows = $("#rows");
  $("#row-status").textContent = number(rows.querySelectorAll("tbody tr").length) + "개 항목" + (item() ? " · 1개 선택" : "");
  $("#detail").innerHTML = detailMarkup();
}
function refreshRows() {
  $("#rows").innerHTML = analyticsMarkup();
  updateStatus();
}
function selectRow(row) {
  state.selected = row.dataset.row;
  $("#rows").querySelectorAll("[data-row]").forEach((entry) => entry.classList.toggle("selected", entry === row));
  updateStatus();
}
function renderScene() {
  const current = scene();
  const i = scenes.indexOf(current);
  $("#scenes").innerHTML = scenes.map(([id, title, mark]) => '<a href="#' + id + '" class="scene-link"' + (id === current[0] ? ' aria-current="page"' : '') + '>' + icon(mark) + escape(title) + '</a>').join("");
  $("#scene-title").textContent = current[1];
  $("#scene-description").textContent = current[3];
  $("#scene-guide").textContent = current[4];
  $("#page-number").textContent = (i + 1) + " / " + scenes.length;
  $("#previous").disabled = i === 0;
  $("#next").disabled = i === scenes.length - 1;
  closeDialog();
  state.progress = false;
  state.scanned = !["start", "scan"].includes(current[0]);
  state.root = home;
  state.folders = [home];
  state.split = "";
  closeMenu();
  state.history = [home];
  state.index = 0;
  navigate(home, false);
  state.scope = "folder";
  if (["search", "menu", "transfer", "recycle"].includes(current[0])) selectDemoFile();
  if (current[0] === "rename") {
    navigate(path(home, "Reports"));
    const memo = data.find((row) => !row.folder && row.parent === state.folder && row.name === "검토 메모.txt")
      || data.find((row) => !row.folder && row.parent === state.folder);
    if (memo) state.selected = key(memo);
  }
  if (current[0] === "search") {
    state.query = "보고서";
    state.tab = "matches";
  }
  if (current[0] === "analytics") state.tab = "largest";
  renderApp();
  if (current[0] === "scan") scanRun();
  if (current[0] === "menu") showMenu("row", $('[data-action="menu"]'));
  if (current[0] === "transfer") transfer("copy");
  if (current[0] === "rename") changeName(false);
  if (current[0] === "recycle") recycle();
  if (current[0] === "settings") openSettings();
  if (current[0] === "results") results();
}

function closeMenu() { $(".popover")?.remove(); }
function showMenu(kind, anchor, coordinates) {
  closeMenu();
  const menu = document.createElement("div");
  menu.className = "popover";
  menu.setAttribute("aria-label", kind === "drive" ? "스캔 대상 메뉴" : "선택 항목 작업 메뉴");
  const group = (title) => '<div class="menu-heading">' + title + '</div>';
  const searchActions = item() && (usesDirectSearch() || state.tab === "matches") ? menuButton("용량 분석으로 이동", "search-analysis", "chart") : "";
  menu.innerHTML = kind === "drive" ? group("드라이브 선택") +
    menuButton("C: · 시스템", "drive-c", "disk") + menuButton("D: · 작업 공간", "drive-d", "disk") +
    group("분석·결과") + menuButton("분석 위치 관리", "locations", "folder") + menuButton("결과 저장·비교", "results", "save") :
    searchActions + menuButton("새 탭에서 열기", "new-tab", "tab") + menuButton("오른쪽에 열기", "split", "split") +
    menuButton("탐색기에서 열기", "open", "folder") + menuButton("경로 복사", "copy-path", "copy") +
    group("만들기·복사") + menuButton("새 폴더", "new-folder", "folder") + menuButton("다른 폴더에 복사", "transfer-copy", "copy") +
    group("원본 변경") + menuButton("이름 변경", "rename", "rename", true) + menuButton("다른 폴더로 이동", "transfer-move", "arrow", true) +
    menuButton("휴지통으로 이동", "recycle", "trash", true) + group("가져오기") + menuButton("파일 가져오기…", "import", "arrow");
  document.body.append(menu);
  const rect = anchor?.getBoundingClientRect();
  const [left, top] = coordinates || [rect?.left || 16, rect?.bottom || 16];
  menu.style.left = Math.max(8, Math.min(left, innerWidth - menu.offsetWidth - 8)) + "px";
  menu.style.top = Math.max(8, Math.min(top, innerHeight - menu.offsetHeight - 8)) + "px";
  menu.querySelector("button").focus({ preventScroll: true });
}

function pickFolder(purpose = "scan") {
  const candidates = [home, ...folders.map((folder) => path(home, folder.name)), path("D:", "Downloads")];
  showDialog("폴더 선택", "folder", candidates.map((candidate) =>
    button(icon("folder") + escape(candidate), purpose + "-picked", "", 'data-folder="' + escape(candidate) + '"')).join(""),
    button("취소", purpose === "destination" ? "transfer-back" : "close"));
}
function scanConfirm() {
  state.scanPath = $("#scan-path").value.trim();
  if (!/^[a-z]:/i.test(state.scanPath) || state.scanPath.charAt(2) !== slash) {
    status("드라이브와 폴더 경로를 입력하세요.");
    $("#scan-path").focus();
    return;
  }
  const replaces = state.scanned && state.scanPath !== state.root &&
    (inTree(state.root, state.scanPath) || inTree(state.scanPath, state.root));
  if (!replaces) return scanRun();
  showDialog(replaces ? "새 최상위 폴더 스캔" : "새 폴더 스캔", "scan",
    card(state.scanPath, "스캔 대상") +
    (replaces ? '<p class="notice">완료 후 교체할 분석 결과</p>' + card(state.root, "") + '<p class="notice">취소하거나 실패하면 기존 분석을 유지합니다.</p>' : ''),
    button("취소", "close") + button("스캔 시작", "scan-run", "primary"));
}
function scanRun() {
  if (usesDirectSearch()) closeDirectSearch();
  let completed = 0;
  const totals = summary(state.scanPath);
  const found = data.filter((row) => row.folder && row.parent === state.scanPath);
  closeDialog();
  state.progress = true;
  renderApp();
  const update = () => {
    $("#scan-bytes").textContent = size(totals.size * completed / 100) + " · 계산 중";
    $("#scan-files").textContent = "파일 " + number(Math.round(totals.files * completed / 100)) + "개";
    $("#scan-folders").textContent = "폴더 " + number(Math.round(totals.dirs * completed / 100)) + "개";
    $("#scan-time").textContent = (completed * .06).toFixed(1) + "초";
    const visible = found.slice(0, Math.ceil(found.length * completed / 100));
    $("#scan-tree").innerHTML = visible.map((row) => '<div class="tree-row child">' + icon("folder") + escape(row.name) + '</div>').join("");
    $("#scan-found").innerHTML = '<div class="pane-title">하위 폴더 · ' + visible.length + '개 발견</div>' + visible.map((row) => '<div class="scan-found-row">' + icon("folder") + '<span>' + escape(row.name) + '</span><span>' + size(row.size * completed / 100) + '</span><small>계산 중</small></div>').join("");
  };
  update();
  timer = setInterval(() => {
    completed = Math.min(100, completed + 5);
    update();
    if (completed === 100) {
      clearInterval(timer);
      state.root = state.scanPath;
      state.scanned = true;
      state.progress = false;
      state.elapsed = "6.0초";
      state.folders = [state.root];
      state.split = "";
      state.history = [state.root];
      state.index = 0;
      navigate(state.root, false);
      renderApp();
    }
  }, 300);
}
function recycle() {
  const source = item();
  if (!source) return status("휴지통으로 보낼 항목을 선택하세요.");
  pending = { source, operation: "recycle" };
  showDialog("휴지통으로 이동", "trash", card(source.name, source.parent) +
    (source.folder ? '<p class="notice risk">폴더는 하위 항목까지 함께 이동합니다.</p>' : ''),
    button("취소", "close") + button("휴지통으로 이동", "recycle-run", "danger"), { risk: true });
}
function transfer(operation, source = item(), destination = path(home, "Archive")) {
  if (!source) return status("복사하거나 이동할 항목을 선택하세요.");
  pending = { operation, source, destination };
  showDialog("파일 복사·이동", "copy", '<div class="segmented">' +
    button("복사", "transfer-copy", operation === "copy" ? "active" : "") + button("이동", "transfer-move", operation === "move" ? "active" : "") + '</div>' +
    '<strong>원본</strong>' + card(source.name, source.parent) + '<label for="destination"><strong>대상 폴더</strong></label><div class="control-grid">' +
    input("destination", destination, "대상 폴더") + button(icon("folder") + "폴더 선택…", "destination") +
    '</div><p class="notice" id="transfer-error" role="alert" hidden></p>',
    button("취소", "close") + button(operation === "copy" ? "복사 확인" : "이동 확인", "transfer-confirm", "primary"));
}
function transferConfirm() {
  const destination = $("#destination").value.trim();
  if (!destination || destination === pending.source.parent || destination === key(pending.source) ||
      (pending.source.folder && destination.startsWith(key(pending.source) + slash))) {
    const error = $("#transfer-error");
    error.textContent = "원본과 다른 대상 폴더를 지정하세요.";
    error.hidden = false;
    return;
  }
  const conflict = nameTaken(destination, pending.source.name);
  pending.destination = destination;
  const copy = pending.operation === "copy";
  showDialog(copy ? "복사 확인" : "이동 확인", "copy",
    card(pending.source.name, pending.source.parent) + card(destination, "대상 폴더") +
    (conflict ? '<label>같은 이름의 파일이 있습니다. <select id="collision"><option value="keep">다른 이름으로 보관</option><option value="skip">건너뛰기</option></select></label>' : ''),
    button("뒤로", "transfer-back") + button(copy ? "복사 실행" : "이동 실행", "transfer-run", "primary"));
}
function extension(name) {
  const dot = name.lastIndexOf(".");
  return dot > 0 && dot < name.length - 1 ? name.slice(dot) : "";
}
function nameTaken(parent, name) {
  const target = path(parent, name).toLowerCase();
  return data.some((row) => key(row).toLowerCase() === target);
}
function copyName(source, destination) {
  const suffix = source.folder ? "" : extension(source.name);
  const stem = suffix ? source.name.slice(0, -suffix.length) : source.name;
  let index = 1;
  let name;
  do {
    name = stem + (index === 1 ? " (사본)" : " (사본 " + index + ")") + suffix;
    index++;
  } while (nameTaken(destination, name));
  return name;
}
function resolvedName(value) {
  return value && !extension(value) && !value.endsWith(".") ? value + pending.extension : value;
}
function changeName(create) {
  const source = item();
  if (!create && !source) return status("이름을 바꿀 항목을 선택하세요.");
  const suffix = !create && !source.folder ? extension(source.name) : "";
  const initial = create ? "새 폴더" : suffix ? source.name.slice(0, -suffix.length) : source.name;
  pending = { source, create, parent: state.folder, extension: suffix };
  showDialog(create ? "새 폴더" : "이름 변경", create ? "folder" : "rename",
    card(create ? state.folder : source.name, create ? "생성 위치" : source.parent) + '<label for="new-name">새 이름</label>' +
    input("new-name", initial, "새 이름") +
    (!create && !source.folder ? '<p class="notice">변경 후 <strong id="name-preview">' + escape(source.name) + '</strong></p><p id="extension-note" class="notice" hidden>확장자만 바뀝니다. 파일 형식은 그대로입니다.</p>' : '') +
    '<p class="notice risk" id="name-error" role="alert" hidden></p>',
    button("취소", "close") + button(create ? "폴더 만들기" : "이름 변경", "name-run", "primary"));
  $("#new-name").select();
}
function openSettings(tab = "general") {
  closeDialog();
  draft = { ...state.settings, map: state.map };
  settings(tab);
}
function settings(tab) {
  const toggle = (label, field) => '<label class="setting">' + label + '<input type="checkbox" data-pref="' + field + '"' + (draft[field] ? " checked" : "") + '></label>';
  const scan = '<label class="setting">스캔 동시 작업 <select data-pref="workers">' + ["자동", "1개", "2개", "4개", "8개"].map((v) => option(v, v, draft.workers)).join("") + '</select></label>';
  const content = {
    general: '<strong>스캔 및 갱신</strong>' + toggle("보고 있는 폴더 자동 갱신", "refresh") + scan + '<hr><strong>시작 및 표시</strong>' +
      toggle("시작할 때 관리자 권한 요청", "admin") + toggle("공간 지도 표시", "map"),
    search: '<strong>검색 및 단축키</strong>' + toggle("다른 앱에서도 검색 열기", "global") +
      '<label class="setting">검색 단축키 ' + input("shortcut", draft.shortcut, "검색 단축키") + '</label>' + toggle("창을 닫아도 백그라운드에서 실행", "background"),
    info: card("DiskWeave", "Developed by ghmin") + '<details><summary>도움말</summary><p class="notice">Ctrl+F 목록 검색 · Ctrl+L 스캔 대상<br>F5 선택 위치 다시 스캔<br>Ctrl+Shift+C 경로 복사</p></details><details><summary>글꼴 라이선스 · Pretendard</summary><a href="../assets/fonts/OFL.txt">SIL Open Font License</a></details>',
  };
  const footer = button("닫기", "close") + (tab === "search" ? button("검색 설정 적용", "setting-apply", "primary", 'id="apply-search-settings" disabled') : "");
  showDialog("설정", "settings", '<div class="settings-layout"><div class="settings-nav">' +
    [["general", "일반"], ["search", "검색"], ["info", "정보"]].map(([id, title]) => button(title, "setting-tab", id === tab ? "active" : "", 'data-tab="' + id + '" aria-pressed="' + (id === tab) + '"')).join("") +
    '</div><div class="settings-content">' + content[tab] + '</div></div>', footer);
  updateSettingsApply();
}
function quickSearch() {
  quick = { scope: "all", query: "", folder: "", kind: "all", mode: "name", search: null };
  renderQuickSearch();
}
function renderQuickSearch() {
  const direct = quick.scope !== "all";
  showDialog("빠른 검색", "search",
    '<select id="quick-scope" aria-label="빠른 검색 범위">' + [["all", "스캔한 위치"], ["elsewhere", "폴더 지정"], ["pc", "내 PC 전체"]].map(([id, label]) => option(id, label, quick.scope)).join("") + '</select>' +
    (quick.scope === "elsewhere" ? input("quick-folder", quick.folder, "빠른 검색 폴더", "검색할 폴더 경로") : "") +
    '<div class="quick-options"><select id="quick-kind" aria-label="항목 종류">' + [["all", "모두"], ["files", "파일"], ["folders", "폴더"]].map(([id, label]) => option(id, label, quick.kind)).join("") + '</select>' +
    '<select id="quick-mode" aria-label="빠른 검색 기준">' + option("name", "이름", quick.mode) + option("path", "전체 경로", quick.mode) + '</select></div>' +
    '<div class="quick-options"><label class="search-field">' + icon("search") + input("quick-query", quick.query, "빠른 검색", "파일 또는 폴더 찾기") + '</label>' +
    (direct ? button("검색", "quick-start", "primary", 'id="quick-submit"') : "") + '</div>' +
    '<div class="search-feedback"><span id="quick-status" role="status"></span><span id="quick-time"></span>' + button("중지", "quick-stop", "", 'id="quick-stop" hidden') + '</div><div class="quick-results" id="quick-results"></div>',
    button("설정", "quick-settings") + button("닫기", "close"));
  refreshQuickSearch();
  $("#quick-query").focus();
}

function updateSettingsApply() {
  const apply = $("#apply-search-settings");
  if (apply) apply.disabled = ["global", "shortcut", "background"].every((key) => draft[key] === state.settings[key]);
}

function refreshQuickSearch() {
  const direct = quick.scope !== "all";
  const rows = direct ? quick.search?.rows || [] : matchingRows(quick.query, "all", quick.kind, quick.mode);
  const search = quick.search;
  const message = direct ? directSearchMessage(search, quick.scope) :
    quick.query.trim() ? "검색 완료 · " + rows.length + "건" : "스캔한 위치 · 입력하면 검색";
  if ($("#quick-status").textContent !== message) $("#quick-status").textContent = message;
  $("#quick-time").textContent = search?.elapsed ? "경과 " + (search.elapsed / 1000).toFixed(1) + "초" : "";
  $("#quick-stop").hidden = search?.phase !== "running";
  if (direct) $("#quick-submit").disabled = !quick.query.trim() || search?.phase === "running";
  $("#quick-results").innerHTML = rows.map((row) => button(escape(row.name) + '<small>' + escape(key(row)) + '</small>', "quick-hit", "", 'data-key="' + escape(key(row)) + '"')).join("");
}

function startQuickSearch() {
  if (quick.scope === "all" || !quick.query.trim() || quick.search?.phase === "running") return;
  if (quick.scope === "elsewhere" && !/^[a-z]:\\/i.test(quick.folder)) {
    quick.search = { error: "검색할 폴더를 지정하세요." };
    refreshQuickSearch();
    $("#quick-folder").focus();
    return;
  }
  quick.search = { phase: "running", rows: [], elapsed: 0 };
  timer = runDemoSearch(matchingRows(quick.query, quick.scope, quick.kind, quick.mode, quick.folder), quick.search, refreshQuickSearch);
  refreshQuickSearch();
}
function results() {
  showDialog("결과 저장·비교", "save", card(state.root, "현재 분석 위치") +
    '<div class="control-grid">' + button("스냅샷 저장", "snapshot-save") + button("스냅샷 비교", "snapshot-compare") + '</div>' +
    '<p class="notice">저장된 예시 스냅샷 ' + snapshots.length + '개</p>', button("닫기", "close") + button("CSV 내보내기", "csv", "primary"));
}
function snapshot(label, root, rows) {
  return { label, root, rows: new Map(rows.filter((row) => inTree(row.parent, root))
    .map((row) => [key(row), { ...row }])) };
}
function snapshotCompare() {
  const choices = (selected) => snapshots.map((entry, index) => option(index, escape(entry.label), selected)).join("");
  showDialog("스냅샷 비교", "chart",
    '<label>기준 결과 <select id="snapshot-old">' + choices(0) + '</select></label>' +
    '<label>새 결과 <select id="snapshot-new">' + choices(1) + '</select></label><p id="compare-error" class="notice" role="alert" hidden></p>',
    button("뒤로", "results") + button("비교", "compare-run", "primary"));
}
function csv() {
  showDialog("파일 목록 내보내기", "save", '<label for="csv-scope">저장 범위</label><select id="csv-scope"><option value="folder">현재 폴더와 하위 항목</option><option value="root">현재 분석 위치 전체</option><option value="matches">현재 검색 결과</option><option value="all">모든 분석 위치</option></select>',
    button("취소", "results") + button("예시 CSV 내려받기", "csv-run", "primary"));
}

document.addEventListener("click", (event) => {
  const row = event.target.closest("[data-row]");
  const trigger = event.target.closest("[data-action]");
  if (!event.target.closest(".popover") && !["menu", "drive"].includes(trigger?.dataset.action)) closeMenu();
  if (!trigger) {
    if (row) selectRow(row);
    return;
  }
  const { action, folder, tab } = trigger.dataset;
  switch (action) {
    case "reset": initialize(); renderScene(); status("시연을 초기화했습니다."); break;
    case "previous": case "next": stepScene(action === "next" ? 1 : -1); break;
    case "close": closeDialog(); break;
    case "folder": navigate(folder); renderApp(); break;
    case "back": case "forward":
      state.index += action === "back" ? -1 : 1; navigate(state.history[state.index], false); renderApp(); break;
    case "up": navigate(state.folder.split(slash).slice(0, -1).join(slash) || home); renderApp(); break;
    case "tab":
      if (usesDirectSearch()) closeDirectSearch();
      if (tab === "files") { state.query = ""; state.selected = ""; }
      state.tab = tab; renderApp(); break;
    case "map": state.map = !state.map; renderApp(); break;
    case "sort": state.largeFirst = !state.largeFirst; refreshRows(); break;
    case "drive": showMenu("drive", trigger); break;
    case "menu": showMenu("row", trigger); break;
    case "drive-c": case "drive-d":
      state.drive = action === "drive-c" ? "C:" : "D:"; state.scanPath = state.drive === "C:" ? path("C:", "") : home; closeMenu(); renderApp(); break;
    case "locations": closeMenu(); showDialog("분석 위치 관리", "folder", card(state.root, "선택 위치"), button("닫기", "close") + button("다른 폴더 선택", "pick", "primary")); break;
    case "pick": pickFolder(); break;
    case "search-pick": pickFolder("search"); break;
    case "search-picked": state.searchFolder = folder; resetDirectSearch(); closeDialog(); renderApp(); $("#file-search").focus(); break;
    case "search-start": startSearch(); break;
    case "search-stop":
      clearInterval(searchTimer); state.directSearch.phase = "stopped"; refreshSearchStatus(); break;
    case "search-close": closeDirectSearch(); renderApp(); $("#file-search").focus(); break;
    case "search-kind":
      state.searchKind = trigger.dataset.kind; resetDirectSearch(); state.selected = ""; renderApp(); break;
    case "search-analysis": {
      const row = item();
      if (!row) break;
      const position = row.folder ? key(row) : row.parent;
      closeMenu();
      if (inTree(position, state.root)) {
        navigate(position);
        if (!row.folder) state.selected = key(row);
        renderApp();
      } else {
        showDialog(row.folder ? "이 폴더 분석" : "이 파일이 있는 폴더 분석", "scan", card(position, "스캔 대상"),
          button("취소", "close") + button("스캔 시작", "search-analysis-scan", "primary", 'data-folder="' + escape(position) + '"'));
      }
      break;
    }
    case "search-analysis-scan": state.scanPath = folder; state.drive = folder.slice(0, 2); scanConfirm(); break;
    case "scan-picked": state.scanPath = folder; state.drive = folder.slice(0, 2); closeDialog(); renderApp(); scanConfirm(); break;
    case "scan-confirm": scanConfirm(); break;
    case "scan-run": scanRun(); break;
    case "scan-stop": closeDialog(); state.progress = false; renderApp(); status(state.scanned ? "스캔을 취소했습니다. 기존 분석 결과를 유지합니다." : "스캔을 취소했습니다."); break;
    case "new-tab": {
      const position = item()?.folder ? key(item()) : item()?.parent || path(home, "Archive");
      if (!state.folders.includes(position)) state.folders.push(position);
      closeMenu(); navigate(position); renderApp(); break;
    }
    case "close-tab":
      state.folders = state.folders.filter((position) => position !== state.folder || position === state.root);
      navigate(state.folders[0]); renderApp(); break;
    case "split":
      state.split = item()?.folder ? key(item()) : path(home, "Archive");
      closeMenu(); renderApp(); break;
    case "close-split": state.split = ""; renderApp(); break;
    case "switch-split": { const right = state.split; state.split = state.folder; navigate(right); renderApp(); break; }
    case "open": {
      closeMenu();
      const row = item();
      status("탐색기 열기 시연 · " + (row ? row.folder ? key(row) : row.parent : state.folder));
      break;
    }
    case "copy-path": {
      closeMenu();
      const copied = item() ? key(item()) : state.folder;
      if (navigator.clipboard) navigator.clipboard.writeText(copied).then(() => status("경로를 복사했습니다."), () => status(copied));
      else status(copied);
      break;
    }
    case "new-folder": case "rename": closeMenu(); changeName(action === "new-folder"); break;
    case "name-run": {
      const rawName = $("#new-name").value;
      const name = resolvedName(rawName);
      const parent = pending.create ? pending.parent : pending.source.parent;
      const reserved = /^(CON|PRN|AUX|NUL|COM[1-9¹²³]|LPT[1-9¹²³])(?:\.|$)/i.test(name);
      const invalid = !rawName.trim() || rawName.endsWith(" ") || rawName.endsWith(".") || name.length > 255 ||
        Array.from(name).some((char) => '<>:"/|?*'.includes(char) || char === slash || char.charCodeAt(0) < 32) || reserved;
      const conflict = data.some((row) => row !== pending.source && row.parent === parent && row.name.toLowerCase() === name.toLowerCase());
      if (invalid || conflict) {
        $("#name-error").textContent = conflict ? "같은 폴더에 이미 있는 이름입니다." : "Windows에서 사용할 수 없는 이름입니다.";
        $("#name-error").hidden = false; break;
      }
      if (pending.create) data.push({ name, parent, folder: true, size: 0, date: "2026-11-30" });
      else {
        const prior = key(pending.source);
        pending.source.name = name;
        for (const row of data) if (row.parent === prior || row.parent.startsWith(prior + slash)) row.parent = key(pending.source) + row.parent.slice(prior.length);
      }
      closeDialog(); state.selected = ""; renderApp(); status("예시 목록에 반영했습니다."); break;
    }
    case "import": closeMenu(); showDialog("파일 가져오기", "copy", card("예시-안내.txt", "가져올 예시 파일"),
      button("취소", "close") + button("대상 선택", "import-sample", "primary")); break;
    case "import-sample": transfer("copy", { name: "예시-안내.txt", size: .02, parent: path("D:", "Downloads"), date: "2026-11-30" }, state.folder); break;
    case "transfer-copy": case "transfer-move":
      closeMenu(); transfer(action.endsWith("copy") ? "copy" : "move", pending?.source || item(), $("#destination")?.value ?? pending?.destination); break;
    case "destination": pending.destination = $("#destination").value; pickFolder("destination"); break;
    case "destination-picked": transfer(pending.operation, pending.source, folder); break;
    case "transfer-back": transfer(pending.operation, pending.source, pending.destination); break;
    case "transfer-confirm": transferConfirm(); break;
    case "transfer-run": {
      const { operation, source, destination } = pending;
      const collision = $("#collision")?.value;
      if (collision === "skip") { closeDialog(); status("건너뛰었습니다."); break; }
      const newName = collision === "keep" ? copyName(source, destination) : source.name;
      const previous = key(source);
      const descendants = source.folder ? data.filter((row) => row.parent === previous || row.parent.startsWith(previous + slash)) : [];
      const target = { ...source, name: newName, parent: destination };
      if (operation === "move") data = data.filter((row) => row !== source && !descendants.includes(row));
      data.push(target, ...descendants.map((row) => ({ ...row, parent: key(target) + row.parent.slice(previous.length) })));
      closeDialog(); navigate(destination); state.selected = key(target); renderApp(); status(operation === "copy" ? "예시 파일을 복사했습니다." : "예시 항목을 이동했습니다."); break;
    }
    case "recycle": closeMenu(); recycle(); break;
    case "recycle-run": {
      const source = pending.source;
      const sourcePath = key(source);
      data = data.filter((row) => row !== source && !(source.folder && (row.parent === sourcePath || row.parent.startsWith(sourcePath + slash))));
      closeDialog(); state.selected = ""; renderApp(); status("예시 항목을 휴지통으로 이동했습니다."); break;
    }
    case "duplicate-start": state.duplicate = true; refreshRows(); break;
    case "duplicate-open": selectDemoFile(); renderApp(); break;
    case "settings": openSettings(); break;
    case "quick-settings": openSettings("search"); break;
    case "setting-tab": settings(tab); break;
    case "setting-apply": {
      const shortcut = draft.shortcut.replace(/\s+/g, "");
      if (!/^(?:(?:Ctrl|Alt|Shift|Win)\+)+(?:Space|F(?:[1-9]|1[0-9]|2[0-4])|[A-Z])$/i.test(shortcut)) {
        $("#shortcut").setCustomValidity("Ctrl, Alt, Shift, Win과 Space, 영문자 또는 F1~F24를 조합하세요.");
        $("#shortcut").reportValidity();
        break;
      }
      draft.shortcut = shortcut;
      $("#shortcut").value = shortcut;
      for (const key of ["global", "shortcut", "background"]) state.settings[key] = draft[key];
      updateSettingsApply();
      break;
    }
    case "quick-start": startQuickSearch(); break;
    case "quick-stop": clearInterval(timer); quick.search.phase = "stopped"; refreshQuickSearch(); break;
    case "quick-hit": {
      const result = data.find((row) => key(row) === trigger.dataset.key);
      if (result) { closeDialog(); navigate(result.folder ? key(result) : result.parent); if (!result.folder) state.selected = key(result); renderApp(); }
      break;
    }
    case "results": closeMenu(); results(); break;
    case "snapshot-save":
      snapshots.push(snapshot("저장 " + (snapshots.length - 1) + " · " + state.root, state.root, data));
      results(); break;
    case "snapshot-compare": snapshotCompare(); break;
    case "compare-run": {
      const before = snapshots[$("#snapshot-old").value];
      const after = snapshots[$("#snapshot-new").value];
      if (before === after || before.root !== after.root) {
        const error = $("#compare-error");
        error.textContent = before === after ? "서로 다른 시점을 선택하세요." : "같은 분석 위치의 스냅샷을 선택하세요.";
        error.hidden = false;
        break;
      }
      const bytes = (entry) => Array.from(entry.rows.values()).reduce((total, row) => total + (row.folder ? 0 : row.size), 0);
      const delta = bytes(after) - bytes(before);
      const added = [...after.rows.keys()].filter((key) => !before.rows.has(key)).length;
      const removed = [...before.rows.keys()].filter((key) => !after.rows.has(key)).length;
      const changed = [...after.rows].filter(([key, row]) => {
        const old = before.rows.get(key);
        return old && (old.size !== row.size || old.date !== row.date || old.folder !== row.folder);
      }).length;
      showDialog("비교 결과", "chart", card((delta > 0 ? "+" : delta < 0 ? "−" : "") + size(Math.abs(delta)), "두 시점의 용량 변화") + '<p class="notice">추가 ' + added + '개 · 삭제 ' + removed + '개 · 변경 ' + changed + '개</p>',
        button("다시 비교", "snapshot-compare") + button("닫기", "close", "primary")); break;
    }
    case "csv": csv(); break;
    case "csv-run": {
      const scope = $("#csv-scope").value;
      const rows = scope === "matches" ? filteredRows() : data.filter((row) => scope === "all" || inTree(row.parent, scope === "root" ? state.root : state.folder));
      const cell = (value) => {
        const safe = typeof value === "string" && /^[\s]*[=+@-]/.test(value) ? "'" + value : String(value);
        return '"' + safe.replaceAll('"', '""') + '"';
      };
      const csvText = [["이름", "전체 경로", "종류", "크기(MiB)"], ...rows.map((row) => [row.name, key(row), row.folder ? "폴더" : "파일", row.size])]
        .map((line) => line.map(cell).join(",")).join(String.fromCharCode(13, 10));
      const url = URL.createObjectURL(new Blob([String.fromCharCode(65279), csvText], { type: "text/csv;charset=utf-8" }));
      const link = document.createElement("a"); link.href = url; link.download = "DiskWeave-예시.csv"; link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000); closeDialog(); status("예시 CSV를 내려받았습니다."); break;
    }
  }
});

document.addEventListener("input", (event) => {
  const control = event.target;
  if (control.id === "new-name") {
    $("#name-error").hidden = true;
    const preview = $("#name-preview");
    if (preview) {
      const name = resolvedName(control.value);
      preview.textContent = name || "—";
      $("#extension-note").hidden = !name || extension(name).toLowerCase() === pending.extension.toLowerCase();
    }
  }
  if (control.id === "file-search") {
    state.query = control.value; state.selected = ""; resetDirectSearch();
    if (!usesDirectSearch()) state.tab = hasSearchResultsTab() ? "matches" : "files";
    refreshSearch();
  }
  if (control.id === "search-folder") {
    state.searchFolder = control.value; resetDirectSearch(); state.selected = ""; refreshSearch();
  }
  if (control.id === "scan-path") state.scanPath = control.value;
  if (control.id === "shortcut") {
    control.setCustomValidity(""); draft.shortcut = control.value; updateSettingsApply();
  }
  if (["quick-query", "quick-folder"].includes(control.id)) {
    clearInterval(timer); quick.search = null;
    quick[control.id === "quick-query" ? "query" : "folder"] = control.value;
    refreshQuickSearch();
  }
});
document.addEventListener("change", (event) => {
  const control = event.target;
  if (control.id === "scope") {
    const scope = control.value;
    const direct = ["elsewhere", "pc"].includes(scope);
    if (direct && !usesDirectSearch()) {
      state.previousSearch = { scope: state.scope, query: state.query, tab: state.tab };
    } else if (!direct) {
      state.previousSearch = null;
    }
    state.scope = scope;
    resetDirectSearch();
    state.selected = "";
    if (!direct) state.tab = hasSearchResultsTab() ? "matches" : "files";
    renderApp();
    $("#file-search").focus();
  }
  if (control.id === "search-mode") {
    state.searchMode = control.value; resetDirectSearch(); state.selected = ""; refreshSearch();
  }
  if (["quick-scope", "quick-mode", "quick-kind"].includes(control.id)) {
    clearInterval(timer); quick.search = null;
    quick[control.id.slice(6)] = control.value;
    if (control.id === "quick-scope") renderQuickSearch(); else refreshQuickSearch();
  }
  if (control.dataset.pref) {
    const field = control.dataset.pref;
    const value = control.type === "checkbox" ? control.checked : control.value;
    draft[field] = value;
    if (field === "map") {
      state.map = value; renderApp();
    } else if (field === "refresh" || field === "admin" || field === "workers") {
      state.settings[field] = value; refreshSearchStatus();
    }
    updateSettingsApply();
  }
});
document.addEventListener("dblclick", (event) => {
  const row = event.target.closest("[data-row]");
  if (!row) return;
  const entry = data.find((file) => key(file) === row.dataset.row);
  if (!entry) return;
  if (entry.folder) { navigate(key(entry)); renderApp(); }
  else status("파일 열기 시연 · " + entry.name);
});
document.addEventListener("contextmenu", (event) => {
  const row = event.target.closest("[data-row]");
  if (!row) return;
  event.preventDefault();
  selectRow(row);
  showMenu("row", null, [event.clientX, event.clientY]);
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") closeMenu();
  if (event.isComposing) return;
  const dialogOpen = $("#dialog").open;
  if (!state.progress && state.settings.global && (!dialogOpen || quick) && !event.repeat) {
    const parts = state.settings.shortcut.toLowerCase().split("+");
    const key = event.key === " " ? "space" : (event.code?.startsWith("Key") ? event.code.slice(3).toLowerCase() : event.key.toLowerCase());
    if (parts.at(-1) === key && event.ctrlKey === parts.includes("ctrl") && event.altKey === parts.includes("alt") &&
        event.shiftKey === parts.includes("shift") && event.metaKey === parts.includes("win")) {
      event.preventDefault();
      if (quick) closeDialog(); else quickSearch();
      return;
    }
  }
  if (event.key === "Enter" && event.target.id === "quick-query" && quick) {
    event.preventDefault(); startQuickSearch(); return;
  }
  if (!$("#dialog").open && event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey && event.key.toLowerCase() === "f" && $("#file-search")) {
    event.preventDefault(); $("#file-search").focus(); return;
  }
  if (event.key === "Enter" && event.target.id === "file-search" && usesDirectSearch()) {
    event.preventDefault(); startSearch(); return;
  }
  if (["ArrowLeft", "ArrowRight"].includes(event.key) && !event.isComposing &&
      !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey &&
      !event.target.closest("input, textarea, select, [contenteditable]")) {
    event.preventDefault();
    stepScene(event.key === "ArrowRight" ? 1 : -1);
  }
  if (event.key === "Enter" && event.target.matches("[data-row]")) {
    state.selected = event.target.dataset.row;
    const selected = item();
    if (selected?.folder) { navigate(key(selected)); renderApp(); }
    else if (selected) { refreshRows(); status("파일 열기 시연 · " + selected.name); }
  }
});
$("#dialog").addEventListener("cancel", (event) => { event.preventDefault(); closeDialog(); });
window.addEventListener("hashchange", renderScene);
window.addEventListener("resize", closeMenu);
initialize();
renderScene();
