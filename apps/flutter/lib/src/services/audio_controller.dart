import 'dart:async';
import 'package:flutter/foundation.dart';
import '../rust/bridge/api.dart';
import '../rust/bridge/dto.dart';
import '../rust/frb_generated.dart';

/// Presentation state for the SONAR player.
class AudioPlayerState {
  final bool isInitialized;
  final String? banner;
  final PlaybackSnapshotDto? snapshot;
  final VisualizerFrameDto? visualizerFrame;
  final String? errorMessage;
  final bool isLoading;

  const AudioPlayerState({
    this.isInitialized = false,
    this.banner,
    this.snapshot,
    this.visualizerFrame,
    this.errorMessage,
    this.isLoading = false,
  });

  AudioPlayerState copyWith({
    bool? isInitialized,
    String? banner,
    PlaybackSnapshotDto? snapshot,
    VisualizerFrameDto? visualizerFrame,
    String? errorMessage,
    bool? isLoading,
    bool clearError = false,
  }) {
    return AudioPlayerState(
      isInitialized: isInitialized ?? this.isInitialized,
      banner: banner ?? this.banner,
      snapshot: snapshot ?? this.snapshot,
      visualizerFrame: visualizerFrame ?? this.visualizerFrame,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
      isLoading: isLoading ?? this.isLoading,
    );
  }
}

/// Coordinates audio engine commands and UI polling streams.
class AudioController extends ValueNotifier<AudioPlayerState> {
  Timer? _telemetryTimer;
  Timer? _visualizerTimer;
  bool _disposed = false;

  AudioController() : super(const AudioPlayerState());

  /// Initializes FRB dynamic library and starts the SONAR engine coordinator.
  Future<void> initialize() async {
    try {
      value = value.copyWith(isLoading: true, clearError: true);
      // Initialize FRB FFI bindings if not already loaded
      try {
        await RustLib.init();
      } catch (e) {
        // RustLib may already be initialized in test or hot restart environments
      }

      final bannerStr = bridgeVersion();
      bridgeInit();

      final initialSnapshot = bridgeGetSnapshot();
      final initialVisualizer = bridgeGetVisualizerFrame();

      value = value.copyWith(
        isInitialized: true,
        banner: bannerStr,
        snapshot: initialSnapshot,
        visualizerFrame: initialVisualizer,
        isLoading: false,
      );

      _startTimers();
    } catch (e, stack) {
      debugPrint('Engine init error: $e\n$stack');
      value = value.copyWith(
        isInitialized: false,
        isLoading: false,
        errorMessage: 'Failed to initialize SONAR audio engine: $e',
      );
    }
  }

  void _startTimers() {
    _telemetryTimer?.cancel();
    _visualizerTimer?.cancel();

    // 10 Hz telemetry polling (every 100ms)
    _telemetryTimer = Timer.periodic(const Duration(milliseconds: 100), (_) {
      if (_disposed || !value.isInitialized) return;
      try {
        final snap = bridgeGetSnapshot();
        value = value.copyWith(snapshot: snap);
      } catch (e) {
        debugPrint('Telemetry poll error: $e');
      }
    });

    // 30 Hz spectrum visualizer polling (every ~33ms)
    _visualizerTimer = Timer.periodic(const Duration(milliseconds: 33), (_) {
      if (_disposed || !value.isInitialized) return;
      try {
        final frame = bridgeGetVisualizerFrame();
        value = value.copyWith(visualizerFrame: frame);
      } catch (e) {
        debugPrint('Visualizer poll error: $e');
      }
    });
  }

  /// Loads an audio file from the specified local path.
  Future<void> loadFile(String path) async {
    if (path.trim().isEmpty) return;
    try {
      value = value.copyWith(isLoading: true, clearError: true);
      final snapshot = await bridgeLoadFile(path: path);
      value = value.copyWith(
        snapshot: snapshot,
        isLoading: false,
        clearError: true,
      );
    } catch (e) {
      value = value.copyWith(
        isLoading: false,
        errorMessage: 'Failed to load "$path": $e',
      );
    }
  }

  /// Starts or resumes playback.
  Future<void> play() async {
    try {
      await bridgePlay();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Playback error: $e');
    }
  }

  /// Pauses playback.
  Future<void> pause() async {
    try {
      await bridgePause();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Pause error: $e');
    }
  }

  /// Toggles between play and pause.
  Future<void> togglePlayPause() async {
    try {
      await bridgeTogglePlayPause();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Play/Pause toggle error: $e');
    }
  }

  /// Stops playback.
  Future<void> stop() async {
    try {
      await bridgeStop();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Stop error: $e');
    }
  }

  /// Sets playback volume (0.0 to 1.0).
  Future<void> setVolume(double volume) async {
    try {
      await bridgeSetVolume(volume: volume);
    } catch (e) {
      value = value.copyWith(errorMessage: 'Volume change error: $e');
    }
  }

  /// Toggles mute.
  Future<void> toggleMute() async {
    try {
      await bridgeToggleMute();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Mute toggle error: $e');
    }
  }

  /// Clears the active error message.
    /// Immediately fetches an instantaneous snapshot without waiting for the next timer cycle.
  void refreshSnapshot() {
    if (_disposed || !value.isInitialized) return;
    try {
      final snap = bridgeGetSnapshot();
      value = value.copyWith(snapshot: snap);
    } catch (e) {
      debugPrint('Manual snapshot refresh error: $e');
    }
  }

  void clearError() {
    value = value.copyWith(clearError: true);
  }

  @override
  void dispose() {
    _disposed = true;
    _telemetryTimer?.cancel();
    _visualizerTimer?.cancel();
    try {
      bridgeShutdown();
    } catch (_) {}
    super.dispose();
  }
}