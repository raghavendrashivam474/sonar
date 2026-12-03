import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:sonar_app/src/rust/bridge/dto.dart';

void main() {
  group('DTO Contract Tests', () {
    test('TrackDto instantiates and holds values correctly', () {
      final track = TrackDto(
        id: 'C:/audio/test.flac',
        title: 'Test Song',
        artist: 'Test Artist',
        album: 'Test Album',
        durationMs: BigInt.from(1411000),
        uri: 'C:/audio/test.flac',
        providerId: 'local',
      );

      expect(track.id, equals('C:/audio/test.flac'));
      expect(track.title, equals('Test Song'));
      expect(track.artist, equals('Test Artist'));
      expect(track.album, equals('Test Album'));
      expect(track.durationMs, equals(BigInt.from(1411000)));
      expect(track.providerId, equals('local'));
    });

    test('PlaybackSnapshotDto instantiates and holds snapshot values', () {
      final snapshot = PlaybackSnapshotDto(
        state: 'Ready',
        currentTrack: null,
        elapsedMs: BigInt.zero,
        totalDurationMs: null,
        volume: 0.8,
        isMuted: false,
        deviceName: 'Speakers',
        underrunCount: BigInt.zero,
      );

      expect(snapshot.state, equals('Ready'));
      expect(snapshot.currentTrack, isNull);
      expect(snapshot.elapsedMs, equals(BigInt.zero));
      expect(snapshot.volume, closeTo(0.8, 0.001));
      expect(snapshot.isMuted, isFalse);
      expect(snapshot.deviceName, equals('Speakers'));
    });

    test('VisualizerFrameDto holds 24-bin spectrum data and timestamp', () {
      final mags = Float32List.fromList(List.filled(24, 0.5));
      final frame = VisualizerFrameDto(
        magnitudes: mags,
        timestampMs: BigInt.from(100),
      );

      expect(frame.magnitudes.length, equals(24));
      expect(frame.magnitudes[0], closeTo(0.5, 0.001));
      expect(frame.magnitudes[23], closeTo(0.5, 0.001));
      expect(frame.timestampMs, equals(BigInt.from(100)));
    });
  });
}
