import 'dart:convert';
import 'dart:math';

import 'package:http/http.dart' as http;

import '../formatters.dart';
import '../models/models.dart';

class ApiException implements Exception {
  ApiException(this.message, {this.statusCode});

  final String message;
  final int? statusCode;

  @override
  String toString() => message;
}

abstract class IqBillApi {
  Future<AuthSession> login({
    required String serverUrl,
    required String identifier,
    required String password,
    String deviceName = 'IQ Bill Android',
  });

  Future<(StaffUser, CompanyInfo)> fetchMe();
  Future<void> logout();

  Future<DashboardData> fetchDashboard();

  Future<CustomerListResult> fetchCustomers({
    String search = '',
    String status = 'all',
    int page = 1,
  });

  Future<CustomerDetail> fetchCustomerDetail(int customerId);

  Future<String> createCustomer({
    required String fullName,
    required String phoneWhatsapp,
    required String installationAddress,
    String? latitude,
    String? longitude,
    int? packageId,
    int? routerId,
    String paymentMethod = 'online',
  });

  Future<String> provisionSubscription(int subscriptionId, String action);

  Future<List<InvoiceItem>> fetchInvoices({
    String search = '',
    String status = 'all',
    int page = 1,
  });

  Future<String> receiveCashPayment(int invoiceId);

  Future<MikrotikPppoeData> fetchMikrotikPppoe({int? routerId});
  Future<TrafficSample> fetchTraffic({
    required int routerId,
    required String username,
  });
  Future<String> disconnectPppoeSession({
    required int routerId,
    required String sessionId,
  });
  Future<String> reconcileRouter(int routerId);

  Future<List<TicketItem>> fetchTickets({
    String search = '',
    String status = 'all',
  });
  Future<TicketDetail> fetchTicketDetail(int ticketId);
  Future<String> claimTicket(int ticketId);
  Future<TicketReplyItem> replyTicket({
    required int ticketId,
    required String message,
    bool isInternalNote = false,
  });
  Future<String> updateTicketStatus({
    required int ticketId,
    required String status,
    String? resolutionNotes,
  });
}

class HttpIqBillApi implements IqBillApi {
  HttpIqBillApi({
    required String baseUrl,
    String? token,
    http.Client? client,
  })  : _baseUrl = _normalizeBaseUrl(baseUrl),
        authToken = token,
        _client = client ?? http.Client();

  String _baseUrl;
  String? authToken;
  final http.Client _client;

  static String _normalizeBaseUrl(String raw) {
    final trimmed = raw.trim();
    if (trimmed.endsWith('/')) {
      return trimmed.substring(0, trimmed.length - 1);
    }
    return trimmed;
  }

  void configure({required String baseUrl, String? token}) {
    _baseUrl = _normalizeBaseUrl(baseUrl);
    authToken = token;
  }

  Map<String, String> _headers({bool jsonBody = false}) {
    final headers = <String, String>{
      'Accept': 'application/json',
    };
    if (jsonBody) {
      headers['Content-Type'] = 'application/json';
    }
    if (authToken != null && authToken!.isNotEmpty) {
      headers['Authorization'] = 'Bearer $authToken';
    }
    return headers;
  }

  Uri _uri(String path, [Map<String, String>? query]) {
    final base = Uri.parse('$_baseUrl$path');
    if (query == null || query.isEmpty) return base;
    return base.replace(queryParameters: query);
  }

  Map<String, dynamic> _decodeResponse(http.Response response) {
    Map<String, dynamic> data = {};
    if (response.body.isNotEmpty) {
      try {
        final decoded = jsonDecode(response.body);
        if (decoded is Map<String, dynamic>) {
          data = decoded;
        }
      } catch (_) {
        // Fallback below when server returns non-JSON body.
      }
    }

    if (response.statusCode >= 200 && response.statusCode < 300) {
      return data;
    }

    final errors = data['errors'];
    if (errors is Map && errors.isNotEmpty) {
      final firstVal = errors.values.first;
      if (firstVal is List && firstVal.isNotEmpty) {
        throw ApiException(
          firstVal.first.toString(),
          statusCode: response.statusCode,
        );
      }
    }

    final msg = (data['message'] ?? data['error'] ?? 'Permintaan gagal (${response.statusCode})')
        .toString();
    throw ApiException(msg, statusCode: response.statusCode);
  }

