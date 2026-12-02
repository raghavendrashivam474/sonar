import 'dart:typed_data';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:sonar_app/src/rust/bridge/dto.dart';
import 'package:sonar_app/src/widgets/file_selector_widget.dart';
import 'package:sonar_app/src/widgets/playback_controls_widget.dart';
import 'package:sonar_app/src/widgets/track_info_widget.dart';
import 'package:sonar_app/src/widgets/visualizer_widget.dart';

void main() {
  group('Widget Tests', () {
    testWidgets('TrackInfoWidget renders empty and active states', (tester) async {
      // 1. Empty state
      await tester.pumpWidget(
        const MaterialApp(
          home: Scaffold(
            body: TrackInfoWidget(snapshot: null),
          ),
        ),
      );

      expect(find.text('No Track Loaded'), findsOneWidget);
      expect(find.text('00:00'), findsNWidgets(2));

      // 2. Populated state
      final snapshot = PlaybackSnapshotDto(
        state: 'Playing',
        currentTrack: TrackDto(
          id: 'test.wav',
          title: 'Sine 440 Hz',
          artist: 'Sonar Engine',
          album: 'Test Suite',
          durationMs: BigInt.from(5000),
          uri: 'test.wav',
          providerId: 'local',
        ),
        elapsedMs: BigInt.from(2500),
        totalDurationMs: BigInt.from(5000),
        volume: 0.75,
        isMuted: false,
        deviceName: 'Default Speakers',
        underrunCount: BigInt.zero,
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: TrackInfoWidget(snapshot: snapshot),
          ),
        ),
      );

      expect(find.text('Sine 440 Hz'), findsOneWidget);
      expect(find.text('Sonar Engine • Test Suite'), findsOneWidget);
      expect(find.text('Playing'), findsOneWidget);
      expect(find.text('00:02'), findsOneWidget);
      expect(find.text('00:05'), findsOneWidget);
      expect(find.text('Device: Default Speakers'), findsOneWidget);
    });

    testWidgets('PlaybackControlsWidget handles callbacks', (tester) async {
      bool playPauseCalled = false;
      bool stopCalled = false;
      bool muteCalled = false;
      bool volumeChanged = false;

      final snapshot = PlaybackSnapshotDto(
        state: 'Paused',
        currentTrack: null,
        elapsedMs: BigInt.zero,
        totalDurationMs: null,
        volume: 0.6,
        isMuted: false,
        deviceName: 'Speakers',
        underrunCount: BigInt.zero,
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: PlaybackControlsWidget(
              snapshot: snapshot,
              onTogglePlayPause: () => playPauseCalled = true,
              onStop: () => stopCalled = true,
              onVolumeChanged: (_) => volumeChanged = true,
              onToggleMute: () => muteCalled = true,
            ),
          ),
        ),
      );

      expect(find.byIcon(Icons.play_arrow), findsOneWidget);
      expect(find.byIcon(Icons.stop), findsOneWidget);
      expect(find.byIcon(Icons.volume_up), findsOneWidget);
      expect(find.text('60%'), findsOneWidget);

      await tester.tap(find.byIcon(Icons.play_arrow));
      expect(playPauseCalled, isTrue);

      await tester.tap(find.byIcon(Icons.stop));
      expect(stopCalled, isTrue);

      await tester.tap(find.byIcon(Icons.volume_up));
      expect(muteCalled, isTrue);

      await tester.tap(find.byType(Slider));
      expect(volumeChanged, isTrue);
    });

    testWidgets('VisualizerWidget renders custom spectrum canvas', (tester) async {
      final frame = VisualizerFrameDto(
        magnitudes: Float32List.fromList(List.filled(24, 0.4)),
        timestampMs: BigInt.from(42),
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: VisualizerWidget(frame: frame),
          ),
        ),
      );

      expect(find.text('Spectrum Analyzer'), findsOneWidget);
      expect(find.text('24 Logarithmic Bands (Rust Real-Time FFT)'), findsOneWidget);
      expect(find.byType(CustomPaint), findsWidgets);
    });

    testWidgets('FileSelectorWidget triggers file load and fixture click', (tester) async {
      String? loadedPath;

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: FileSelectorWidget(
              onLoadFile: (path) async => loadedPath = path,
              isLoading: false,
            ),
          ),
        ),
      );

      expect(find.text('Load Audio Source'), findsOneWidget);
      expect(find.text('Sine Wave 440 Hz (WAV)'), findsOneWidget);

      // Tap fixture chip
      await tester.tap(find.text('Sine Wave 440 Hz (WAV)'));
      expect(loadedPath, equals('assets/audio/tone_440hz_sine.wav'));
    });
  });
}