import 'dart:convert';

import 'package:http/http.dart' as http;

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

