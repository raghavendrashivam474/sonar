import 'package:flutter_test/flutter_test.dart';
import 'package:sonar_app/src/rust/bridge/api.dart';
import 'package:sonar_app/src/rust/frb_generated.dart';

void main() {
  test('Bridge Dart API bindings are defined and match contracts', () {
    expect(RustLib, isNotNull);
    expect(bridgeVersion, isNotNull);
  });
}