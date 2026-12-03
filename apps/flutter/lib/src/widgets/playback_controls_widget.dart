import 'package:flutter/material.dart';
import '../rust/bridge/dto.dart';

class PlaybackControlsWidget extends StatelessWidget {
  final PlaybackSnapshotDto? snapshot;
  final VoidCallback onTogglePlayPause;
  final VoidCallback onStop;
  final ValueChanged<double> onVolumeChanged;
  final VoidCallback onToggleMute;

  const PlaybackControlsWidget({
    super.key,
    required this.snapshot,
    required this.onTogglePlayPause,
    required this.onStop,
    required this.onVolumeChanged,
    required this.onToggleMute,
  });

  @override
  Widget build(BuildContext context) {
    final isPlaying = snapshot?.state == 'Playing';
    final volume = snapshot?.volume ?? 1.0;
    final isMuted = snapshot?.isMuted ?? false;

    return Card(
      elevation: 2,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16.0, vertical: 12.0),
        child: Row(
          children: [
            IconButton.filled(
              iconSize: 32,
              icon: Icon(isPlaying ? Icons.pause : Icons.play_arrow),
              tooltip: isPlaying ? 'Pause' : 'Play',
              onPressed: onTogglePlayPause,
            ),
            const SizedBox(width: 8),
            IconButton.outlined(
              icon: const Icon(Icons.stop),
              tooltip: 'Stop',
              onPressed: onStop,
            ),
            const SizedBox(width: 24),
            IconButton(
              icon: Icon(isMuted || volume == 0.0
                  ? Icons.volume_off
                  : volume < 0.5
                      ? Icons.volume_down
                      : Icons.volume_up),
              tooltip: isMuted ? 'Unmute' : 'Mute',
              onPressed: onToggleMute,
            ),
            Expanded(
              child: Slider(
                value: isMuted ? 0.0 : volume.clamp(0.0, 1.0),
                min: 0.0,
                max: 1.0,
                divisions: 100,
                label: '${((isMuted ? 0.0 : volume) * 100).round()}%',
                onChanged: onVolumeChanged,
              ),
            ),
            Text(
              '${((isMuted ? 0.0 : volume) * 100).round()}%',
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ],
        ),
      ),
    );
  }
}