# Community widget template

새 위젯은 `widget.toml`, 호환 `extension.toml`, WASM component, 검증된 UI 정의, light/dark preview를
함께 제공합니다. `widget.toml`에 선언하지 않은 네트워크·시스템 접근은 사용할 수
없습니다.

이 템플릿은 `Cargo.toml`, 최소 WIT 렌더러, fallback view를 포함합니다. 복사한
뒤 package/id/widget 이름과 `src/lib.rs`를 바꾸고, 결정적인
`previews/light.webp`, `previews/dark.webp`를 추가한 다음 빌드·검증합니다.
