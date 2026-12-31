import 'package:flutter_test/flutter_test.dart';
import 'package:iqbill_mobile/core/auth/biometric_auth_service.dart';
import 'package:iqbill_mobile/core/models/models.dart';
import 'package:iqbill_mobile/core/network/iqbill_api.dart';
import 'package:iqbill_mobile/core/state/app_controller.dart';
import 'package:iqbill_mobile/core/storage/secure_session_store.dart';
import 'package:iqbill_mobile/core/theme/iqbill_theme.dart';
import 'package:iqbill_mobile/main.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

class _FakeIqBillApi implements IqBillApi {
  @override
  Future<AuthSession> login({
    required String serverUrl,
    required String identifier,
    required String password,
    String deviceName = 'IQ Bill Android',
  }) async {
    return AuthSession(
      token: 'iqb_test_token',
      user: const StaffUser(
        id: 1,
        name: 'Nasrul Admin',
        email: 'admin@iqbill.id',
        role: 'super_admin',
        canManageFinance: true,
        canManageNoc: true,
      ),
      company: const CompanyInfo(name: 'IQ Bill Fiber', phone: '081200001111'),
      serverUrl: serverUrl,
    );
  }

  @override
  Future<(StaffUser, CompanyInfo)> fetchMe() async {
    final s = await login(
      serverUrl: 'https://billing.iqbill.id',
      identifier: 'admin@iqbill.id',
      password: 'secret',
    );
    return (s.user, s.company);
  }

  @override
  Future<void> logout() async {}

  @override
  Future<DashboardData> fetchDashboard() async => const DashboardData(
        totalCustomers: 318,
        activeSubscriptions: 310,
        isolatedSubscriptions: 6,
        unpaidInvoices: 4,
        overdueInvoices: 2,
        unpaidTotal: 888000,
        overdueTotal: 444000,
        openTickets: 2,
        activeRouters: 3,
        onlineRouters: 3,
        pendingSyncCount: 0,
        paidGross: 43900000,
        paidNet: 42850000,
        schedulerStatus: 'healthy',
        workerStatus: 'healthy',
        failedJobs: 0,
        monthlyRevenue: [
          MonthlyRevenuePoint(
            key: '2026-12',
            label: 'Des',
            gross: 43900000,
            fee: 1050000,
            net: 42850000,
            txCount: 185,
          ),
        ],
        recentInvoices: [],
      );

  @override
  Future<CustomerListResult> fetchCustomers({
    String search = '',
    String status = 'all',
    int page = 1,
  }) async =>
      const CustomerListResult(
        customers: [
          CustomerSummary(
            id: 1,
            customerCode: 'IQ-00184',
            fullName: 'Budi Santoso',
            phoneWhatsapp: '081234567890',
            installationAddress: 'Jl. Melati No. 14',
            primaryStatus: 'active',
            primaryPackage: 'Home Fiber 30 Mbps',
            primaryRouter: 'RTR-Pusat-01',
            primaryPppoe: 'budi.santoso@iqbill',
            primaryIp: '10.20.4.184',
          ),
        ],
        packages: [SelectOption(id: 1, label: 'Home Fiber 30 Mbps')],
        routers: [SelectOption(id: 1, label: 'RTR-Pusat-01')],
        total: 1,
      );

  @override
  Future<CustomerDetail> fetchCustomerDetail(int customerId) async =>
      const CustomerDetail(
        customer: CustomerSummary(
          id: 1,
          customerCode: 'IQ-00184',
          fullName: 'Budi Santoso',
          phoneWhatsapp: '081234567890',
          installationAddress: 'Jl. Melati No. 14',
        ),
        subscriptions: [],
        invoices: [],
        tickets: [],
      );

  @override
  Future<String> createCustomer({
    required String fullName,
    required String phoneWhatsapp,
    required String installationAddress,
    String? latitude,
    String? longitude,
    int? packageId,
    int? routerId,
    String paymentMethod = 'online',
  }) async =>
      'Pelanggan ditambahkan.';

  @override
  Future<String> provisionSubscription(int subscriptionId, String action) async =>
      'Provision selesai.';

