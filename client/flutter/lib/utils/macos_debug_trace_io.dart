import 'dart:io';

import 'package:flutter/foundation.dart';

final bool _enabled = Platform.isMacOS &&
    Platform.environment['RAILDESK_MACOS_DEBUG_TRACE'] == '1';

final String _tracePath =
    Platform.environment['RAILDESK_MACOS_DEBUG_TRACE_FILE'] ??
        '/tmp/raildesk-macos-session-trace.log';

bool get macosDebugTraceEnabled => _enabled;

void macosDebugTrace(String message) {
  if (!_enabled) return;
  final now = DateTime.now().toIso8601String();
  final line = '[$now] $message';
  debugPrint(line);
  try {
    File(_tracePath)
        .writeAsStringSync('$line\n', mode: FileMode.append, flush: true);
  } catch (e) {
    debugPrint('[macos-debug-trace] write failed: $e');
  }
}
