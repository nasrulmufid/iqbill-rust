import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import 'core/state/app_controller.dart';
import 'core/theme/iqbill_theme.dart';
import 'features/auth/login_screen.dart';
import 'features/shell/staff_shell.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  final controller = AppController()..initialize();
  runApp(IqBillApp(controller: controller));
}

class IqBillApp extends StatelessWidget {
  const IqBillApp({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        return MaterialApp(
          title: 'IQ Bill Staff & NOC',
          debugShowCheckedModeBanner: false,
          theme: IqBillTheme.light(),
          darkTheme: IqBillTheme.dark(),
          themeMode: controller.themeMode,
          home: !controller.initialized
              ? const Scaffold(
                  body: Center(child: CircularProgressIndicator()),
                )
              : controller.isAuthenticated
                  ? StaffShell(controller: controller)
                  : LoginScreen(controller: controller),
        );
      },
    );
  }
}