  @override
  Future<List<InvoiceItem>> fetchInvoices({
    String search = '',
    String status = 'all',
    int page = 1,
  }) async =>
      const [
        InvoiceItem(
          id: 101,
          invoiceNumber: 'INV-202612-0184',
          customerId: 1,
          customerCode: 'IQ-00184',
          customerName: 'Budi Santoso',
          customerPhone: '081234567890',
          packageName: 'Home Fiber 30 Mbps',
          billingPeriodStart: '2026-12-01',
          billingPeriodEnd: '2026-12-31',
          totalAmount: '222000',
          status: 'unpaid',
          dueDate: '2026-12-31',
          smartPaymentUrl: 'https://billing.iqbill.id/bayar/tok101',
        ),
      ];

  @override
  Future<String> receiveCashPayment(int invoiceId) async => 'Lunas.';

  @override
  Future<MikrotikPppoeData> fetchMikrotikPppoe({int? routerId}) async =>
      const MikrotikPppoeData(
        routers: [
          MikrotikRouterItem(
            id: 1,
            name: 'RTR-Pusat-01',
            host: '103.41.20.1',
            rosVersionType: 'v7',
            isReachable: true,
          ),
        ],
        selectedRouterId: 1,
        activeSessions: [],
        secrets: [],
      );

  @override
  Future<TrafficSample> fetchTraffic({
    required int routerId,
    required String username,
  }) async =>
      const TrafficSample(rxMbps: 120.5, txMbps: 34.2);

  @override
  Future<String> disconnectPppoeSession({
    required int routerId,
    required String sessionId,
  }) async =>
      'Terputus.';

  @override
  Future<String> reconcileRouter(int routerId) async => 'Rekonsiliasi selesai.';

  @override
  Future<List<TicketItem>> fetchTickets({
    String search = '',
    String status = 'all',
  }) async =>
      const [];

  @override
  Future<TicketDetail> fetchTicketDetail(int ticketId) async =>
      const TicketDetail(
        id: 1,
        ticketNumber: 'TKT-001',
        subject: 'LOS merah',
        description: 'LOS merah',
        priority: 'high',
        status: 'open',
        customerName: 'Budi Santoso',
        customerCode: 'IQ-00184',
        customerPhone: '081234567890',
        replies: [],
      );

  @override
  Future<String> claimTicket(int ticketId) async => 'Tiket diklaim.';

  @override
  Future<TicketReplyItem> replyTicket({
    required int ticketId,
    required String message,
    bool isInternalNote = false,
  }) async =>
      TicketReplyItem(
        id: 1,
        userName: 'Nasrul Admin',
        userRole: 'super_admin',
        message: message,
        isInternalNote: isInternalNote,
      );

  @override
  Future<String> updateTicketStatus({
    required int ticketId,
    required String status,
    String? resolutionNotes,
  }) async =>
      'Status diperbarui.';
}