  @override
  Future<AuthSession> login({
    required String serverUrl,
    required String identifier,
    required String password,
    String deviceName = 'IQ Bill Android',
  }) async {
    _baseUrl = _normalizeBaseUrl(serverUrl);
    final response = await _client.post(
      _uri('/api/v1/auth/login'),
      headers: _headers(jsonBody: true),
      body: jsonEncode({
        'identifier': identifier.trim(),
        'password': password,
        'device_name': deviceName,
      }),
    );

    final data = _decodeResponse(response);
    final token = (data['token'] ?? '').toString();
    if (token.isEmpty) {
      throw ApiException('Token autentikasi tidak diterima dari server.');
    }
    authToken = token;

    return AuthSession(
      token: token,
      user: StaffUser.fromJson(data['user'] as Map<String, dynamic>),
      company: CompanyInfo.fromJson(
        (data['company'] as Map<String, dynamic>?) ?? const {},
      ),
      serverUrl: _baseUrl,
    );
  }

  @override
  Future<(StaffUser, CompanyInfo)> fetchMe() async {
    final response = await _client.get(_uri('/api/v1/auth/me'), headers: _headers());
    final data = _decodeResponse(response);
    return (
      StaffUser.fromJson(data['user'] as Map<String, dynamic>),
      CompanyInfo.fromJson((data['company'] as Map<String, dynamic>?) ?? const {}),
    );
  }

  @override
  Future<void> logout() async {
    try {
      await _client.post(_uri('/api/v1/auth/logout'), headers: _headers());
    } finally {
      authToken = null;
    }
  }

  @override
  Future<DashboardData> fetchDashboard() async {
    final response = await _client.get(
      _uri('/api/v1/admin/dashboard'),
      headers: _headers(),
    );
    return DashboardData.fromJson(_decodeResponse(response));
  }

  @override
  Future<CustomerListResult> fetchCustomers({
    String search = '',
    String status = 'all',
    int page = 1,
  }) async {
    final query = <String, String>{'page': '$page'};
    if (search.trim().isNotEmpty) query['search'] = search.trim();
    if (status.isNotEmpty && status != 'all') query['status'] = status;

    final response = await _client.get(
      _uri('/api/v1/admin/customers', query),
      headers: _headers(),
    );
    return CustomerListResult.fromJson(_decodeResponse(response));
  }

