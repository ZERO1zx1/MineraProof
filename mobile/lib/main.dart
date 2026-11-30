import 'package:material_ui/material_ui.dart';

import 'core/app_config.dart';
import 'core/industrial_theme.dart';
import 'screens/home_screen.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  final config = AppConfig.fromEnvironment();
  runApp(MineraProofApp(config: config));
}

class MineraProofApp extends StatelessWidget {
  const MineraProofApp({super.key, required this.config});
  final AppConfig config;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'MineraProof',
    debugShowCheckedModeBanner: false,
    theme: IndustrialTheme.dark,
    home: HomeScreen(config: config),
  );
}
