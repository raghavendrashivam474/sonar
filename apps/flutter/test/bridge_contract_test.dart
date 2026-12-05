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

    test('QueueEntryDto and QueueSnapshotDto instantiate and hold queue values', () {
      final entry = QueueEntryDto(
        id: '550e8400-e29b-41d4-a716-446655440000',
        trackId: 'trk-001',
        title: 'Queue Track Title',
        artist: 'Queue Artist',
        album: 'Queue Album',
        durationMs: BigInt.from(180000),
        uri: 'C:/audio/queue.wav',
        position: BigInt.zero,
        isCurrent: true,
      );

      expect(entry.id, equals('550e8400-e29b-41d4-a716-446655440000'));
      expect(entry.trackId, equals('trk-001'));
      expect(entry.title, equals('Queue Track Title'));
      expect(entry.artist, equals('Queue Artist'));
      expect(entry.album, equals('Queue Album'));
      expect(entry.durationMs, equals(BigInt.from(180000)));
      expect(entry.position, equals(BigInt.zero));
      expect(entry.isCurrent, isTrue);

      final queueSnapshot = QueueSnapshotDto(
        entries: [entry],
        currentEntryId: '550e8400-e29b-41d4-a716-446655440000',
        currentIndex: BigInt.zero,
        canAdvance: false,
        canRetreat: false,
        totalTracks: BigInt.from(1),
      );

      expect(queueSnapshot.entries.length, equals(1));
      expect(queueSnapshot.currentEntryId, equals('550e8400-e29b-41d4-a716-446655440000'));
      expect(queueSnapshot.currentIndex, equals(BigInt.zero));
      expect(queueSnapshot.canAdvance, isFalse);
      expect(queueSnapshot.canRetreat, isFalse);
      expect(queueSnapshot.totalTracks, equals(BigInt.from(1)));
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