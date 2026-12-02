import 'package:flutter/material.dart';
import '../rust/bridge/dto.dart';

class TrackInfoWidget extends StatelessWidget {
  final PlaybackSnapshotDto? snapshot;

  const TrackInfoWidget({super.key, this.snapshot});

  String _formatDuration(BigInt? ms) {
    if (ms == null || ms <= BigInt.zero) return '00:00';
    final totalSeconds = (ms.toInt() / 1000).floor();
    final minutes = (totalSeconds / 60).floor().toString().padLeft(2, '0');
    final seconds = (totalSeconds % 60).toString().padLeft(2, '0');
    return '$minutes:$seconds';
  }

  @override
  Widget build(BuildContext context) {
    final track = snapshot?.currentTrack;
    final elapsedMs = snapshot?.elapsedMs ?? BigInt.zero;
    final totalMs = snapshot?.totalDurationMs ?? track?.durationMs;
    final elapsedStr = _formatDuration(elapsedMs);
    final totalStr = _formatDuration(totalMs);

    final progress = (totalMs != null && totalMs > BigInt.zero)
        ? (elapsedMs.toDouble() / totalMs.toDouble()).clamp(0.0, 1.0)
        : 0.0;

    return Card(
      elevation: 2,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Container(
                  width: 56,
                  height: 56,
                  decoration: BoxDecoration(
                    color: Theme.of(context).colorScheme.primaryContainer,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Icon(
                    Icons.music_note,
                    size: 32,
                    color: Theme.of(context).colorScheme.onPrimaryContainer,
                  ),
                ),
                const SizedBox(width: 16),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        track?.title ?? 'No Track Loaded',
                        style: Theme.of(context).textTheme.titleLarge?.copyWith(
                              fontWeight: FontWeight.bold,
                            ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        '${track?.artist ?? "—"}${track?.album != null ? " • ${track!.album}" : ""}',
                        style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                              color: Theme.of(context).colorScheme.onSurfaceVariant,
                            ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ],
                  ),
                ),
                if (snapshot != null)
                  Chip(
                    label: Text(snapshot!.state),
                    backgroundColor: snapshot!.state == 'Playing'
                        ? Colors.green.withValues(alpha: 0.2)
                        : null,
                  ),
              ],
            ),
            const SizedBox(height: 16),
            LinearProgressIndicator(
              value: progress,
              minHeight: 6,
              borderRadius: BorderRadius.circular(3),
            ),
            const SizedBox(height: 8),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  elapsedStr,
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                if (snapshot != null && snapshot!.deviceName.isNotEmpty)
                  Text(
                    'Device: ${snapshot!.deviceName}',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: Theme.of(context).colorScheme.outline,
                        ),
                  ),
                Text(
                  totalStr,
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}