import 'package:flutter/material.dart';
import '../rust/bridge/dto.dart';

class VisualizerWidget extends StatelessWidget {
  final VisualizerFrameDto? frame;

  const VisualizerWidget({super.key, this.frame});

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
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  'Spectrum Analyzer',
                  style: Theme.of(context).textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.bold,
                      ),
                ),
                Text(
                  '24 Logarithmic Bands (Rust Real-Time FFT)',
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: Theme.of(context).colorScheme.outline,
                      ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            SizedBox(
              height: 120,
              width: double.infinity,
              child: CustomPaint(
                painter: _SpectrumPainter(
                  magnitudes: frame?.magnitudes ?? [],
                  primaryColor: Theme.of(context).colorScheme.primary,
                  secondaryColor: Theme.of(context).colorScheme.tertiary,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SpectrumPainter extends CustomPainter {
  final List<double> magnitudes;
  final Color primaryColor;
  final Color secondaryColor;

  _SpectrumPainter({
    required this.magnitudes,
    required this.primaryColor,
    required this.secondaryColor,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final count = magnitudes.isNotEmpty ? magnitudes.length : 24;
    final totalSpacing = size.width * 0.2;
    final barSpacing = totalSpacing / (count + 1);
    final barWidth = (size.width - totalSpacing) / count;

    final paint = Paint()
      ..shader = LinearGradient(
        begin: Alignment.bottomCenter,
        end: Alignment.topCenter,
        colors: [primaryColor, secondaryColor],
      ).createShader(Rect.fromLTWH(0, 0, size.width, size.height));

    final bgPaint = Paint()
      ..color = primaryColor.withValues(alpha: 0.1)
      ..style = PaintingStyle.fill;

    for (int i = 0; i < count; i++) {
      final x = barSpacing + i * (barWidth + barSpacing);
      final rawMag = (i < magnitudes.length) ? magnitudes[i] : 0.0;
      final mag = rawMag.clamp(0.0, 1.0);

      // Draw background slot
      final bgRRect = RRect.fromRectAndRadius(
        Rect.fromLTWH(x, 0, barWidth, size.height),
        const Radius.circular(3),
      );
      canvas.drawRRect(bgRRect, bgPaint);

      // Draw active magnitude bar (minimum 2px height)
      final barHeight = (mag * size.height).clamp(2.0, size.height);
      final y = size.height - barHeight;

      final barRRect = RRect.fromRectAndRadius(
        Rect.fromLTWH(x, y, barWidth, barHeight),
        const Radius.circular(3),
      );
      canvas.drawRRect(barRRect, paint);
    }
  }

  @override
  bool shouldRepaint(covariant _SpectrumPainter oldDelegate) {
    return true;
  }
}