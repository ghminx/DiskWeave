<h1 align="center">
  <img src="assets/brand/diskweave-logo.png" alt="DiskWeave" width="300">
</h1>

<p align="center"><strong>디스크 용량을 한눈에</strong></p>
<p align="center">폴더마다 용량을 얼마나 쓰는지 확인하고, 필요한 파일을 찾아 정리하는 Windows 앱입니다.</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-native-9A472B?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust로 개발"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/UI-egui-51418A?style=flat-square" alt="화면 구성에 egui 사용"></a>
  <a href="https://learn.microsoft.com/en-us/windows/win32/"><img src="https://img.shields.io/badge/Platform-Win32-245780?style=flat-square" alt="Windows 플랫폼 Win32"></a>
  <a href="https://github.com/BLAKE3-team/BLAKE3"><img src="https://img.shields.io/badge/Duplicate%20hash-BLAKE3-23665D?style=flat-square" alt="중복 검사에 BLAKE3 사용"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-405366?style=flat-square" alt="MIT 라이선스"></a>
</p>

<p align="center">
  <a href="https://github.com/ghminx/DiskWeave/releases/download/v1.0.3/DiskWeave-1.0.3-windows-x64.zip"><img src="https://img.shields.io/badge/Download-Windows%20x64-246FA8?style=for-the-badge" alt="Windows x64용 다운로드"></a>
</p>

<p align="center">
  <a href="#quick-start">사용 방법</a> · <a href="docs/portable-readme.md">상세 안내</a> · <a href="https://github.com/ghminx/DiskWeave/releases/tag/v1.0.3">업데이트 내역</a><br>
  <sub>Windows 10/11 x64 · 설치 없이 실행 · v1.0.3</sub><br>
  <strong>한국어</strong> · <a href="README.en.md">English</a>
</p>

[![DiskWeave 소개 이미지, 파일 검색과 용량 분석, 파일 정리 화면](docs/ui/diskweave-poster.png)](docs/ui/diskweave-poster.png)

## Quick Start

1. 위의 ZIP을 내려받아 압축을 풀고 `DiskWeave.exe`를 실행하세요.
2. 용량을 확인할 드라이브나 폴더를 고른 뒤 **스캔 시작**을 누르세요.
3. 파일을 찾으려면 목록 위 검색창에 이름이나 경로를 입력하세요. 아직 스캔하지 않은 곳도 **다른 폴더 지정**이나 **내 PC 전체**를 골라 검색할 수 있습니다. 검색 결과를 우클릭해 **용량 분석으로 이동**을 누르면 해당 위치를 살펴볼 수 있습니다.

다른 앱을 쓰다가 바로 파일을 찾고 싶다면 **설정 → 검색**에서 **다른 앱에서도 검색 열기**를 켜세요. 기본 단축키는 `Ctrl+Alt+Space`입니다.

## What You Can Do

| 기능 | 사용 방법 |
| --- | --- |
| **용량을 많이 쓰는 항목 찾기** | 폴더 트리와 공간 지도에서 큰 폴더를 찾고, **대용량 파일**과 **확장자** 탭에서 어떤 파일이 공간을 많이 쓰는지 확인할 수 있습니다. |
| **파일과 폴더 검색** | 현재 폴더, 스캔한 위치, 직접 고른 폴더, 내 PC 전체에서 검색할 수 있습니다. |
| **파일 정리** | 폴더 두 곳을 나란히 열고 파일을 복사하거나 옮길 수 있습니다. **중복 파일** 탭에서는 내용이 같은 파일을 찾고, 하나의 파일을 가리키는 하드 링크는 따로 표시합니다. |
| **정리 전후 비교** | 스캔 결과를 저장해 두면 어떤 파일이 생기거나 사라졌는지, 용량은 얼마나 달라졌는지 비교할 수 있습니다. 파일 목록은 CSV로 내보낼 수 있습니다. |

자동 갱신을 켜 두면 지금 보고 있는 폴더에 파일이 생기거나 사라질 때 목록에도 반영됩니다. 전체 용량 통계와 스캔한 위치의 검색 결과를 새로 보려면 다시 스캔하세요. 일반 스캔과 목록 자동 갱신에는 관리자 권한이 필요 없습니다.

## Preview

[![폴더 트리, 용량순 목록, 확장자별 차트와 공간 지도를 보여 주는 DiskWeave 화면](docs/ui/diskweave-overview.png)](docs/ui/diskweave-overview.png)

*v0.1.15에서 예시 폴더를 스캔한 화면입니다. 전체 240 MiB 중 `Footage` 폴더가 쓰는 105 MiB가 공간 지도에 표시됩니다.*

## Release Notes

파일이나 폴더를 삭제하면 기본으로 휴지통에 들어갑니다. 바로 지우려면 확인창에서 **영구 삭제**를 고르세요. 심볼릭 링크나 일반 정션이 든 폴더도 삭제할 수 있습니다. 링크가 삭제할 폴더 밖을 가리키면 연결된 파일과 폴더는 그대로 둡니다.

시작할 때 새 버전을 찾으면 업데이트할지 묻습니다. **업데이트**를 누르면 실행 파일을 교체하고 앱이 다시 열립니다. 업데이트는 일반 권한에서 할 수 있으며, **설정 → 정보**에서도 직접 확인할 수 있습니다. 인터넷이 끊겨 있어도 앱은 그대로 쓸 수 있습니다.

업데이트할 때 기존 실행 파일을 먼저 백업합니다. 새 버전이 시작되지 않으면 이전 버전 복구를 시도합니다. 교체 도중 업데이트가 중단돼 앱을 열 수 없을 때는 [복구 안내](docs/portable-readme.md)를 참고하세요.

실행 파일에 디지털 서명이 없어서, Windows 11에서 Smart App Control을 켜 두면 실행이 막힐 수 있습니다. [v1.0.3 업데이트 내역](https://github.com/ghminx/DiskWeave/releases/tag/v1.0.3)

## Build from Source

Windows x64에 Rust 안정 버전, MSVC 빌드 도구, Windows SDK를 설치하세요. 저장소의 최상위 폴더에서 아래 명령으로 앱을 실행하거나 배포용 ZIP을 만들 수 있습니다.

~~~powershell
cargo run --locked --release
cargo run --locked --release -- 'D:\Workspace' --find 'Video'
pwsh -NoProfile -File tools/Build-Portable.ps1
~~~

[코드 구조와 테스트 안내](docs/architecture.md)

## License

DiskWeave는 [MIT 라이선스](LICENSE)로 배포합니다. 저작권과 출처는 [NOTICE](NOTICE)에서 확인할 수 있습니다. 함께 사용하는 라이브러리와 Pretendard 글꼴의 라이선스 고지는 배포 ZIP에 들어 있습니다.
