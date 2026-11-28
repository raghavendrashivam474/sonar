//! # SONAR — Dedicated Audio Decoder Background Worker
//!
//! Manages incremental audio decoding on a dedicated worker thread, feeding
//! adapted PCM chunks into the bounded lock-free SPSC ring buffer without
//! blocking or stalling the real-time audio callback.

use crate::decoder::{AudioDecoder, DecoderError, FileDecoder, PcmFormat};
use crate::pipeline::adapter::PcmAdapter;
use crate::pipeline::ring_buffer::PcmProducer;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

enum WorkerSignal {
    Stop,
}

/// Handle to a running background decoder worker thread.
pub struct DecoderWorker {
    join_handle: Option<JoinHandle<()>>,
    signal_tx: Sender<WorkerSignal>,
    is_cancelled: Arc<AtomicBool>,
}

impl DecoderWorker {
    /// Spawns a new decoder worker reading from `file_path`, adapting PCM chunks
    /// to `target_format`, and pushing samples into `producer`.
    pub fn spawn_file(
        file_path: &Path,
        target_format: PcmFormat,
        producer: PcmProducer,
        mono_analysis_tx: Option<SyncSender<Vec<f32>>>,
    ) -> Result<(Self, crate::decoder::AudioFileMetadata), DecoderError> {
        let decoder = FileDecoder::open(file_path)?;
        let metadata = decoder.metadata().clone();
        let (worker, _) =
            Self::spawn_custom(Box::new(decoder), target_format, producer, mono_analysis_tx);
        Ok((worker, metadata))
    }

    /// Spawns a decoder worker using an arbitrary `AudioDecoder` trait implementation.
    pub fn spawn_custom(
        mut decoder: Box<dyn AudioDecoder + Send>,
        target_format: PcmFormat,
        mut producer: PcmProducer,
        mono_analysis_tx: Option<SyncSender<Vec<f32>>>,
    ) -> (Self, Arc<AtomicBool>) {
        let (signal_tx, signal_rx) = mpsc::channel::<WorkerSignal>();
        let is_cancelled = Arc::new(AtomicBool::new(false));
        let cancel_flag = Arc::clone(&is_cancelled);

        let handle = thread::Builder::new()
            .name("sonar-decoder-worker".to_string())
            .spawn(move || {
                let mut adapter = PcmAdapter::new(target_format);
                let mut pcm_scratch = Vec::new();
                let mut mono_scratch = Vec::new();

                loop {
                    if cancel_flag.load(Ordering::Acquire) {
                        break;
                    }
                    if let Ok(WorkerSignal::Stop) = signal_rx.try_recv() {
                        break;
                    }

                    match decoder.next_chunk() {
                        Ok(Some(chunk)) => {
                            let send_mono = mono_analysis_tx.is_some();
                            let mono_opt = if send_mono {
                                Some(&mut mono_scratch)
                            } else {
                                None
                            };

                            adapter.adapt_chunk(&chunk, &mut pcm_scratch, mono_opt);

                            if let Some(ref tx) = mono_analysis_tx {
                                if !mono_scratch.is_empty() {
                                    let _ = tx.try_send(mono_scratch.clone());
                                }
                            }

                            // Write adapted samples with backpressure check
                            let mut offset = 0;
                            while offset < pcm_scratch.len() {
                                if cancel_flag.load(Ordering::Acquire) {
                                    return;
                                }
                                let written = producer.write_samples(&pcm_scratch[offset..]);
                                offset += written;
                                if offset < pcm_scratch.len() {
                                    // Bounded ring buffer full; brief sleep to allow consumer drain
                                    thread::sleep(Duration::from_millis(5));
                                }
                            }
                        }
                        Ok(None) => {
                            // Authoritative EOF reached
                            producer.mark_eof();
                            break;
                        }
                        Err(e) => {
                            log::error!(target: "sonar::decoder", "Decoder worker error: {e}");
                            producer.mark_eof();
                            break;
                        }
                    }
                }
            })
            .expect("Failed to spawn decoder worker thread");

        (
            Self {
                join_handle: Some(handle),
                signal_tx,
                is_cancelled: Arc::clone(&is_cancelled),
            },
            is_cancelled,
        )
    }

    /// Stops the worker thread safely and waits for it to terminate.
    pub fn stop(&mut self) {
        self.is_cancelled.store(true, Ordering::Release);
        let _ = self.signal_tx.send(WorkerSignal::Stop);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for DecoderWorker {
    fn drop(&mut self) {
        self.stop();
    }
}
