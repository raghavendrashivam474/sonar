import 'package:flutter/material.dart';
import '../rust/bridge/dto.dart';
import '../services/audio_controller.dart';
import '../services/library_controller.dart';

/// Full-featured desktop library browsing experience.
class LibraryWidget extends StatefulWidget {
  final LibraryController libraryController;
  final AudioController audioController;

  const LibraryWidget({
    super.key,
    required this.libraryController,
    required this.audioController,
  });

  @override
  State<LibraryWidget> createState() => _LibraryWidgetState();
}

class _LibraryWidgetState extends State<LibraryWidget> {
  final TextEditingController _pathController = TextEditingController();
  final TextEditingController _searchController = TextEditingController();

  @override
  void dispose() {
    _pathController.dispose();
    _searchController.dispose();
    super.dispose();
  }

  String _formatDuration(int ms) {
    if (ms <= 0) return '--:--';
    final totalSec = ms ~/ 1000;
    final min = totalSec ~/ 60;
    final sec = totalSec % 60;
    return '${min.toString().padLeft(2, '0')}:${sec.toString().padLeft(2, '0')}';
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return ValueListenableBuilder<LibraryState>(
      valueListenable: widget.libraryController,
      builder: (context, state, _) {
        return Card(
          elevation: 2,
          clipBehavior: Clip.antiAlias,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              // Header: Directory Scanner & Status
              Container(
                padding: const EdgeInsets.all(12.0),
                color: theme.colorScheme.surfaceContainerHighest.withValues(alpha: 0.3),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        const Icon(Icons.folder_open, size: 20),
                        const SizedBox(width: 8),
                        Text(
                          'LOCAL AUDIO LIBRARY',
                          style: theme.textTheme.labelLarge?.copyWith(
                            fontWeight: FontWeight.bold,
                            letterSpacing: 1.1,
                          ),
                        ),
                        const Spacer(),
                        if (state.lastScanResult != null)
                          Text(
                            '${state.tracks.length} tracks · ${state.albums.length} albums · ${state.artists.length} artists',
                            style: theme.textTheme.bodySmall?.copyWith(
                              color: theme.colorScheme.outline,
                            ),
                          ),
                      ],
                    ),
                    const SizedBox(height: 8),
                    Row(
                      children: [
                        Expanded(
                          child: TextField(
                            key: const Key('library_path_input'),
                            controller: _pathController,
                            decoration: InputDecoration(
                              hintText: 'Enter local music folder path (e.g. C:\\Music or tests/fixtures)',
                              isDense: true,
                              border: const OutlineInputBorder(),
                              contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 10),
                              suffixIcon: _pathController.text.isNotEmpty
                                  ? IconButton(
                                      icon: const Icon(Icons.clear, size: 18),
                                      onPressed: () {
                                        _pathController.clear();
                                        setState(() {});
                                      },
                                    )
                                  : null,
                            ),
                            onChanged: (_) => setState(() {}),
                            onSubmitted: (val) => widget.libraryController.scanDirectory(val),
                          ),
                        ),
                        const SizedBox(width: 8),
                        ElevatedButton.icon(
                          key: const Key('library_scan_button'),
                          onPressed: state.isScanning
                              ? null
                              : () => widget.libraryController.scanDirectory(_pathController.text),
                          icon: state.isScanning
                              ? const SizedBox(
                                  width: 16,
                                  height: 16,
                                  child: CircularProgressIndicator(strokeWidth: 2),
                                )
                              : const Icon(Icons.sync, size: 18),
                          label: Text(state.isScanning ? 'Scanning...' : 'Scan Folder'),
                        ),
                      ],
                    ),
                    if (state.scanError != null) ...[
                      const SizedBox(height: 8),
                      Container(
                        padding: const EdgeInsets.all(8.0),
                        decoration: BoxDecoration(
                          color: theme.colorScheme.errorContainer,
                          borderRadius: BorderRadius.circular(4),
                        ),
                        child: Row(
                          children: [
                            Icon(Icons.error_outline, size: 16, color: theme.colorScheme.onErrorContainer),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                state.scanError!,
                                style: TextStyle(color: theme.colorScheme.onErrorContainer, fontSize: 12),
                              ),
                            ),
                            IconButton(
                              icon: const Icon(Icons.close, size: 16),
                              padding: EdgeInsets.zero,
                              constraints: const BoxConstraints(),
                              onPressed: widget.libraryController.clearScanError,
                            ),
                          ],
                        ),
                      ),
                    ],
                    if (state.lastScanResult != null && !state.isScanning) ...[
                      const SizedBox(height: 4),
                      Text(
                        'Scan complete: ${state.lastScanResult!.filesDiscovered} discovered, '
                        '${state.lastScanResult!.filesExtracted} parsed in ${state.lastScanResult!.durationMs}ms',
                        style: theme.textTheme.bodySmall?.copyWith(color: Colors.teal),
                      ),
                    ],
                  ],
                ),
              ),

              // Search Bar & Tab Bar
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 12, 12, 0),
                child: Row(
                  children: [
                    Expanded(
                      flex: 3,
                      child: SegmentedButton<int>(
                        segments: [
                          ButtonSegment<int>(
                            value: 0,
                            icon: const Icon(Icons.music_note, size: 16),
                            label: Text('Tracks (${state.tracks.length})'),
                          ),
                          ButtonSegment<int>(
                            value: 1,
                            icon: const Icon(Icons.album, size: 16),
                            label: Text('Albums (${state.albums.length})'),
                          ),
                          ButtonSegment<int>(
                            value: 2,
                            icon: const Icon(Icons.person, size: 16),
                            label: Text('Artists (${state.artists.length})'),
                          ),
                        ],
                        selected: {state.selectedTabIndex},
                        onSelectionChanged: (set) => widget.libraryController.setTabIndex(set.first),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      flex: 2,
                      child: TextField(
                        key: const Key('library_search_input'),
                        controller: _searchController,
                        decoration: InputDecoration(
                          hintText: 'Search title, artist, album...',
                          prefixIcon: const Icon(Icons.search, size: 18),
                          isDense: true,
                          border: const OutlineInputBorder(),
                          contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                          suffixIcon: state.isSearching
                              ? IconButton(
                                  icon: const Icon(Icons.clear, size: 18),
                                  onPressed: () {
                                    _searchController.clear();
                                    widget.libraryController.clearSearch();
                                  },
                                )
                              : null,
                        ),
                        onChanged: (val) => widget.libraryController.search(val),
                      ),
                    ),
                  ],
                ),
              ),

              const Divider(height: 24),

              // Content View based on Tab and State
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 180, maxHeight: 360),
                child: _buildTabContent(context, state),
              ),
            ],
          ),
        );
      },
    );
  }

  Widget _buildTabContent(BuildContext context, LibraryState state) {
    if (state.isScanning) {
      return const Center(
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            CircularProgressIndicator(),
            SizedBox(height: 12),
            Text('Scanning filesystem and extracting audio metadata...'),
          ],
        ),
      );
    }

    if (state.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24.0),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Icon(Icons.library_music_outlined, size: 48, color: Theme.of(context).colorScheme.outline),
              const SizedBox(height: 12),
              const Text(
                'Your Library is Empty',
                style: TextStyle(fontWeight: FontWeight.bold, fontSize: 16),
              ),
              const SizedBox(height: 4),
              const Text(
                'Enter a local directory path above and click "Scan Folder" to discover audio files.',
                textAlign: TextAlign.center,
              ),
            ],
          ),
        ),
      );
    }

    if (state.isSearching && state.searchResults.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24.0),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Icon(Icons.search_off, size: 40, color: Theme.of(context).colorScheme.outline),
              const SizedBox(height: 8),
              Text('No matching tracks for "${state.searchQuery}"'),
            ],
          ),
        ),
      );
    }

    switch (state.selectedTabIndex) {
      case 0:
        return _buildTracksList(state.displayTracks);
      case 1:
        return _buildAlbumsGrid(state.albums);
      case 2:
        return _buildArtistsList(state.artists);
      default:
        return _buildTracksList(state.displayTracks);
    }
  }

  Widget _buildTracksList(List<LibraryTrackDto> tracks) {
    return ListView.builder(
      itemCount: tracks.length,
      itemBuilder: (context, index) {
        final track = tracks[index];
        return ListTile(
          dense: true,
          leading: CircleAvatar(
            radius: 14,
            backgroundColor: Theme.of(context).colorScheme.primaryContainer,
            child: Text(
              '${track.trackNumber ?? (index + 1)}',
              style: TextStyle(
                fontSize: 11,
                fontWeight: FontWeight.bold,
                color: Theme.of(context).colorScheme.onPrimaryContainer,
              ),
            ),
          ),
          title: Text(
            track.title,
            style: const TextStyle(fontWeight: FontWeight.w600),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          subtitle: Text(
            '${track.artist}${track.album != null ? ' · ${track.album}' : ''}',
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontSize: 12),
          ),
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                _formatDuration(track.durationMs.toInt()),
                style: Theme.of(context).textTheme.bodySmall,
              ),
              const SizedBox(width: 8),
              IconButton(
                icon: const Icon(Icons.playlist_add, size: 18),
                tooltip: 'Add to queue',
                onPressed: () => widget.libraryController.addTrackToQueue(track.id, widget.audioController),
              ),
              IconButton(
                icon: const Icon(Icons.play_circle_filled, size: 22),
                tooltip: 'Play track',
                color: Theme.of(context).colorScheme.primary,
                onPressed: () => widget.libraryController.playTrack(track.id, widget.audioController),
              ),
            ],
          ),
          onTap: () => widget.libraryController.playTrack(track.id, widget.audioController),
        );
      },
    );
  }

  Widget _buildAlbumsGrid(List<LibraryAlbumDto> albums) {
    if (albums.isEmpty) {
      return const Center(child: Text('No albums indexed.'));
    }

    return ListView.builder(
      itemCount: albums.length,
      itemBuilder: (context, index) {
        final album = albums[index];
        return ListTile(
          dense: true,
          leading: Container(
            width: 36,
            height: 36,
            decoration: BoxDecoration(
              color: Theme.of(context).colorScheme.secondaryContainer,
              borderRadius: BorderRadius.circular(4),
            ),
            child: Icon(
              Icons.album,
              color: Theme.of(context).colorScheme.onSecondaryContainer,
            ),
          ),
          title: Text(
            album.title,
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
          subtitle: Text(
            '${album.artist} · ${album.trackCount} tracks${album.releaseYear != null ? ' (${album.releaseYear})' : ''}',
            style: const TextStyle(fontSize: 12),
          ),
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              IconButton(
                icon: const Icon(Icons.playlist_add, size: 18),
                tooltip: 'Add album to queue',
                onPressed: () => widget.libraryController.addAlbumToQueue(album.id, widget.audioController),
              ),
              IconButton(
                icon: const Icon(Icons.play_circle_filled, size: 22),
                tooltip: 'Play album',
                color: Theme.of(context).colorScheme.primary,
                onPressed: () => widget.libraryController.playAlbum(album.id, widget.audioController),
              ),
            ],
          ),
          onTap: () => widget.libraryController.playAlbum(album.id, widget.audioController),
        );
      },
    );
  }

  Widget _buildArtistsList(List<LibraryArtistDto> artists) {
    if (artists.isEmpty) {
      return const Center(child: Text('No artists indexed.'));
    }

    return ListView.builder(
      itemCount: artists.length,
      itemBuilder: (context, index) {
        final artist = artists[index];
        return ListTile(
          dense: true,
          leading: CircleAvatar(
            radius: 16,
            backgroundColor: Theme.of(context).colorScheme.tertiaryContainer,
            child: Icon(
              Icons.person,
              size: 18,
              color: Theme.of(context).colorScheme.onTertiaryContainer,
            ),
          ),
          title: Text(
            artist.name,
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
          subtitle: Text(
            '${artist.albumCount} albums · ${artist.trackCount} tracks',
            style: const TextStyle(fontSize: 12),
          ),
        );
      },
    );
  }
}