Future<void> _signInFirstTime(WidgetTester tester) async {
  final fields = find.byType(TextFormField);
  expect(fields, findsNWidgets(3));
  await tester.enterText(fields.at(0), 'https://billing.iqbill.id');
  await tester.enterText(fields.at(1), 'admin@iqbill.id');
  await tester.enterText(fields.at(2), 'secret');
  final submitBtn = find.text('Masuk ke IQ Bill');
  await tester.ensureVisible(submitBtn);
  await tester.tap(submitBtn);
  await tester.pump(const Duration(milliseconds: 300));
  await tester.pump(const Duration(milliseconds: 300));
}

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  test('Violet Material Design 3 theme uses #6750A4 seed', () {
    expect(IqBillTheme.violetSeed, const Color(0xFF6750A4));
    expect(IqBillTheme.light().useMaterial3, isTrue);
    expect(IqBillTheme.dark().brightness, Brightness.dark);
  });

  testWidgets(
    'Server URL is requested only once, and Back button navigates previous tabs before exiting',
    (tester) async {
      tester.view.physicalSize = const Size(412, 915);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      final controller = AppController(
        apiOverride: _FakeIqBillApi(),
        biometricService: FakeBiometricAuthService(available: false),
        secureStore: MemorySecureSessionStore(),
      );
      await controller.initialize();

      await tester.pumpWidget(IqBillApp(controller: controller));
      await tester.pump(const Duration(milliseconds: 250));

      expect(find.text('URL Server IQ Bill'), findsOneWidget);
      expect(find.text('Coba Mode Demo Staff / NOC'), findsNothing);

      await _signInFirstTime(tester);
      expect(controller.hasSavedServerUrl, isTrue);
      expect(controller.savedServerUrl, 'https://billing.iqbill.id');

      // Navigate: Beranda (0) -> Pelanggan (1) -> MikroTik (2) -> Billing (3)
      await tester.tap(find.byIcon(Icons.people_outline_rounded));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text('Budi Santoso'), findsOneWidget);

      await tester.tap(find.byIcon(Icons.router_outlined));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text('Live Traffic Monitor (3 dtk)'), findsOneWidget);

      await tester.tap(find.byIcon(Icons.receipt_long_outlined));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.textContaining('Tagihan ('), findsOneWidget);

      // Press Android Back -> returns to MikroTik (2)
      await tester.binding.handlePopRoute();
      await tester.pump(const Duration(milliseconds: 250));
      expect(find.text('MikroTik NOC'), findsOneWidget);

      // Press Android Back -> returns to Pelanggan (1)
      await tester.binding.handlePopRoute();
      await tester.pump(const Duration(milliseconds: 250));
      expect(find.text('Pencarian & Status Layanan'), findsOneWidget);

      // Press Android Back -> returns to Beranda (0)
      await tester.binding.handlePopRoute();
      await tester.pump(const Duration(milliseconds: 250));
      expect(find.text('Pelanggan Aktif'), findsOneWidget);

      // Press Android Back on root Beranda -> shows double-back exit snackbar
      await tester.binding.handlePopRoute();
      await tester.pump(const Duration(milliseconds: 250));
      expect(find.text('Tekan kembali sekali lagi untuk keluar'), findsOneWidget);

      // Logout -> LoginScreen hides URL TextFormField and shows saved server chip + Ubah button
      await tester.tap(find.byIcon(Icons.more_vert_rounded));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 500));
      await tester.tap(find.text('Keluar & Hapus Sesi'));
      await tester.pump(const Duration(milliseconds: 300));

      expect(find.text('URL Server IQ Bill'), findsNothing);
      expect(find.text('https://billing.iqbill.id'), findsOneWidget);
      expect(find.text('Ubah'), findsOneWidget);
      expect(find.byType(TextFormField), findsNWidgets(2));

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pump();
    },
  );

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
        apiOverride: _FakeIqBillApi(),
        biometricService: fakeBio,
        secureStore: memoryStore,
      );
      await controller.initialize();

      await tester.pumpWidget(IqBillApp(controller: controller));
      await tester.pump(const Duration(milliseconds: 250));

      expect(find.text('Aktifkan login biometrik'), findsOneWidget);
      await _signInFirstTime(tester);
      expect(controller.isAuthenticated, isTrue);
      expect(controller.biometricEnabled, isTrue);
      expect(fakeBio.promptCount, 1);

      // Lock session via menu -> returns to LoginScreen with Biometric Quick Login card & saved URL chip
      await tester.tap(find.byIcon(Icons.more_vert_rounded));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 500));
      await tester.tap(find.text('Kunci Sesi (Biometrik)'));
      await tester.pump(const Duration(milliseconds: 300));

      expect(find.text('Login Cepat Biometrik'), findsOneWidget);
      expect(find.text('Masuk dengan Biometrik'), findsOneWidget);
      expect(find.text('URL Server IQ Bill'), findsNothing);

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

      // Cold restart restores locked biometric session and preserves saved server URL
      final restarted = AppController(
        apiOverride: _FakeIqBillApi(),
        biometricService: fakeBio,
        secureStore: memoryStore,
      );
      await restarted.initialize();
      expect(restarted.isAuthenticated, isFalse);
      expect(restarted.hasSavedServerUrl, isTrue);
      expect(restarted.canQuickLoginWithBiometric, isTrue);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pump();
    },
  );
}
