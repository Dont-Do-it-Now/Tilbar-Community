# Tilbar Community Widgets

Tilbar 커뮤니티 위젯을 독립적으로 만들고 배포하는 저장소입니다.

각 위젯은 다음을 함께 배포합니다.

- `widget.toml`: 표시명, 카테고리, SDK 범위, 권한, 프리뷰 경로
- `extension.wasm`: 상태·동작을 제공하는 WASM 컴포넌트
- `views/`: 검증된 JSONC/TOML UI 정의
- `assets/`: 위젯이 사용하는 이미지와 기타 자산
- `previews/light.webp`, `previews/dark.webp`: 설치 전 카탈로그 프리뷰

프리뷰 이미지는 설치 전 탐색을 위한 자산입니다. 설치된 위젯은 Tilbar가 WASM과
UI 정의를 실행해 갤러리와 바에서 동일한 라이브 컴포넌트로 렌더링합니다.

## 현재 상태

`day-timeline`, `system-meters`, `weather`, `productivity`, `online`은 현재
실제 WASM renderer와 provider를 포함한 수직 슬라이스입니다. 다섯 패키지는
빌드·패키지 검증을 통과했고, 로컬 immutable registry release와 임시 Tilbar
설정의 로더 실행까지 확인했습니다. Lumabar 전체 항목의 provider 이식은 계속
진행 중입니다.

Day Timeline WASM은 저장소 루트에서
`./scripts/build.ps1 -Package day-timeline`으로 빌드합니다. 빌드 후
`extension.wasm`과 라이트/다크 프리뷰를 패키지에 넣고 `verify.ps1`를 통과시킨 뒤
registry에 등록합니다.

프리뷰는 CI와 설치 전 패키지 식별을 위한 산출물이며, 설치된 갤러리와 바는
프리뷰 이미지를 렌더링하지 않고 WASM live component를 실행합니다.

Weather 프리뷰는 `./scripts/generate-weather-preview.ps1`로 재생성하며,
실행 시 위도·경도 설정을 사용해 Open-Meteo의 현재 날씨를 표시합니다.

검증 명령: `pwsh ./scripts/verify.ps1 -Package ./widgets/day-timeline`
레지스트리 해시 검증: `main/registry/verify.ps1 -RegistryRoot ./community/registry -CheckHashes`

`community-v*` 태그는 모든 패키지를 다시 빌드·검증하고 immutable release manifest를
생성한 뒤 Sigstore bundle을 artifact로 남깁니다.

모든 위젯 crate는 루트 `Cargo.toml` workspace에 추가하며, Tilbar 본체와 별도로
`wasm32-unknown-unknown` 대상으로 빌드합니다.

## 라이선스

커뮤니티 패키지는 각자의 라이선스를 명시해야 하며, 기본 템플릿은
`GPL-3.0-only`를 사용합니다. 현재 이 라이선스를 명시한 패키지에는 저장소의
[GPL 3.0 전문](LICENSE)이 적용되며, 배포 artifact에도 같은 전문을 포함합니다.
다른 라이선스를 명시한 커뮤니티 패키지의 라이선스는 변경하지 않습니다.

기여 절차는 [`CONTRIBUTING.md`](CONTRIBUTING.md)를 참고합니다.

새 패키지는 `scripts/new-widget.ps1`로 템플릿에서 생성할 수 있습니다.
