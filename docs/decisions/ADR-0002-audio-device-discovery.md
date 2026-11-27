# ADR-0002: Audio Device Discovery and Technical Diagnostics via CPAL

## Status
Accepted

## Date
2026-11-27

## Context
SONAR is a high-performance terminal music player targeting Windows 10/11 x64 as its initial platform. Following the architectural foundation laid out in ADR-0001 (Sprint S1), Sprint S2 introduces the initial interaction with the operating system audio subsystem.

Before audio decoding (S3) and output stream playback (S4) can occur, the application requires a robust, fault-tolerant discovery and capability inspection layer capable of:
1. Enumerating platform audio hosts (WASAPI on Windows).
2. Detecting active and default audio endpoints.
3. Querying hardware-supported audio formats, sample rate ranges, channel layouts, and buffer constraints.
4. Isolating device disconnections, driver failures, or missing default devices without application crashes.

## Decision

### 1. Primary Dependency: CPAL (v0.18.2)
We adopt `cpal` version `0.18.2` as the low-level cross-platform audio abstraction library.
- **Backend**: Windows Audio Session API (WASAPI) default backend.
- **Optional Backends**: ASIO and JACK backends are deferred. ASIO requires specialized proprietary vendor SDKs and licensing; JACK requires an external daemon rarely present on consumer Windows workstations. WASAPI is ubiquitous across Windows 10/11 x64.
- **Scope Limit**: CPAL is strictly restricted in S2 to host discovery, device enumeration, and configuration inspection. No audio streams, callbacks, or ring buffers are instantiated in S2.

### 2. Application-Owned Data Models
CPAL internal types (`cpal::Device`, `cpal::SupportedStreamConfigRange`, etc.) are not leaked across subsystem boundaries. We define owned domain models:
- `HostInfo` and `HostStatus`: Host enumeration and availability state.
- `AudioDeviceInfo` and `DeviceMetadataInfo`: Output device metadata, GUIDs, and operational flags.
- `SampleFormatInfo`, `BufferSizeInfo`, and `StreamConfigRangeInfo`: Concrete format mappings preserving sample rate ranges (`min..=max`) and buffer constraints.

### 3. Fault Isolation & Resilient Diagnostics
Audio devices are volatile operating system resources that can disconnect or enter invalid states dynamically.
- Discovery operations do not use `.unwrap()`.
- If an individual device fails during metadata queries or configuration inspection, the failure is caught, formatted into a non-fatal warning on that device, and remaining devices continue to be enumerated.
- The diagnostics service distinguishes fatal subsystem errors (host missing) from non-fatal warnings (no default device, query timeout).

### 4. CLI Presentation
A dedicated CLI command layer provides three primary entry points:
- `sonar devices`: standard enumeration with default device markers.
- `sonar devices --verbose`: deep technical inspection of all supported configuration ranges and buffer boundaries.
- `sonar doctor`: structured system diagnostic health report with exit codes:
  - `0`: Success (including scans with non-fatal warnings).
  - `1`: Invalid CLI argument.
  - `2`: Fatal audio subsystem failure.

## Consequences

### Positive
- **Hardware Agnostic**: SONAR decoupled from specific vendor drivers and CPAL internals.
- **Production Safety**: Disconnected or faulty endpoints do not terminate the process.
- **Playback Readiness**: Provides exact technical constraints needed by Sprint S4 for optimal playback stream configuration.
- **Zero Heavy CLI Overhead**: Implemented with a lightweight custom CLI parser; no bloated parsing framework dependencies required for S2.

### Negative / Trade-offs
- Windows COM / WASAPI discovery incurs a minor one-time startup latency (~200ms) when querying all device configurations.
- Hardware configuration ranges in WASAPI are reported as ranges rather than discrete confirmed profiles; stream negotiation must validate compatibility during S4.

## Compliance and Verification
- 100% test coverage for application models and report formatters.
- Zero clippy warnings under `-D warnings`.
- Live verification executed across physical endpoints (Realtek Audio and Bluetooth Mivi DuoPods i7) on Windows 11 x64 MSVC.