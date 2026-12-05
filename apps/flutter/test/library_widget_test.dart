import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:sonar_app/src/rust/bridge/dto.dart';
import 'package:sonar_app/src/services/audio_controller.dart';
import 'package:sonar_app/src/services/library_controller.dart';
import 'package:sonar_app/src/widgets/library_widget.dart';

void main() {
  group('LibraryWidget UI State Tests', () {
    late LibraryController libraryController;
    late AudioController audioController;

    setUp(() {
      libraryController = LibraryController();
      audioController = AudioController();
    });

    tearDown(() {
      libraryController.dispose();
      audioController.dispose();
    });

    Widget createTestWidget() {
      return MaterialApp(
        theme: ThemeData.dark(useMaterial3: true),
        home: Scaffold(
          body: SingleChildScrollView(
            child: LibraryWidget(
              libraryController: libraryController,
              audioController: audioController,
            ),
          ),
        ),
      );
    }

    testWidgets('Renders empty library initial state', (tester) async {
      await tester.pumpWidget(createTestWidget());

      expect(find.text('LOCAL AUDIO LIBRARY'), findsOneWidget);
      expect(find.text('Your Library is Empty'), findsOneWidget);
      expect(find.byKey(const Key('library_path_input')), findsOneWidget);
      expect(find.byKey(const Key('library_scan_button')), findsOneWidget);
      expect(find.byKey(const Key('library_search_input')), findsOneWidget);
    });

    testWidgets('Renders scanning in progress state', (tester) async {
      await tester.pumpWidget(createTestWidget());

      // Trigger scanning state
      libraryController.value = libraryController.value.copyWith(isScanning: true);
      await tester.pump();

      expect(find.byType(CircularProgressIndicator), findsWidgets);
      expect(find.text('Scanning filesystem and extracting audio metadata...'), findsOneWidget);
    });

    testWidgets('Renders scan error state', (tester) async {
      await tester.pumpWidget(createTestWidget());

      libraryController.value = libraryController.value.copyWith(
        scanError: 'Failed to access directory: Permission denied',
      );
      await tester.pump();

      expect(find.text('Failed to access directory: Permission denied'), findsOneWidget);
      expect(find.byIcon(Icons.error_outline), findsOneWidget);

      // Dismiss error
      await tester.tap(find.byIcon(Icons.close));
      await tester.pump();
      expect(find.text('Failed to access directory: Permission denied'), findsNothing);
    });

    testWidgets('Renders populated tracks, albums, and artists across tabs', (tester) async {
      final sampleTracks = [
        LibraryTrackDto(
          id: 'trk-1',
          title: 'Solar Echoes',
          artist: 'Sonar Collective',
          artistIds: ['art-1'],
          album: 'Deep Waves',
          albumId: 'alb-1',
          durationMs: BigInt.from(180000),
          trackNumber: 1,
          discNumber: 1,
          uri: 'C:/Music/01.flac',
        ),
        LibraryTrackDto(
          id: 'trk-2',
          title: 'Subsurface Glow',
          artist: 'Sonar Collective',
          artistIds: ['art-1'],
          album: 'Deep Waves',
          albumId: 'alb-1',
          durationMs: BigInt.from(240000),
          trackNumber: 2,
          discNumber: 1,
          uri: 'C:/Music/02.flac',
        ),
      ];

      final sampleAlbums = [
        LibraryAlbumDto(
          id: 'alb-1',
          title: 'Deep Waves',
          artist: 'Sonar Collective',
          artistIds: ['art-1'],
          releaseYear: 2026,
          artworkUri: null,
          trackCount: BigInt.from(2),
        ),
      ];

      final sampleArtists = [
        LibraryArtistDto(
          id: 'art-1',
          name: 'Sonar Collective',
          albumCount: BigInt.from(1),
          trackCount: BigInt.from(2),
        ),
      ];

      libraryController.value = libraryController.value.copyWith(
        tracks: sampleTracks,
        albums: sampleAlbums,
        artists: sampleArtists,
        lastScanResult: LibraryScanResultDto(
          scannedRoot: 'C:/Music',
          filesDiscovered: BigInt.from(2),
          filesExtracted: BigInt.from(2),
          extractionFailures: BigInt.from(0),
          tracksAdded: BigInt.from(2),
          tracksUpdated: BigInt.from(0),
          tracksRemoved: BigInt.from(0),
          totalTracks: BigInt.from(2),
          totalAlbums: BigInt.from(1),
          totalArtists: BigInt.from(1),
          durationMs: BigInt.from(45),
        ),
      );

      await tester.pumpWidget(createTestWidget());

      // 1. Tracks tab (default)
      expect(find.text('Solar Echoes'), findsOneWidget);
      expect(find.text('Subsurface Glow'), findsOneWidget);
      expect(find.text('03:00'), findsOneWidget); // 180000 ms
      expect(find.text('04:00'), findsOneWidget); // 240000 ms

      // 2. Switch to Albums tab
      await tester.tap(find.text('Albums (1)'));
      await tester.pump();
      expect(find.text('Deep Waves'), findsOneWidget);
      expect(find.text('Sonar Collective · 2 tracks (2026)'), findsOneWidget);

      // 3. Switch to Artists tab
      await tester.tap(find.text('Artists (1)'));
      await tester.pump();
      expect(find.text('Sonar Collective'), findsOneWidget);
      expect(find.text('1 albums · 2 tracks'), findsOneWidget);
    });

    testWidgets('Renders empty search results state', (tester) async {
      libraryController.value = libraryController.value.copyWith(
        tracks: [
          LibraryTrackDto(
            id: 'trk-1',
            title: 'Sample Track',
            artist: 'Unknown Artist',
            artistIds: [],
            album: null,
            albumId: null,
            durationMs: BigInt.from(120000),
            trackNumber: null,
            discNumber: null,
            uri: 'C:/Music/sample.wav',
          ),
        ],
        searchQuery: 'Nonexistent Track Name',
        searchResults: [],
      );

      await tester.pumpWidget(createTestWidget());

      expect(find.text('No matching tracks for "Nonexistent Track Name"'), findsOneWidget);
      expect(find.byIcon(Icons.search_off), findsOneWidget);
    });
  });
}