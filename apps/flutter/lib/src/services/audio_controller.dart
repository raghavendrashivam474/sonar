import 'dart:async';
import 'package:flutter/foundation.dart';
import '../rust/bridge/api.dart';
import '../rust/bridge/dto.dart';
import '../rust/frb_generated.dart';

/// Presentation state for the SONAR player.
class AudioPlayerState {
  final bool isInitialized;
  final bool isWebPlatform;
  final String? banner;
  final PlaybackSnapshotDto? snapshot;
  final VisualizerFrameDto? visualizerFrame;
  final String? errorMessage;
  final bool isLoading;

  const AudioPlayerState({
    this.isInitialized = false,
    this.isWebPlatform = false,
    this.banner,
    this.snapshot,
    this.visualizerFrame,
    this.errorMessage,
    this.isLoading = false,
  });

  AudioPlayerState copyWith({
    bool? isInitialized,
    bool? isWebPlatform,
    String? banner,
    PlaybackSnapshotDto? snapshot,
    VisualizerFrameDto? visualizerFrame,
    String? errorMessage,
    bool? isLoading,
    bool clearError = false,
  }) {
    return AudioPlayerState(
      isInitialized: isInitialized ?? this.isInitialized,
      isWebPlatform: isWebPlatform ?? this.isWebPlatform,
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
    value = value.copyWith(isLoading: true, clearError: true);

    // Handle Flutter Web platform boundary: native audio engine and FFI are unavailable
    if (kIsWeb) {
      value = value.copyWith(
        isInitialized: false,
        isWebPlatform: true,
        isLoading: false,
        banner: 'SONAR Web Preview (Native Audio Engine unavailable in browser sandbox)',
      );
      return;
    }

    try {
      // Initialize FRB FFI bindings on native platform
      await RustLib.init();
      final bannerStr = bridgeVersion();
      bridgeInit();
      final initialSnapshot = bridgeGetSnapshot();
      final initialVisualizer = bridgeGetVisualizerFrame();

      value = value.copyWith(
        isInitialized: true,
        isWebPlatform: false,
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
    if (kIsWeb || !value.isInitialized) {
      value = value.copyWith(
        errorMessage: 'Local audio file loading requires a native desktop environment.',
      );
      return;
    }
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
    if (kIsWeb || !value.isInitialized) {
      value = value.copyWith(errorMessage: 'Playback requires native audio hardware.');
      return;
    }
    try {
      await bridgePlay();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Playback error: $e');
    }
  }

  /// Pauses playback.
  Future<void> pause() async {
    if (kIsWeb || !value.isInitialized) return;
    try {
      await bridgePause();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Pause error: $e');
    }
  }

  /// Toggles between play and pause.
  Future<void> togglePlayPause() async {
    if (kIsWeb || !value.isInitialized) {
      value = value.copyWith(errorMessage: 'Playback requires native audio hardware.');
      return;
    }
    try {
      await bridgeTogglePlayPause();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Play/Pause toggle error: $e');
    }
  }

  /// Stops playback.
  Future<void> stop() async {
    if (kIsWeb || !value.isInitialized) return;
    try {
      await bridgeStop();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Stop error: $e');
    }
  }

  /// Sets playback volume (0.0 to 1.0).
  Future<void> setVolume(double volume) async {
    if (kIsWeb || !value.isInitialized) return;
    try {
      await bridgeSetVolume(volume: volume);
    } catch (e) {
      value = value.copyWith(errorMessage: 'Volume change error: $e');
    }
  }

  /// Toggles mute.
  Future<void> toggleMute() async {
    if (kIsWeb || !value.isInitialized) return;
    try {
      await bridgeToggleMute();
    } catch (e) {
      value = value.copyWith(errorMessage: 'Mute toggle error: $e');
    }
  }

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

  /// Clears the active error message.
  void clearError() {
    value = value.copyWith(clearError: true);
  }

  @override
  void dispose() {
    _disposed = true;
    _telemetryTimer?.cancel();
    _visualizerTimer?.cancel();
    if (!kIsWeb && value.isInitialized) {
      try {
        bridgeShutdown();
      } catch (_) {}
    }
    super.dispose();
  }
}
