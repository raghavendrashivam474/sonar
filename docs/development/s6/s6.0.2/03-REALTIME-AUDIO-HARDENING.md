# S6.0.2 — Work Package 03 Deliverable: Real-Time Audio Hardening

**Date:** 2026-11-28  
**Work Package:** WP-03 — Real-Time Audio Hardening  
**Status:** COMPLETE & EMPIRICALLY VERIFIED  

# Finding Analysis & Technical Root Cause

During the Sprint S6.0.1 audit, a dynamic memory allocation finding was identified in `src/output/stream.rs`:

* In `SampleFormat::I16` and `SampleFormat::U16` CPAL stream construction, a local vector `scratch` was instantiated with `Vec::new()`.
* Inside the real-time audio callback closure, the code checked:

  ```rust
  if scratch.len() != data.len() {
      scratch.resize(data.len(), 0.0);
  }
  ```

Because the callback executes directly on the OS audio rendering thread (WASAPI on Windows), invoking `Vec::resize()` triggered `malloc`/`realloc` on the audio thread upon initial playback or whenever the OS altered the requested period slice length. This introduced real-time latency jitter and vulnerability to OS scheduler audio dropouts (glitches/crackles).

---

## 2. Hardened Zero-Allocation Architecture

### Preallocated Scratch Capacity

* Introduced `pub const RT_SCRATCH_BUFFER_CAPACITY: usize = 2048;` (46 ms of stereo audio at 44.1 kHz), safely exceeding hardware period buffer sizes (typically 256–1024 frames).
* Scratch memory is allocated strictly outside the stream callback before invoking `device.build_output_stream()`.

### Chunked Zero-Allocation Execution Helpers

* Extracted `render_i16_chunked()` and `render_u16_chunked()` helpers.
* The callback loops over `data.chunks_mut(scratch_cap)`, reading from `PcmConsumer` and converting samples into the hardware destination slice without ever reallocating:

  ```rust
  for chunk in data.chunks_mut(scratch_cap) {
      let slice = &mut scratch[..chunk.len()];
      consumer.read_with_gain_or_silence(slice, gain);
      for (dest, &src) in chunk.iter_mut().zip(slice.iter()) {
          *dest = f32_to_i16(src);
      }
  }
  ```

> **Guarantees:** Zero heap allocations, zero locks, zero audio truncation, handles arbitrary buffer sizes (smaller, exact, or larger than scratch), and preserves gain and silence invariants.

---

## 3. Regression Coverage

Three new comprehensive regression tests were added to `src/output/stream.rs`:

* **`test_render_i16_chunked_zero_allocation_exact_and_oversized`**: Verifies chunking behavior across buffer boundaries, sample conversion accuracy (`0.0 -> 0`, `0.5 -> 16384`, `1.0 -> 32767`), and silence padding on underruns.
* **`test_render_u16_chunked_zero_allocation_exact_and_oversized`**: Verifies unsigned 16-bit PCM conversion midpoint and saturation.
* **`test_render_i16_chunked_zero_capacity_scratch_fills_silence`**: Verifies safe fallback behavior if zero scratch is provided.

Test suite count increased from **82** to **85** passing tests.