# 커뮤니티 registry

이 디렉터리는 커뮤니티 GitHub 저장소가 GitHub Pages 또는 release asset으로
공개할 registry의 원본입니다. `registry.toml`에는 CI를 통과하고 immutable
release asset이 존재하는 패키지만 추가합니다.

패키지 release 경로는 다음처럼 고정합니다.

```text
<base>/<widget-id>/<version>/extension.toml
<base>/<widget-id>/<version>/extension.wasm
<base>/<widget-id>/<version>/widget.toml
<base>/<widget-id>/<version>/previews/light.webp
<base>/<widget-id>/<version>/previews/dark.webp
```

`scripts/write-registry-entry.ps1`가 파일 SHA-256과 다중 위젯 metadata를
포함한 `[[extension]]` 조각을 생성합니다. 생성 전 패키지 파일을
로컬 검증하고, 자격 증명·쿼리·fragment가 없는 HTTPS base URL만
허용합니다. 갤러리 대표 이름과 설명은 명시한 `entry` 위젯에서
가져옵니다. 위젯별 제목·설명은 JSON 호환 문자열을 사용한 한 줄
언어별 inline table로 작성하며, 명시한 폭·높이는 양의 유한한
십진수여야 합니다. 로컬 검증은 원격 immutable release 파일이 실제로
게시되었음을 보장하지 않으므로 제출 전 별도 확인이 필요합니다. 조각을 병합한 뒤 main 설정에
배포된 `registry.toml` HTTPS 주소를 추가하면 갤러리가 해당 위젯을 읽습니다.

빌드 전에는 패키지를 registry에 넣지 않습니다. WASM 또는 프리뷰가 없는
항목은 갤러리에 표시되지 않으며, 정적 이미지 파일만으로 설치 가능한 위젯처럼
보이게 하지 않습니다.
