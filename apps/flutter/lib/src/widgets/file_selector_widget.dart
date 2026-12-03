import 'package:flutter/material.dart';

class FileSelectorWidget extends StatefulWidget {
  final Future<void> Function(String path) onLoadFile;
  final bool isLoading;

  const FileSelectorWidget({
    super.key,
    required this.onLoadFile,
    required this.isLoading,
  });

  @override
  State<FileSelectorWidget> createState() => _FileSelectorWidgetState();
}

class _FileSelectorWidgetState extends State<FileSelectorWidget> {
  final TextEditingController _pathController = TextEditingController();

  final List<Map<String, String>> _fixtures = const [
    {
      'label': 'Sample WAV',
      'path': 'assets/audio/sample.wav',
    },
    {
      'label': 'Sample FLAC',
      'path': 'assets/audio/sample.flac',
    },
    {
      'label': 'Sample MP3',
      'path': 'assets/audio/sample.mp3',
    },
    {
      'label': 'Sample OGG',
      'path': 'assets/audio/sample.ogg',
    },
  ];

  @override
  void dispose() {
    _pathController.dispose();
    super.dispose();
  }

  void _submit() {
    final path = _pathController.text.trim();
    if (path.isNotEmpty) {
      widget.onLoadFile(path);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Card(
      elevation: 2,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Load Audio Source',
              style: Theme.of(context).textTheme.titleSmall?.copyWith(
                    fontWeight: FontWeight.bold,
                  ),
            ),
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _pathController,
                    decoration: const InputDecoration(
                      labelText: 'File Path',
                      hintText: 'Enter absolute path to .wav, .flac, .mp3, or .ogg',
                      border: OutlineInputBorder(),
                      isDense: true,
                    ),
                    onSubmitted: (_) => _submit(),
                  ),
                ),
                const SizedBox(width: 12),
                FilledButton.icon(
                  icon: widget.isLoading
                      ? const SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.folder_open),
                  label: const Text('Load'),
                  onPressed: widget.isLoading ? null : _submit,
                ),
              ],
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 8.0,
              runSpacing: 4.0,
              children: _fixtures.map((f) {
                return ActionChip(
                  avatar: const Icon(Icons.audiotrack, size: 16),
                  label: Text(f['label']!),
                  onPressed: widget.isLoading
                      ? null
                      : () {
                          _pathController.text = f['path']!;
                          widget.onLoadFile(f['path']!);
                        },
                );
              }).toList(),
            ),
          ],
        ),
      ),
    );
  }
}
