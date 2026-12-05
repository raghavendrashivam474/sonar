import 'package:flutter/material.dart';
import 'src/services/audio_controller.dart';
import 'src/services/library_controller.dart';
import 'src/widgets/file_selector_widget.dart';
import 'src/widgets/library_widget.dart';
import 'src/widgets/playback_controls_widget.dart';
import 'src/widgets/track_info_widget.dart';
import 'src/widgets/visualizer_widget.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const SonarApp());
}

class SonarApp extends StatelessWidget {
  const SonarApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'SONAR Audio Player',
      debugShowCheckedModeBanner: false,
      themeMode: ThemeMode.dark,
      theme: ThemeData(
        useMaterial3: true,
        brightness: Brightness.light,
        colorSchemeSeed: const Color(0xFF007ACC),
      ),
      darkTheme: ThemeData(
        useMaterial3: true,
        brightness: Brightness.dark,
        colorSchemeSeed: const Color(0xFF00ADB5),
        scaffoldBackgroundColor: const Color(0xFF121418),
      ),
      home: const SonarPlayerScreen(),
    );
  }
}

class SonarPlayerScreen extends StatefulWidget {
  const SonarPlayerScreen({super.key});

  @override
  State<SonarPlayerScreen> createState() => _SonarPlayerScreenState();
}

class _SonarPlayerScreenState extends State<SonarPlayerScreen> {
  late final AudioController _controller;
  late final LibraryController _libraryController;

  @override
  void initState() {
    super.initState();
    _controller = AudioController();
    _libraryController = LibraryController();
    _controller.initialize().then((_) {
      if (_controller.value.isInitialized) {
        _libraryController.refresh();
      }
    });
  }

  @override
  void dispose() {
    _libraryController.dispose();
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            const Icon(Icons.graphic_eq, color: Color(0xFF00ADB5)),
            const SizedBox(width: 8),
            const Text(
              'SONAR',
              style: TextStyle(fontWeight: FontWeight.bold, letterSpacing: 1.5),
            ),
            const SizedBox(width: 8),
            ValueListenableBuilder<AudioPlayerState>(
              valueListenable: _controller,
              builder: (context, state, _) {
                final label = state.isInitialized
                    ? 'ENGINE READY'
                    : (state.isWebPlatform ? 'WEB PREVIEW' : 'STARTING...');
                final color = state.isInitialized
                    ? Colors.teal
                    : (state.isWebPlatform ? Colors.blueGrey : Colors.orange);

                return Chip(
                  label: Text(
                    label,
                    style: const TextStyle(fontSize: 10, fontWeight: FontWeight.bold),
                  ),
                  visualDensity: VisualDensity.compact,
                  padding: EdgeInsets.zero,
                  backgroundColor: color.withValues(alpha: 0.2),
                );
              },
            ),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            tooltip: 'Re-initialize Engine',
            onPressed: () {
              _controller.initialize().then((_) {
                if (_controller.value.isInitialized) {
                  _libraryController.refresh();
                }
              });
            },
          ),
        ],
      ),
      body: ValueListenableBuilder<AudioPlayerState>(
        valueListenable: _controller,
        builder: (context, state, _) {
          return Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 800),
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(16.0),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (state.errorMessage != null)
                      Card(
                        color: Theme.of(context).colorScheme.errorContainer,
                        child: Padding(
                          padding: const EdgeInsets.all(12.0),
                          child: Row(
                            children: [
                              Icon(
                                Icons.error_outline,
                                color: Theme.of(context).colorScheme.onErrorContainer,
                              ),
                              const SizedBox(width: 12),
                              Expanded(
                                child: Text(
                                  state.errorMessage!,
                                  style: TextStyle(
                                    color:
                                        Theme.of(context).colorScheme.onErrorContainer,
                                  ),
                                ),
                              ),
                              IconButton(
                                icon: const Icon(Icons.close),
                                onPressed: _controller.clearError,
                              ),
                            ],
                          ),
                        ),
                      ),
                    if (state.banner != null) ...[
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 4.0),
                        child: Text(
                          state.banner!,
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: Theme.of(context).colorScheme.outline,
                              ),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      const SizedBox(height: 12),
                    ],
                    TrackInfoWidget(snapshot: state.snapshot),
                    const SizedBox(height: 12),
                    VisualizerWidget(frame: state.visualizerFrame),
                    const SizedBox(height: 12),
                    PlaybackControlsWidget(
                      snapshot: state.snapshot,
                      onTogglePlayPause: _controller.togglePlayPause,
                      onStop: _controller.stop,
                      onVolumeChanged: _controller.setVolume,
                      onToggleMute: _controller.toggleMute,
                    ),
                    const SizedBox(height: 12),
                    LibraryWidget(
                      libraryController: _libraryController,
                      audioController: _controller,
                    ),
                    const SizedBox(height: 12),
                    FileSelectorWidget(
                      onLoadFile: _controller.loadFile,
                      isLoading: state.isLoading,
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}
