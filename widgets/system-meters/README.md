# System Meters

CPU, RAM, Top CPU, Top RAM, Network, Battery, the battery variants, and Day
Progress are live system widgets backed by Tilbar's restricted system-meter
WIT imports.

- CPU uses the last processor utilization reading.
- RAM shows used and total memory in GiB.
- Top CPU and Top RAM read Windows process times and private memory, then sort
  the current process list on every refresh.
- Battery Core, Dots, Gauge, and Ring use the native live meter node with
  separate visual styles; their displayed charge is always read from the same
  battery provider.
- Network shows receive and send throughput in MiB/s.
- Battery shows charge and whether power is connected.
- All system-meter widgets refresh every second and request only the `meters` system capability.

When the host has no reading yet or denies the capability, the widget renders
Meter unavailable instead of pretending that a zero reading is real. If
Windows denies process inspection, the top-process cards show No process data
instead of fabricated values.
