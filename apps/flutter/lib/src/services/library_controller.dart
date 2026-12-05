import 'package:flutter/foundation.dart';
import '../rust/bridge/api.dart';
import '../rust/bridge/dto.dart';
import 'audio_controller.dart';

/// Presentation state for the local audio library.
class LibraryState {
  final bool isScanning;
  final LibraryScanResultDto? lastScanResult;
  final String? scanError;
  final List<LibraryTrackDto> tracks;
  final List<LibraryAlbumDto> albums;
  final List<LibraryArtistDto> artists;
  final String searchQuery;
  final List<LibraryTrackDto> searchResults;
  final int selectedTabIndex;

  const LibraryState({
    this.isScanning = false,
    this.lastScanResult,
    this.scanError,
    this.tracks = const [],
    this.albums = const [],
    this.artists = const [],
    this.searchQuery = '',
    this.searchResults = const [],
    this.selectedTabIndex = 0,
  });

  bool get isEmpty => tracks.isEmpty && albums.isEmpty && artists.isEmpty;
  bool get isSearching => searchQuery.trim().isNotEmpty;
  List<LibraryTrackDto> get displayTracks => isSearching ? searchResults : tracks;

  LibraryState copyWith({
    bool? isScanning,
    LibraryScanResultDto? lastScanResult,
    String? scanError,
    List<LibraryTrackDto>? tracks,
    List<LibraryAlbumDto>? albums,
    List<LibraryArtistDto>? artists,
    String? searchQuery,
    List<LibraryTrackDto>? searchResults,
    int? selectedTabIndex,
    bool clearScanError = false,
  }) {
    return LibraryState(
      isScanning: isScanning ?? this.isScanning,
      lastScanResult: lastScanResult ?? this.lastScanResult,
      scanError: clearScanError ? null : (scanError ?? this.scanError),
      tracks: tracks ?? this.tracks,
      albums: albums ?? this.albums,
      artists: artists ?? this.artists,
      searchQuery: searchQuery ?? this.searchQuery,
      searchResults: searchResults ?? this.searchResults,
      selectedTabIndex: selectedTabIndex ?? this.selectedTabIndex,
    );
  }
}

/// Service controller managing library scanning, browsing, and search.
class LibraryController extends ValueNotifier<LibraryState> {
  LibraryController() : super(const LibraryState());

  /// Sets the active browsing tab (0: Tracks, 1: Albums, 2: Artists).
  void setTabIndex(int index) {
    value = value.copyWith(selectedTabIndex: index);
  }

  /// Refreshes all cached library entities from the backend.
  Future<void> refresh() async {
    if (kIsWeb) return;
    try {
      final tracks = await bridgeGetLibraryTracks();
      final albums = await bridgeGetLibraryAlbums();
      final artists = await bridgeGetLibraryArtists();
      List<LibraryTrackDto> searchResults = value.searchResults;
      if (value.isSearching) {
        searchResults = await bridgeSearchLibrary(query: value.searchQuery);
      }
      value = value.copyWith(
        tracks: tracks,
        albums: albums,
        artists: artists,
        searchResults: searchResults,
      );
    } catch (e) {
      debugPrint('Failed to refresh library: $e');
    }
  }

  /// Triggers a directory scan and updates the index upon completion.
  Future<void> scanDirectory(String path) async {
    final trimmed = path.trim();
    if (trimmed.isEmpty || value.isScanning) return;
    if (kIsWeb) {
      value = value.copyWith(
        scanError: 'Filesystem directory scanning requires a native desktop environment.',
      );
      return;
    }
    value = value.copyWith(isScanning: true, clearScanError: true);
    try {
      final result = await bridgeScanDirectory(path: trimmed);
      final tracks = await bridgeGetLibraryTracks();
      final albums = await bridgeGetLibraryAlbums();
      final artists = await bridgeGetLibraryArtists();
      value = value.copyWith(
        isScanning: false,
        lastScanResult: result,
        tracks: tracks,
        albums: albums,
        artists: artists,
        searchQuery: '',
        searchResults: const [],
      );
    } catch (e) {
      value = value.copyWith(
        isScanning: false,
        scanError: 'Scan failed: $e',
      );
    }
  }

  /// Updates the active search query and fetches ranked results.
  Future<void> search(String query) async {
    final trimmed = query.trim();
    if (trimmed.isEmpty) {
      value = value.copyWith(searchQuery: '', searchResults: const []);
      return;
    }
    if (kIsWeb) {
      value = value.copyWith(searchQuery: query);
      return;
    }
    try {
      final results = await bridgeSearchLibrary(query: trimmed);
      value = value.copyWith(
        searchQuery: query,
        searchResults: results,
      );
    } catch (e) {
      debugPrint('Library search error: $e');
    }
  }

  /// Clears the active search query.
  void clearSearch() {
    value = value.copyWith(searchQuery: '', searchResults: const []);
  }

  /// Replaces active playback queue with a single track and starts playback.
  Future<void> playTrack(String trackId, AudioController audioController) async {
    if (kIsWeb) return;
    try {
      await bridgePlayTrack(trackId: trackId);
      audioController.refreshSnapshot();
    } catch (e) {
      debugPrint('Error playing track: $e');
    }
  }

  /// Replaces active playback queue with an entire album and starts playback with track 1.
  Future<void> playAlbum(String albumId, AudioController audioController) async {
    if (kIsWeb) return;
    try {
      await bridgePlayAlbum(albumId: albumId);
      audioController.refreshSnapshot();
    } catch (e) {
      debugPrint('Error playing album: $e');
    }
  }

  /// Appends a track to the active playback queue.
  Future<void> addTrackToQueue(String trackId, AudioController audioController) async {
    if (kIsWeb) return;
    try {
      await bridgeAddTrackToQueue(trackId: trackId);
      audioController.refreshSnapshot();
    } catch (e) {
      debugPrint('Error adding track to queue: $e');
    }
  }

  /// Appends all tracks in an album to the active playback queue.
  Future<void> addAlbumToQueue(String albumId, AudioController audioController) async {
    if (kIsWeb) return;
    try {
      await bridgeAddAlbumToQueue(albumId: albumId);
      audioController.refreshSnapshot();
    } catch (e) {
      debugPrint('Error adding album to queue: $e');
    }
  }

  /// Clears any cached scan error message.
  void clearScanError() {
    value = value.copyWith(clearScanError: true);
  }
}
