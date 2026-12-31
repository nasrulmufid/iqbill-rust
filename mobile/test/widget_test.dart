import 'package:flutter_test/flutter_test.dart';
import 'package:iqbill_mobile/core/auth/biometric_auth_service.dart';
import 'package:iqbill_mobile/core/network/iqbill_api.dart';
import 'package:iqbill_mobile/core/state/app_controller.dart';
import 'package:iqbill_mobile/core/storage/secure_session_store.dart';
import 'package:iqbill_mobile/core/theme/iqbill_theme.dart';
import 'package:iqbill_mobile/main.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  test('Violet Material Design 3 theme uses #6750A4 seed', () {
    expect(IqBillTheme.violetSeed, const Color(0xFF6750A4));
    expect(IqBillTheme.light().useMaterial3, isTrue);
    expect(IqBillTheme.dark().brightness, Brightness.dark);
  });

  testWidgets('Staff can enter Demo mode and navigate all 4 Staff/NOC tabs', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(412, 915);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final controller = AppController(
      apiOverride: DemoIqBillApi(),
      biometricService: FakeBiometricAuthService(available: false),
      secureStore: MemorySecureSessionStore(),
    );
    await controller.initialize();

    await tester.pumpWidget(IqBillApp(controller: controller));
    await tester.pump(const Duration(milliseconds: 250));

    expect(find.text('IQ Bill Staff & NOC'), findsOneWidget);
    final demoBtn = find.text('Coba Mode Demo Staff / NOC');
    await tester.ensureVisible(demoBtn);
    await tester.tap(demoBtn);
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump(const Duration(milliseconds: 300));

    // Dashboard tab
    expect(find.text('Pelanggan Aktif'), findsOneWidget);
    expect(find.text('Kesehatan Sistem'), findsOneWidget);

    // Toggle Dark Mode in AppBar
    expect(controller.themeMode, ThemeMode.light);
    await tester.tap(find.byTooltip('Tema Light/Dark'));
    await tester.pump(const Duration(milliseconds: 250));
    expect(controller.themeMode, ThemeMode.dark);

    // Switch to Customers tab via NavigationBar
    await tester.tap(find.byIcon(Icons.people_outline_rounded));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Budi Santoso'), findsOneWidget);

    // Switch to MikroTik tab
    await tester.tap(find.byIcon(Icons.router_outlined));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Live Traffic Monitor (3 dtk)'), findsOneWidget);

    // Switch to Billing & Tickets tab
    await tester.tap(find.byIcon(Icons.receipt_long_outlined));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('Tagihan ('), findsOneWidget);

    // Cleanly dispose periodic timers before test teardown
    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump();
  });

  testWidgets(
    'Staff can enable biometric login, lock session, unlock via biometrics, and wipe on logout',
    (tester) async {
      tester.view.physicalSize = const Size(412, 915);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final fakeBio = FakeBiometricAuthService(available: true, shouldSucceed: true);
      final memoryStore = MemorySecureSessionStore();
      final controller = AppController(
        apiOverride: DemoIqBillApi(),
        biometricService: fakeBio,
        secureStore: memoryStore,
      );
      await controller.initialize();

      await tester.pumpWidget(IqBillApp(controller: controller));
      await tester.pump(const Duration(milliseconds: 250));

      // Biometric enrollment toggle is visible on LoginScreen when hardware exists
      expect(find.text('Aktifkan login biometrik'), findsOneWidget);
      expect(find.text('Masuk dengan Biometrik'), findsNothing);

      // Enter Demo mode
      final demoBtn = find.text('Coba Mode Demo Staff / NOC');
      await tester.ensureVisible(demoBtn);
      await tester.tap(demoBtn);
      await tester.pump(const Duration(milliseconds: 300));

      // Enable Biometric Login from StaffShell menu
      await tester.tap(find.byIcon(Icons.more_vert_rounded));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 500));
      await tester.tap(find.text('Aktifkan Login Biometrik'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(controller.biometricEnabled, isTrue);
      expect(fakeBio.promptCount, 1);

      // Lock session via menu -> returns to LoginScreen with Biometric Quick Login card
      await tester.tap(find.byIcon(Icons.more_vert_rounded));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 500));
      await tester.tap(find.text('Kunci Sesi (Biometrik)'));
      await tester.pump(const Duration(milliseconds: 300));

      expect(find.text('Login Cepat Biometrik'), findsOneWidget);
      expect(find.text('Masuk dengan Biometrik'), findsOneWidget);

      // Failed biometric attempt shows error and stays locked
      fakeBio.shouldSucceed = false;
      fakeBio.errorMessage = 'Sidik jari tidak dikenali.';
      await tester.tap(find.text('Masuk dengan Biometrik'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text('Sidik jari tidak dikenali.'), findsOneWidget);
      expect(controller.isAuthenticated, isFalse);

      // Successful biometric attempt unlocks back to StaffShell
      fakeBio.shouldSucceed = true;
      fakeBio.errorMessage = null;
      await tester.tap(find.text('Masuk dengan Biometrik'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pump(const Duration(milliseconds: 300));
      expect(controller.isAuthenticated, isTrue);
      expect(find.text('Pelanggan Aktif'), findsOneWidget);

      // Cold restart restores locked biometric session (requires biometric prompt again)
      final restarted = AppController(
        apiOverride: DemoIqBillApi(),
        biometricService: fakeBio,
        secureStore: memoryStore,
      );
      await restarted.initialize();
      expect(restarted.isAuthenticated, isFalse);
      expect(restarted.canQuickLoginWithBiometric, isTrue);

      // Full logout revokes & wipes encrypted token + disables biometric quick login
      await tester.tap(find.byIcon(Icons.more_vert_rounded));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 500));
      await tester.tap(find.text('Keluar & Hapus Sesi'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(controller.isAuthenticated, isFalse);
      expect(controller.canQuickLoginWithBiometric, isFalse);
      expect(find.text('Masuk dengan Biometrik'), findsNothing);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pump();
    },
  );
}
