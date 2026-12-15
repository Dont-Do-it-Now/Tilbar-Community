# Day Timeline

현재 하루에서 경과한 비율과 시각을 Tilbar bar widget으로 표시하는 첫 번째
커뮤니티 수직 슬라이스입니다.

- 데이터: Tilbar WIT host가 제공하는 epoch clock
- 갱신: 1초
- UI: 반응형 header, 현재 시각, 하루 진행률 rail, 시간축 caption
- 권한: 추가 시스템 권한 없음
- 제한: 현재 버전은 일정 이벤트·지역 시간대 provider를 포함하지 않음

설치 전에는 실행할 수 없으므로 설치 상태만 표시하고, 설치 후에는 바와
갤러리 모두 `extension.wasm`의 live render 결과를 사용합니다.
