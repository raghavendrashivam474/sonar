# SONAR — System Architecture

## 1. System Overview

SONAR is designed with a strict **unidirectional, decoupled, multi-threaded architecture** separating real-time audio output, audio analysis, and user interface rendering.

\\\	ext
                     +---------------------------------------+
                     |           SONAR APPLICATION           |
                     +---------------------------------------+
                                         |
                                         v
                     +---------------------------------------+
                     |         Application State & Bus       |
                     +---------------------------------------+
                                         |
                    +--------------------+--------------------+
                    |                                         |
                    v                                         v
+---------------------------------------+ +---------------------------------------+
|             Audio Engine              | |              Terminal UI              |
+---------------------------------------+ +---------------------------------------+
|  +---------------+ +---------------+  | |  +---------------+ +---------------+  |
|  | Symphonia Dec | | Track Queue   |  | |  | Ratatui Frame | | Crossterm Evs |  |
|  +---------------+ +---------------+  | |  +---------------+ +---------------+  |
|                  |                    | |                  |                    |
|                  v                    | |                  v                    |
|       +---------------------+         | |       +---------------------+         |
|       |    PCM Pipeline     |         | |       |  Visualizer Widget  |         |
|       +---------------------+         | |       +---------------------+         |
+-------------------|-------------------+ +-------------------|-------------------+
                    |                                         ^
                    v                                         |
+---------------------------------------+                     |
|         Bounded Ringbuffer            |                     |
+---------------------------------------+                     |
|           Lock-Free Audio SPSC        |                     |
+-------------------|-------------------+                     |
                    |                                         |
           +--------+--------+                                |
           |                 |                                |
           v                 v                                |
+---------------------+ +-------------------------------------+ |
|     CPAL Output     | |       Independent Analysis Path     | |
|     (Speakers)      | |  +-------------------------------+  | |
+---------------------+ |  |      RustFFT Transform        |--+ |
                        |  +-------------------------------+    |
                        +---------------------------------------+
\\\

---

## 2. Core Architectural Principles

### 2.1 Audio Isolation & Real-Time Safety
- Audio callbacks running on the OS audio thread (WASAPI / CPAL) must **never** perform blocking I/O, allocate heap memory, or acquire contested mutexes.
- Audio and visualization pipelines communicate via **lock-free single-producer single-consumer (SPSC) ringbuffers**.

### 2.2 Decoupled UI Rendering
- The Terminal UI (Ratatui/Crossterm) runs on a dedicated rendering loop at a target rate (e.g. 30–60 FPS).
- Any frame drop in the terminal UI will **never** cause audio stutter or buffer underrun.

### 2.3 Explicit Ownership & Thread Boundaries
- AudioThread: Dedicated to feeding the hardware sound card.
- Worker/DecoderThread: Responsible for reading files, parsing containers, and filling PCM buffers.
- UIThread: Responsible for capturing keyboard events and drawing terminal frames.

### 2.4 Error Handling & Graceful Degradation
- All operations return structured Result<T, SonarError> types.
- Device disconnects or unreadable audio tracks are handled gracefully with diagnostics, avoiding panics.

---

## 3. Anticipated Crate Ecosystem

| Layer | Technology | Justification |
| :--- | :--- | :--- |
| **Audio Output** | cpal | Low-level cross-platform audio I/O with native WASAPI support on Windows. |
| **Audio Decoding** | symphonia | Pure-Rust, multi-format (MP3, FLAC, WAV, AAC, OGG) media decoding. |
| **FFT Analysis** | rustfft | High-performance, pure-Rust discrete Fast Fourier Transform. |
| **Terminal TUI** | ratatui + crossterm | Modern terminal UI primitives and cross-platform terminal control. |
| **Error Handling**| thiserror | Structured, zero-overhead domain error definitions. |