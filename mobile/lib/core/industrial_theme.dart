import 'package:material_ui/material_ui.dart';

abstract final class IndustrialTheme {
  static ThemeData get dark {
    const amber = Color(0xFFF59E0B);
    const surface = Color(0xFF121826);
    return ThemeData(
      brightness: Brightness.dark,
      scaffoldBackgroundColor: const Color(0xFF0B0F17),
      colorScheme: const ColorScheme.dark(
        primary: amber,
        surface: surface,
        error: Color(0xFFEF4444),
      ),
      useMaterial3: true,
      visualDensity: VisualDensity.standard,
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          minimumSize: const Size.fromHeight(58),
          textStyle: const TextStyle(fontSize: 18, fontWeight: FontWeight.w700),
        ),
      ),
      inputDecorationTheme: const InputDecorationTheme(
        filled: true,
        fillColor: surface,
        border: OutlineInputBorder(),
      ),
    );
  }
}
