# Day Timeline

현재 하루에서 경과한 비율과 시각을 Tilbar bar widget으로 표시하는 첫 번째
커뮤니티 수직 슬라이스입니다.

- 데이터: Tilbar WIT host가 제공하는 epoch clock
- 갱신: 1초
- UI: 반응형 header, 현재 시각, 하루 진행률 rail, 시간축 caption
- 권한: 추가 시스템 권한 없음
- UTC 시차(분): 기본 0(UTC), 한국은 540(+09:00), 인도는 330(+05:30).
  일자 경계를 넘을 때 시각과 진행률이 함께 이동하며 시간축에 UTC 시차를 표시합니다.
- 제한: 일정 이벤트·시스템 지역 시간대 provider는 포함하지 않습니다. 고정 시차는 DST를 자동 보정하지 않습니다.

설치 전에는 실행할 수 없으므로 설치 상태만 표시하고, 설치 후에는 바와
갤러리 모두 `extension.wasm`의 live render 결과를 사용합니다.

Waybar [clock timezone option](https://github.com/Alexays/Waybar/blob/5be86bc23f09cb9ae8d73cff5c56aa50c669e1cc/man/waybar-clock.5.scd)
(MIT) demonstrates user-configurable clock zones. This widget implements a
small fixed-offset option using the existing host clock/settings ABI only,
without importing Waybar code or a timezone database.

Validation: Rust 1.101 compiled the actual widget and WIT interface;
three focused unit tests cover default/invalid values, positive/negative
day boundaries, fractional-hour offsets, extrema and a maximum timestamp.
The prior UTC-only behavior passed one of these three tests. The new
widget also builds for wasm32-unknown-unknown in release mode.
The installed Tilbar host UI and settings dialog were not exercised.
