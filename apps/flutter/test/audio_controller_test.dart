import 'package:flutter_test/flutter_test.dart';
import 'package:sonar_app/src/services/audio_controller.dart';
import 'package:sonar_app/src/services/library_controller.dart';

void main() {
  group('AudioController & LibraryController Platform Safety', () {
    test('AudioController initial state is uninitialized with clean error', () {
      final controller = AudioController();
      expect(controller.value.isInitialized, isFalse);
      expect(controller.value.isLoading, isFalse);
      expect(controller.value.errorMessage, isNull);
      controller.dispose();
    });

    test('AudioController commands safely handle uninitialized state without throwing', () async {
      final controller = AudioController();

      // Invoking actions before init must not throw unhandled StateError
      await controller.loadFile('test.wav');
      expect(controller.value.errorMessage, isNotNull);

      await controller.play();
      expect(controller.value.errorMessage, isNotNull);

      await controller.togglePlayPause();
      expect(controller.value.errorMessage, isNotNull);

      await controller.pause();
      await controller.stop();
      await controller.setVolume(0.5);
      await controller.toggleMute();

      controller.clearError();
      expect(controller.value.errorMessage, isNull);
      controller.dispose();
    });

    test('LibraryController commands safely handle non-initialized state without throwing', () async {
      final lib = LibraryController();
      expect(lib.value.isScanning, isFalse);
      expect(lib.value.isEmpty, isTrue);

      lib.clearSearch();
      lib.clearScanError();
      expect(lib.value.scanError, isNull);
      lib.dispose();
    });
  });
}