  @override
  Future<CustomerDetail> fetchCustomerDetail(int customerId) async {
    final response = await _client.get(
      _uri('/api/v1/admin/customers/$customerId'),
      headers: _headers(),
    );
    return CustomerDetail.fromJson(_decodeResponse(response));
  }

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
  }) async {
    final body = <String, dynamic>{
      'full_name': fullName.trim(),
      'phone_whatsapp': phoneWhatsapp.trim(),
      'installation_address': installationAddress.trim(),
      'payment_method': paymentMethod,
      'auto_isolate': true,
    };
    if (latitude != null && latitude.isNotEmpty) body['latitude'] = latitude;
    if (longitude != null && longitude.isNotEmpty) body['longitude'] = longitude;
    if (packageId != null) body['package_id'] = packageId;
    if (routerId != null) body['mikrotik_router_id'] = routerId;

    final response = await _client.post(
      _uri('/api/v1/admin/customers'),
      headers: _headers(jsonBody: true),
      body: jsonEncode(body),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Pelanggan berhasil ditambahkan.').toString();
  }

  @override
  Future<String> provisionSubscription(int subscriptionId, String action) async {
    final response = await _client.post(
      _uri('/api/v1/admin/subscriptions/$subscriptionId/provision'),
      headers: _headers(jsonBody: true),
      body: jsonEncode({'action': action}),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Status PPPoE diperbarui.').toString();
  }

  @override
  Future<List<InvoiceItem>> fetchInvoices({
    String search = '',
    String status = 'all',
    int page = 1,
  }) async {
    final query = <String, String>{'page': '$page'};
    if (search.trim().isNotEmpty) query['search'] = search.trim();
    if (status.isNotEmpty && status != 'all') query['status'] = status;

    final response = await _client.get(
      _uri('/api/v1/admin/invoices', query),
      headers: _headers(),
    );
    final data = _decodeResponse(response);
    return ((data['invoices'] as List?) ?? const [])
        .map((e) => InvoiceItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<String> receiveCashPayment(int invoiceId) async {
    final response = await _client.post(
      _uri('/api/v1/admin/invoices/$invoiceId/manual-payment'),
      headers: _headers(),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Pembayaran tunai berhasil dicatat.').toString();
  }

  @override
  Future<MikrotikPppoeData> fetchMikrotikPppoe({int? routerId}) async {
    final query = routerId != null ? {'router_id': '$routerId'} : null;
    final response = await _client.get(
      _uri('/api/v1/admin/mikrotik/pppoe', query),
      headers: _headers(),
    );
    return MikrotikPppoeData.fromJson(_decodeResponse(response));
  }

  @override
  Future<TrafficSample> fetchTraffic({
    required int routerId,
    required String username,
  }) async {
    final response = await _client.get(
      _uri('/api/v1/admin/mikrotik/pppoe/traffic', {
        'router_id': '$routerId',
        'username': username,
      }),
      headers: _headers(),
    );
    return TrafficSample.fromJson(_decodeResponse(response));
  }

  @override
  Future<String> disconnectPppoeSession({
    required int routerId,
    required String sessionId,
  }) async {
    final response = await _client.post(
      _uri('/api/v1/admin/mikrotik/pppoe/disconnect'),
      headers: _headers(jsonBody: true),
      body: jsonEncode({'router_id': routerId, 'session_id': sessionId}),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Sesi PPPoE diputuskan.').toString();
  }

  @override
  Future<String> reconcileRouter(int routerId) async {
    final response = await _client.post(
      _uri('/api/v1/admin/mikrotik/$routerId/reconcile'),
      headers: _headers(),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Rekonsiliasi selesai.').toString();
  }

  @override
  Future<List<TicketItem>> fetchTickets({
    String search = '',
    String status = 'all',
  }) async {
    final query = <String, String>{};
    if (search.trim().isNotEmpty) query['search'] = search.trim();
    if (status.isNotEmpty && status != 'all') query['status'] = status;

    final response = await _client.get(
      _uri('/api/v1/admin/tickets', query),
      headers: _headers(),
    );
    final data = _decodeResponse(response);
    return ((data['tickets'] as List?) ?? const [])
        .map((e) => TicketItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<TicketDetail> fetchTicketDetail(int ticketId) async {
    final response = await _client.get(
      _uri('/api/v1/admin/tickets/$ticketId'),
      headers: _headers(),
    );
    return TicketDetail.fromJson(_decodeResponse(response));
  }

  @override
  Future<String> claimTicket(int ticketId) async {
    final response = await _client.post(
      _uri('/api/v1/admin/tickets/$ticketId/claim'),
      headers: _headers(),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Tiket berhasil diklaim.').toString();
  }

  @override
  Future<TicketReplyItem> replyTicket({
    required int ticketId,
    required String message,
    bool isInternalNote = false,
  }) async {
    final response = await _client.post(
      _uri('/api/v1/admin/tickets/$ticketId/reply'),
      headers: _headers(jsonBody: true),
      body: jsonEncode({
        'message': message.trim(),
        'is_internal_note': isInternalNote,
      }),
    );
    final data = _decodeResponse(response);
    return TicketReplyItem.fromJson(data['reply'] as Map<String, dynamic>);
  }

  @override
  Future<String> updateTicketStatus({
    required int ticketId,
    required String status,
    String? resolutionNotes,
  }) async {
    final response = await _client.patch(
      _uri('/api/v1/admin/tickets/$ticketId/status'),
      headers: _headers(jsonBody: true),
      body: jsonEncode({
        'status': status,
        if (resolutionNotes != null && resolutionNotes.trim().isNotEmpty)
          'resolution_notes': resolutionNotes.trim(),
      }),
    );
    final data = _decodeResponse(response);
    return (data['message'] ?? 'Status tiket diperbarui.').toString();
  }
}

/// Interactive offline Staff/NOC demo backend matching the approved Violet prototype.
class DemoIqBillApi implements IqBillApi {
  final _rng = Random(42);
  int _nextCustomerId = 6;
  int _nextReplyId = 20;

  final List<CustomerSummary> _customers = [
    const CustomerSummary(
      id: 1,
      customerCode: 'IQ-00184',
      fullName: 'Budi Santoso',
      phoneWhatsapp: '081234567890',
      installationAddress: 'Jl. Melati No. 14, Kel. Sukamaju',
      latitude: '-6.914744',
      longitude: '107.609810',
      primaryStatus: 'active',
      primaryPackage: 'Home Fiber 30 Mbps',
      primaryRouter: 'RTR-Pusat-01',
      primaryPppoe: 'budi.santoso@iqbill',
      primaryIp: '10.20.4.184',
      primaryNextBilling: '2027-01-15',
    ),
    const CustomerSummary(
      id: 2,
      customerCode: 'IQ-00192',
      fullName: 'Siti Rahmawati',
      phoneWhatsapp: '085722319012',
      installationAddress: 'Perum Graha Asri Blok C4',
      latitude: '-6.918210',
      longitude: '107.614302',
      primaryStatus: 'isolated',
      primaryPackage: 'Family 50 Mbps',
      primaryRouter: 'RTR-Pusat-01',
      primaryPppoe: 'siti.rahma@iqbill',
      primaryIp: '10.20.4.192',
      primaryNextBilling: '2026-12-25',
    ),
    const CustomerSummary(
      id: 3,
      customerCode: 'IQ-00205',
      fullName: 'Warung Kopi Senja',
      phoneWhatsapp: '081399801122',
      installationAddress: 'Jl. Merdeka Raya No. 88',
      latitude: '-6.909100',
      longitude: '107.601205',
      primaryStatus: 'active',
      primaryPackage: 'Bisnis 100 Mbps',
      primaryRouter: 'RTR-Barat-02',
      primaryPppoe: 'kopisenja@iqbill',
      primaryIp: '10.20.8.12',
      primaryNextBilling: '2027-01-28',
    ),
    const CustomerSummary(
      id: 4,
      customerCode: 'IQ-00219',
      fullName: 'Ahmad Fauzan',
      phoneWhatsapp: '082177654321',
      installationAddress: 'Kp. Baru RT 03/05',
      latitude: '-6.923411',
      longitude: '107.621988',
      primaryStatus: 'active',
      primaryPackage: 'Home Hemat 20 Mbps',
      primaryRouter: 'RTR-Timur-03',
      primaryPppoe: 'ahmad.fauzan@iqbill',
      primaryIp: '10.20.12.44',
      primaryNextBilling: '2026-12-31',
    ),
  ];

  final List<InvoiceItem> _invoices = [
    const InvoiceItem(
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
      smartPaymentUrl: 'https://billing.iqbill.id/bayar/demo-0184',
    ),
    const InvoiceItem(
      id: 102,
      invoiceNumber: 'INV-202612-0192',
      customerId: 2,
      customerCode: 'IQ-00192',
      customerName: 'Siti Rahmawati',
      customerPhone: '085722319012',
      packageName: 'Family 50 Mbps',
      billingPeriodStart: '2026-12-01',
      billingPeriodEnd: '2026-12-31',
      totalAmount: '333000',
      status: 'overdue',
      dueDate: '2026-12-25',
      smartPaymentUrl: 'https://billing.iqbill.id/bayar/demo-0192',
    ),
    const InvoiceItem(
      id: 103,
      invoiceNumber: 'INV-202612-0205',
      customerId: 3,
      customerCode: 'IQ-00205',
      customerName: 'Warung Kopi Senja',
      customerPhone: '081399801122',
      packageName: 'Bisnis 100 Mbps',
      billingPeriodStart: '2026-12-01',
      billingPeriodEnd: '2026-12-31',
      totalAmount: '555000',
      status: 'paid',
      dueDate: '2026-12-28',
      paidAt: '2026-12-20T09:12:00Z',
      smartPaymentUrl: 'https://billing.iqbill.id/bayar/demo-0205',
    ),
  ];

  final List<MikrotikRouterItem> _routers = const [
    MikrotikRouterItem(
      id: 1,
      name: 'RTR-Pusat-01',
      host: '103.41.20.1',
      rosVersionType: 'v7',
      isReachable: true,
    ),
    MikrotikRouterItem(
      id: 2,
      name: 'RTR-Barat-02',
      host: '103.41.20.2',
      rosVersionType: 'v7',
      isReachable: true,
    ),
    MikrotikRouterItem(
      id: 3,
      name: 'RTR-Timur-03',
      host: '103.41.20.3',
      rosVersionType: 'v6',
      isReachable: true,
    ),
  ];

  final Map<int, List<PppoeSession>> _sessionsByRouter = {
    1: [
      const PppoeSession(
        id: '*A1',
        name: 'budi.santoso@iqbill',
        address: '10.20.4.184',
        uptime: '6d 04:18:11',
        callerId: 'AA:BB:CC:11:22:33',
        service: 'pppoe',
      ),
      const PppoeSession(
        id: '*A2',
        name: 'dina.kusuma@iqbill',
        address: '10.20.4.241',
        uptime: '2d 19:02:45',
        callerId: 'AA:BB:CC:44:55:66',
        service: 'pppoe',
      ),
    ],
    2: [
      const PppoeSession(
        id: '*B1',
        name: 'kopisenja@iqbill',
        address: '10.20.8.12',
        uptime: '14d 09:33:07',
        callerId: 'DD:EE:FF:11:22:33',
        service: 'pppoe',
      ),
    ],
    3: [
      const PppoeSession(
        id: '*C1',
        name: 'ahmad.fauzan@iqbill',
        address: '10.20.12.44',
        uptime: '1d 03:45:20',
        callerId: '11:22:33:AA:BB:CC',
        service: 'pppoe',
      ),
    ],
  };

  final List<TicketItem> _tickets = [
    const TicketItem(
      id: 201,
      ticketNumber: 'TKT-2026-089',
      customerId: 1,
      customerName: 'Budi Santoso',
      customerCode: 'IQ-00184',
      subject: 'Lampu LOS modem merah berkedip',
      priority: 'high',
      status: 'in_progress',
      assignedToName: 'Raka NOC',
      createdAt: '2026-12-31 09:12',
    ),
    const TicketItem(
      id: 202,
      ticketNumber: 'TKT-2026-086',
      customerId: 3,
      customerName: 'Warung Kopi Senja',
      customerCode: 'IQ-00205',
      subject: 'Upgrade paket ke Bisnis 150 Mbps',
      priority: 'medium',
      status: 'open',
      createdAt: '2026-12-31 07:40',
    ),
  ];

  final Map<int, List<TicketReplyItem>> _repliesByTicket = {
    201: [
      const TicketReplyItem(
        id: 1,
        userName: 'Budi Santoso',
        userRole: 'customer',
        message: 'Halo admin, sejak pagi lampu LOS di router merah berkedip dan internet mati.',
        isInternalNote: false,
        createdAt: '09:12',
      ),
      const TicketReplyItem(
        id: 2,
        userName: 'Raka NOC',
        userRole: 'noc',
        message: 'Halo Pak Budi, redaman ODP Melati terdeteksi drop. Teknisi sedang menuju lokasi.',
        isInternalNote: false,
        createdAt: '09:20',
      ),
      const TicketReplyItem(
        id: 3,
        userName: 'Raka NOC',
        userRole: 'noc',
        message: 'Bawa patchcord SC/APC cadangan + fusion splicer.',
        isInternalNote: true,
        createdAt: '09:22',
      ),
    ],
    202: [
      const TicketReplyItem(
        id: 4,
        userName: 'Warung Kopi Senja',
        userRole: 'customer',
        message: 'Selamat pagi, apakah bisa upgrade paket bulan depan ke 150 Mbps?',
        isInternalNote: false,
        createdAt: '07:40',
      ),
    ],
  };

  @override
  Future<AuthSession> login({
    required String serverUrl,
    required String identifier,
    required String password,
    String deviceName = 'IQ Bill Android',
  }) async {
    return const AuthSession(
      token: 'demo-token',
      user: StaffUser(
        id: 1,
        name: 'Nasrul Admin',
        email: 'admin@iqbill.id',
        role: 'super_admin',
        canManageFinance: true,
        canManageNoc: true,
      ),
      company: CompanyInfo(name: 'IQ Bill Fiber', phone: '081200001111'),
      serverUrl: 'demo://offline',
      isDemo: true,
    );
  }

  @override
  Future<(StaffUser, CompanyInfo)> fetchMe() async {
    final s = await login(serverUrl: 'demo://offline', identifier: '', password: '');
    return (s.user, s.company);
  }

  @override
  Future<void> logout() async {}

  @override
  Future<DashboardData> fetchDashboard() async {
    final unpaid = _invoices.where((i) => i.status == 'unpaid').toList();
    final overdue = _invoices.where((i) => i.status == 'overdue').toList();
    final unpaidSum = unpaid.fold<double>(0, (s, i) => s + (double.tryParse(i.totalAmount) ?? 0));
    final overdueSum = overdue.fold<double>(0, (s, i) => s + (double.tryParse(i.totalAmount) ?? 0));

    return DashboardData(
      totalCustomers: _customers.length + 314,
      activeSubscriptions: _customers.where((c) => c.primaryStatus == 'active').length + 315,
      isolatedSubscriptions: _customers.where((c) => c.primaryStatus == 'isolated').length + 6,
      unpaidInvoices: unpaid.length,
      overdueInvoices: overdue.length,
      unpaidTotal: unpaidSum,
      overdueTotal: overdueSum,
      openTickets: _tickets.where((t) => t.status != 'resolved' && t.status != 'closed').length,
      activeRouters: _routers.length,
      onlineRouters: _routers.where((r) => r.isReachable).length,
      pendingSyncCount: 0,
      paidGross: 43900000,
      paidNet: 42850000,
      schedulerStatus: 'healthy',
      workerStatus: 'healthy',
      failedJobs: 0,
      monthlyRevenue: const [
        MonthlyRevenuePoint(key: '2026-07', label: 'Jul', gross: 34900000, fee: 700000, net: 34200000, txCount: 142),
        MonthlyRevenuePoint(key: '2026-08', label: 'Agu', gross: 36900000, fee: 800000, net: 36100000, txCount: 151),
        MonthlyRevenuePoint(key: '2026-09', label: 'Sep', gross: 39200000, fee: 800000, net: 38400000, txCount: 162),
        MonthlyRevenuePoint(key: '2026-10', label: 'Okt', gross: 40700000, fee: 900000, net: 39800000, txCount: 170),
        MonthlyRevenuePoint(key: '2026-11', label: 'Nov', gross: 42100000, fee: 900000, net: 41200000, txCount: 176),
        MonthlyRevenuePoint(key: '2026-12', label: 'Des', gross: 43900000, fee: 1050000, net: 42850000, txCount: 185),
      ],
      recentInvoices: _invoices
          .where((i) => i.isPayable)
          .map(
            (i) => DashboardInvoiceRow(
              id: i.id,
              invoiceNumber: i.invoiceNumber,
              customerId: i.customerId,
              customerName: i.customerName,
              customerCode: i.customerCode,
              totalAmount: i.totalAmount,
              status: i.status,
              dueDate: i.dueDate,
              smartPaymentUrl: i.smartPaymentUrl,
            ),
          )
          .toList(),
    );
  }

  @override
  Future<CustomerListResult> fetchCustomers({
    String search = '',
    String status = 'all',
    int page = 1,
  }) async {
    final q = search.trim().toLowerCase();
    final filtered = _customers.where((c) {
      if (status != 'all' && status.isNotEmpty && c.primaryStatus != status) {
        return false;
      }
      if (q.isEmpty) return true;
      return c.fullName.toLowerCase().contains(q) ||
          c.customerCode.toLowerCase().contains(q) ||
          (c.primaryPppoe?.toLowerCase().contains(q) ?? false) ||
          (c.primaryIp?.contains(q) ?? false);
    }).toList();

    return CustomerListResult(
      customers: filtered,
      packages: const [
        SelectOption(id: 1, label: 'Home Hemat 20 Mbps — Rp 166.500'),
        SelectOption(id: 2, label: 'Home Fiber 30 Mbps — Rp 222.000'),
        SelectOption(id: 3, label: 'Family 50 Mbps — Rp 333.000'),
        SelectOption(id: 4, label: 'Bisnis 100 Mbps — Rp 555.000'),
      ],
      routers: _routers
          .map((r) => SelectOption(id: r.id, label: '${r.name} (${r.host})', extra: r.rosVersionType))
          .toList(),
      total: filtered.length,
    );
  }

  @override
  Future<CustomerDetail> fetchCustomerDetail(int customerId) async {
    final c = _customers.firstWhere(
      (e) => e.id == customerId,
      orElse: () => _customers.first,
    );
    return CustomerDetail(
      customer: c,
      subscriptions: [
        SubscriptionDetail(
          id: c.id * 10,
          serviceUsername: c.primaryPppoe ?? 'user@iqbill',
          staticIpAddress: c.primaryIp,
          lastConnectedIp: c.primaryIp,
          packageName: c.primaryPackage ?? 'Home Fiber 30 Mbps',
          routerName: c.primaryRouter ?? 'RTR-Pusat-01',
          status: c.primaryStatus ?? 'active',
          nextBillingDate: c.primaryNextBilling ?? '2027-01-15',
          mikrotikSyncStatus: 'synced',
        ),
      ],
      invoices: _invoices.where((i) => i.customerId == c.id).toList(),
      tickets: _tickets.where((t) => t.customerId == c.id).toList(),
    );
  }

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
  }) async {
    final id = _nextCustomerId++;
    final slug = fullName.toLowerCase().replaceAll(RegExp(r'[^a-z0-9]+'), '.');
    _customers.insert(
      0,
      CustomerSummary(
        id: id,
        customerCode: 'IQ-002${40 + id}',
        fullName: fullName,
        phoneWhatsapp: phoneWhatsapp,
        installationAddress: installationAddress,
        latitude: latitude,
        longitude: longitude,
        primaryStatus: paymentMethod == 'cash' ? 'active' : 'pending_installation',
        primaryPackage: 'Home Fiber 30 Mbps',
        primaryRouter: 'RTR-Pusat-01',
        primaryPppoe: '$slug@iqbill',
        primaryIp: '10.20.4.${200 + id}',
        primaryNextBilling: '2027-01-31',
      ),
    );
    return 'Pelanggan $fullName berhasil didaftarkan & PPPoE diprovision.';
  }

  @override
  Future<String> provisionSubscription(int subscriptionId, String action) async {
    final custId = subscriptionId ~/ 10;
    final idx = _customers.indexWhere((c) => c.id == custId);
    if (idx >= 0) {
      final c = _customers[idx];
      final nextStatus = action == 'isolate' ? 'isolated' : 'active';
      _customers[idx] = CustomerSummary(
        id: c.id,
        customerCode: c.customerCode,
        fullName: c.fullName,
        phoneWhatsapp: c.phoneWhatsapp,
        installationAddress: c.installationAddress,
        latitude: c.latitude,
        longitude: c.longitude,
        primaryStatus: nextStatus,
        primaryPackage: c.primaryPackage,
        primaryRouter: c.primaryRouter,
        primaryPppoe: c.primaryPppoe,
        primaryIp: c.primaryIp,
        primaryNextBilling: c.primaryNextBilling,
      );
    }
    return action == 'isolate'
        ? 'PPPoE pelanggan berhasil diisolir di MikroTik.'
        : 'PPPoE pelanggan dipulihkan & sinkron.';
  }

  @override
  Future<List<InvoiceItem>> fetchInvoices({
    String search = '',
    String status = 'all',
    int page = 1,
  }) async {
    final q = search.trim().toLowerCase();
    return _invoices.where((inv) {
      if (status != 'all' && status.isNotEmpty && inv.status != status) {
        return false;
      }
      if (q.isEmpty) return true;
      return inv.customerName.toLowerCase().contains(q) ||
          inv.invoiceNumber.toLowerCase().contains(q);
    }).toList();
  }

  @override
  Future<String> receiveCashPayment(int invoiceId) async {
    final idx = _invoices.indexWhere((i) => i.id == invoiceId);
    if (idx >= 0) {
      final inv = _invoices[idx];
      _invoices[idx] = InvoiceItem(
        id: inv.id,
        invoiceNumber: inv.invoiceNumber,
        customerId: inv.customerId,
        customerCode: inv.customerCode,
        customerName: inv.customerName,
        customerPhone: inv.customerPhone,
        packageName: inv.packageName,
        billingPeriodStart: inv.billingPeriodStart,
        billingPeriodEnd: inv.billingPeriodEnd,
        totalAmount: inv.totalAmount,
        status: 'paid',
        dueDate: inv.dueDate,
        paidAt: DateTime.now().toIso8601String(),
        smartPaymentUrl: inv.smartPaymentUrl,
      );
      final cIdx = _customers.indexWhere((c) => c.id == inv.customerId);
      if (cIdx >= 0 && _customers[cIdx].primaryStatus == 'isolated') {
        final c = _customers[cIdx];
        _customers[cIdx] = CustomerSummary(
          id: c.id,
          customerCode: c.customerCode,
          fullName: c.fullName,
          phoneWhatsapp: c.phoneWhatsapp,
          installationAddress: c.installationAddress,
          latitude: c.latitude,
          longitude: c.longitude,
          primaryStatus: 'active',
          primaryPackage: c.primaryPackage,
          primaryRouter: c.primaryRouter,
          primaryPppoe: c.primaryPppoe,
          primaryIp: c.primaryIp,
          primaryNextBilling: '2027-01-31',
        );
      }
    }
    return 'Pembayaran tunai dicatat, layanan aktif & kuitansi WA terkirim.';
  }

  @override
  Future<MikrotikPppoeData> fetchMikrotikPppoe({int? routerId}) async {
    final selected = routerId ?? _routers.first.id;
    final sessions = List<PppoeSession>.from(_sessionsByRouter[selected] ?? const []);
    final secrets = sessions
        .map(
          (s) => PppoeSecret(
            id: s.id,
            name: s.name,
            profile: 'Home-30M',
            disabled: false,
            remoteAddress: s.address,
          ),
        )
        .toList();
    return MikrotikPppoeData(
      routers: _routers,
      selectedRouterId: selected,
      activeSessions: sessions,
      secrets: secrets,
    );
  }

  @override
  Future<TrafficSample> fetchTraffic({
    required int routerId,
    required String username,
  }) async {
    return TrafficSample(
      rxMbps: 110 + _rng.nextDouble() * 55,
      txMbps: 26 + _rng.nextDouble() * 24,
    );
  }

  @override
  Future<String> disconnectPppoeSession({
    required int routerId,
    required String sessionId,
  }) async {
    _sessionsByRouter[routerId]?.removeWhere((s) => s.id == sessionId);
    return 'Sesi PPPoE berhasil diputuskan.';
  }

  @override
  Future<String> reconcileRouter(int routerId) async {
    final router = _routers.firstWhere((r) => r.id == routerId, orElse: () => _routers.first);
    return 'Rekonsiliasi ${router.name} selesai: semua secret sinkron.';
  }

  @override
  Future<List<TicketItem>> fetchTickets({
    String search = '',
    String status = 'all',
  }) async {
    final q = search.trim().toLowerCase();
    return _tickets.where((t) {
      if (status != 'all' && status.isNotEmpty && t.status != status) return false;
      if (q.isEmpty) return true;
      return t.subject.toLowerCase().contains(q) ||
          t.customerName.toLowerCase().contains(q) ||
          t.ticketNumber.toLowerCase().contains(q);
    }).toList();
  }

  @override
  Future<TicketDetail> fetchTicketDetail(int ticketId) async {
    final t = _tickets.firstWhere((e) => e.id == ticketId, orElse: () => _tickets.first);
    final c = _customers.firstWhere((e) => e.id == t.customerId, orElse: () => _customers.first);
    return TicketDetail(
      id: t.id,
      ticketNumber: t.ticketNumber,
      subject: t.subject,
      description: t.subject,
      priority: t.priority,
      status: t.status,
      assignedToName: t.assignedToName,
      customerName: c.fullName,
      customerCode: c.customerCode,
      customerPhone: c.phoneWhatsapp,
      packageName: c.primaryPackage,
      replies: List<TicketReplyItem>.from(_repliesByTicket[t.id] ?? const []),
    );
  }

  @override
  Future<String> claimTicket(int ticketId) async {
    final idx = _tickets.indexWhere((t) => t.id == ticketId);
    if (idx >= 0) {
      final t = _tickets[idx];
      _tickets[idx] = TicketItem(
        id: t.id,
        ticketNumber: t.ticketNumber,
        customerId: t.customerId,
        customerName: t.customerName,
        customerCode: t.customerCode,
        subject: t.subject,
        priority: t.priority,
        status: t.status == 'open' ? 'in_progress' : t.status,
        assignedToName: 'Nasrul Admin',
        createdAt: t.createdAt,
      );
    }
    return 'Tiket berhasil diklaim untuk ditangani.';
  }

  @override
  Future<TicketReplyItem> replyTicket({
    required int ticketId,
    required String message,
    bool isInternalNote = false,
  }) async {
    final item = TicketReplyItem(
      id: _nextReplyId++,
      userName: 'Nasrul Admin',
      userRole: 'super_admin',
      message: message.trim(),
      isInternalNote: isInternalNote,
      createdAt: 'Baru saja',
    );
    _repliesByTicket.putIfAbsent(ticketId, () => []).add(item);
    return item;
  }

  @override
  Future<String> updateTicketStatus({
    required int ticketId,
    required String status,
    String? resolutionNotes,
  }) async {
    final idx = _tickets.indexWhere((t) => t.id == ticketId);
    if (idx >= 0) {
      final t = _tickets[idx];
      _tickets[idx] = TicketItem(
        id: t.id,
        ticketNumber: t.ticketNumber,
        customerId: t.customerId,
        customerName: t.customerName,
        customerCode: t.customerCode,
        subject: t.subject,
        priority: t.priority,
        status: status,
        assignedToName: t.assignedToName,
        createdAt: t.createdAt,
      );
    }
    return 'Status tiket diperbarui menjadi ${statusLabel(status)}.';
  }
}
