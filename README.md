<h1 align="center">
  <img src="assets/brand/diskweave-logo.png" alt="DiskWeave" width="300">
</h1>

<p align="center"><strong>디스크를 살펴보고, 파일을 찾고, 필요한 것만 남기세요.</strong></p>
<p align="center">폴더별 용량과 파일 검색을 한 화면에 담은 Windows 데스크톱 앱입니다.</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-native-9A472B?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Built with Rust"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/UI-egui-51418A?style=flat-square" alt="UI built with egui"></a>
  <a href="https://learn.microsoft.com/en-us/windows/win32/"><img src="https://img.shields.io/badge/Platform-Win32-245780?style=flat-square" alt="Native Win32 integration"></a>
  <a href="https://github.com/BLAKE3-team/BLAKE3"><img src="https://img.shields.io/badge/Duplicate%20hash-BLAKE3-23665D?style=flat-square" alt="BLAKE3 for duplicate detection"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-405366?style=flat-square" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/ghminx/DiskWeave/releases/download/v1.0.1/DiskWeave-1.0.1-windows-x64.zip"><img src="https://img.shields.io/badge/Download-Windows%20x64-246FA8?style=for-the-badge" alt="Download for Windows x64"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick Start</a> · <a href="docs/portable-readme.md">사용자 안내</a> · <a href="https://github.com/ghminx/DiskWeave/releases/tag/v1.0.1">Release Notes</a><br>
  <sub>Windows 10/11 x64 · Portable ZIP · v1.0.1</sub><br>
  <strong>한국어</strong> · <a href="README.en.md">English</a>
</p>

[![DiskWeave 소개 포스터. 파일 검색, 용량 분석, 파일 정리와 검정 테마 화면](docs/ui/diskweave-poster.png)](docs/ui/diskweave-poster.png)

## Quick Start

1. Windows용 ZIP을 내려받고 압축을 푼 다음 `DiskWeave.exe`를 실행하세요.
2. 드라이브나 폴더를 선택하고 **스캔 시작**을 누르세요. 목록 위 검색칸에서는 범위를 골라 이름이나 경로로 찾을 수 있습니다.
3. 아직 스캔하지 않은 곳은 **다른 폴더 지정** 또는 **내 PC 전체**를 선택해 검색하세요. 찾은 항목의 우클릭 메뉴에서 **용량 분석으로 이동**하면 해당 위치를 살펴볼 수 있습니다.

다른 앱을 쓰다가 파일을 찾으려면 우측 상단 톱니바퀴에서 전역 검색 단축키를 켜세요. 기본 조합은 `Ctrl+Alt+Space`입니다.

## What You Can Do

| 필요한 일 | DiskWeave에서 하는 방법 |
| --- | --- |
| **어디서 용량을 쓰는지 확인** | 폴더 트리와 공간 지도로 큰 폴더를 찾고, **대용량 파일**과 **확장자** 탭에서 차지하는 항목을 살펴보세요. |
| **이름만 기억나는 파일 찾기** | 현재 폴더, 스캔한 위치, 지정한 폴더, 내 PC 전체 중 필요한 범위에서 검색하세요. |
| **다운로드나 백업 폴더 정리** | 두 폴더를 나란히 열어 복사·이동하고, 같은 내용의 파일은 중복 검사로 찾으세요. 같은 파일을 가리키는 하드 링크는 따로 표시합니다. |
| **정리 전후에 달라진 점 확인** | 두 번의 분석 결과를 저장해 추가·삭제·용량 변화를 비교하거나 파일 목록을 CSV로 내보내세요. |

열어 둔 폴더의 목록은 자동 갱신할 수 있습니다. 전체 용량 통계와 스캔 기반 검색에는 마지막으로 완료한 스캔 결과를 사용합니다. 일반 스캔과 폴더 자동 갱신은 관리자 권한 없이 사용할 수 있습니다.

## Screenshots

[![DiskWeave의 폴더 트리, 용량순 목록, 확장자별 차트와 공간 지도](docs/ui/diskweave-overview.png)](docs/ui/diskweave-overview.png)

*DiskWeave v0.1.15로 예시 폴더를 스캔한 화면. 공간 지도에서 `Footage`가 240 MiB 중 105 MiB를 차지하는 것을 볼 수 있습니다.*

## Release Notes

삭제는 확인창에서 한 번 확인하면 시작됩니다. 기본은 휴지통 이동이며, **영구 삭제**를 직접 선택할 수 있습니다. 진행률을 계산할 수 있는 작업은 처리한 항목을 기준으로 표시합니다.

새 정식 버전이 나오면 앱을 열 때 업데이트 팝업이 뜹니다. **업데이트**를 누르면 설치 후 앱이 다시 시작되고, **취소**를 누르면 현재 버전을 계속 쓸 수 있습니다. **설정 → 정보**에서도 직접 확인할 수 있습니다. 인터넷에 연결되지 않아도 앱은 그대로 열립니다.

배포용 실행 파일은 코드 서명이 없어 Windows 11의 Smart App Control 설정에 따라 실행이 차단될 수 있습니다. [v1.0.1 릴리스 노트](https://github.com/ghminx/DiskWeave/releases/tag/v1.0.1)

## Build from Source

Windows x64에서 Rust stable, MSVC 빌드 도구, Windows SDK를 준비한 뒤 저장소에서 실행합니다.

~~~powershell
cargo run --locked --release
cargo run --locked --release -- 'D:\Workspace' --find 'Video'
pwsh -NoProfile -File tools/Build-Portable.ps1
~~~

[코드 구조와 테스트 안내](docs/architecture.md)

## License

DiskWeave is licensed under the [MIT License](LICENSE). See [NOTICE](NOTICE) for project attribution. The portable ZIP includes license notices for bundled dependencies and the Pretendard font.
