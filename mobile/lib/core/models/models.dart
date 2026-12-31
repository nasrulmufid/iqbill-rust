class StaffUser {
  const StaffUser({
    required this.id,
    required this.name,
    required this.role,
    required this.canManageFinance,
    required this.canManageNoc,
    this.email,
    this.username,
    this.phone,
  });

  final int id;
  final String name;
  final String role;
  final bool canManageFinance;
  final bool canManageNoc;
  final String? email;
  final String? username;
  final String? phone;

  String get roleLabel {
    switch (role) {
      case 'super_admin':
        return 'Super Admin';
      case 'finance':
        return 'Finance';
      case 'noc':
        return 'NOC / Teknisi';
      default:
        return role;
    }
  }

  factory StaffUser.fromJson(Map<String, dynamic> json) {
    return StaffUser(
      id: (json['id'] as num).toInt(),
      name: (json['name'] ?? '').toString(),
      role: (json['role'] ?? 'noc').toString(),
      canManageFinance: json['can_manage_finance'] == true,
      canManageNoc: json['can_manage_noc'] == true,
      email: json['email']?.toString(),
      username: json['username']?.toString(),
      phone: json['phone']?.toString(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'role': role,
        'can_manage_finance': canManageFinance,
        'can_manage_noc': canManageNoc,
        'email': email,
        'username': username,
        'phone': phone,
      };
}

class CompanyInfo {
  const CompanyInfo({required this.name, this.phone});

  final String name;
  final String? phone;

  factory CompanyInfo.fromJson(Map<String, dynamic> json) {
    return CompanyInfo(
      name: (json['name'] ?? 'IQ Bill').toString(),
      phone: json['phone']?.toString(),
    );
  }

  Map<String, dynamic> toJson() => {'name': name, 'phone': phone};
}

class AuthSession {
  const AuthSession({
    required this.token,
    required this.user,
    required this.company,
    required this.serverUrl,
    this.isDemo = false,
  });

  final String token;
  final StaffUser user;
  final CompanyInfo company;
  final String serverUrl;
  final bool isDemo;
}

class MonthlyRevenuePoint {
  const MonthlyRevenuePoint({
    required this.key,
    required this.label,
    required this.gross,
    required this.fee,
    required this.net,
    required this.txCount,
  });

  final String key;
  final String label;
  final double gross;
  final double fee;
  final double net;
  final int txCount;

  factory MonthlyRevenuePoint.fromJson(Map<String, dynamic> json) {
    return MonthlyRevenuePoint(
      key: (json['key'] ?? '').toString(),
      label: (json['label'] ?? '').toString(),
      gross: (json['gross'] as num? ?? 0).toDouble(),
      fee: (json['fee'] as num? ?? 0).toDouble(),
      net: (json['net'] as num? ?? 0).toDouble(),
      txCount: (json['tx_count'] as num? ?? 0).toInt(),
    );
  }
}

class DashboardInvoiceRow {
  const DashboardInvoiceRow({
    required this.id,
    required this.invoiceNumber,
    required this.customerId,
    required this.customerName,
    required this.customerCode,
    required this.totalAmount,
    required this.status,
    required this.dueDate,
    required this.smartPaymentUrl,
  });

  final int id;
  final String invoiceNumber;
  final int customerId;
  final String customerName;
  final String customerCode;
  final String totalAmount;
  final String status;
  final String dueDate;
  final String smartPaymentUrl;

  factory DashboardInvoiceRow.fromJson(Map<String, dynamic> json) {
    return DashboardInvoiceRow(
      id: (json['id'] as num).toInt(),
      invoiceNumber: (json['invoice_number'] ?? '').toString(),
      customerId: (json['customer_id'] as num? ?? 0).toInt(),
      customerName: (json['customer_name'] ?? '-').toString(),
      customerCode: (json['customer_code'] ?? '').toString(),
      totalAmount: (json['total_amount'] ?? '0').toString(),
      status: (json['status'] ?? 'unpaid').toString(),
      dueDate: (json['due_date'] ?? '').toString(),
      smartPaymentUrl: (json['smart_payment_url'] ?? '').toString(),
    );
  }
}

class DashboardData {
  const DashboardData({
    required this.totalCustomers,
    required this.activeSubscriptions,
    required this.isolatedSubscriptions,
    required this.unpaidInvoices,
    required this.overdueInvoices,
    required this.unpaidTotal,
    required this.overdueTotal,
    required this.openTickets,
    required this.activeRouters,
    required this.onlineRouters,
    required this.pendingSyncCount,
    required this.paidGross,
    required this.paidNet,
    required this.schedulerStatus,
    required this.workerStatus,
    required this.failedJobs,
    required this.monthlyRevenue,
    required this.recentInvoices,
  });

  final int totalCustomers;
  final int activeSubscriptions;
  final int isolatedSubscriptions;
  final int unpaidInvoices;
  final int overdueInvoices;
  final double unpaidTotal;
  final double overdueTotal;
  final int openTickets;
  final int activeRouters;
  final int onlineRouters;
  final int pendingSyncCount;
  final double paidGross;
  final double paidNet;
  final String schedulerStatus;
  final String workerStatus;
  final int failedJobs;
  final List<MonthlyRevenuePoint> monthlyRevenue;
  final List<DashboardInvoiceRow> recentInvoices;

  factory DashboardData.fromJson(Map<String, dynamic> json) {
    final m = (json['metrics'] as Map<String, dynamic>? ?? {});
    final a = (json['automation'] as Map<String, dynamic>? ?? {});
    return DashboardData(
      totalCustomers: (m['total_customers'] as num? ?? 0).toInt(),
      activeSubscriptions: (m['active_subscriptions'] as num? ?? 0).toInt(),
      isolatedSubscriptions: (m['isolated_subscriptions'] as num? ?? 0).toInt(),
      unpaidInvoices: (m['unpaid_invoices'] as num? ?? 0).toInt(),
      overdueInvoices: (m['overdue_invoices'] as num? ?? 0).toInt(),
      unpaidTotal: (m['unpaid_total'] as num? ?? 0).toDouble(),
      overdueTotal: (m['overdue_total'] as num? ?? 0).toDouble(),
      openTickets: (m['open_tickets'] as num? ?? 0).toInt(),
      activeRouters: (m['active_routers'] as num? ?? 0).toInt(),
      onlineRouters: (m['online_routers'] as num? ?? 0).toInt(),
      pendingSyncCount: (m['pending_sync_count'] as num? ?? 0).toInt(),
      paidGross: (m['paid_gross'] as num? ?? 0).toDouble(),
      paidNet: (m['paid_net'] as num? ?? 0).toDouble(),
      schedulerStatus: (a['scheduler_status'] ?? 'unknown').toString(),
      workerStatus: (a['worker_status'] ?? 'unknown').toString(),
      failedJobs: (a['failed_jobs'] as num? ?? 0).toInt(),
      monthlyRevenue: ((json['monthly_revenue'] as List?) ?? const [])
          .map((e) => MonthlyRevenuePoint.fromJson(e as Map<String, dynamic>))
          .toList(),
      recentInvoices: ((json['recent_invoices'] as List?) ?? const [])
          .map((e) => DashboardInvoiceRow.fromJson(e as Map<String, dynamic>))
          .toList(),
    );
  }
}

class SelectOption {
  const SelectOption({required this.id, required this.label, this.extra});

  final int id;
  final String label;
  final String? extra;

  factory SelectOption.fromJson(Map<String, dynamic> json) {
    return SelectOption(
      id: (json['id'] as num).toInt(),
      label: (json['label'] ?? '').toString(),
      extra: json['extra']?.toString(),
    );
  }
}

class CustomerSummary {
  const CustomerSummary({
    required this.id,
    required this.customerCode,
    required this.fullName,
    required this.phoneWhatsapp,
    required this.installationAddress,
    this.email,
    this.latitude,
    this.longitude,
    this.primaryStatus,
    this.primaryPackage,
    this.primaryRouter,
    this.primaryPppoe,
    this.primaryIp,
    this.primaryNextBilling,
  });

  final int id;
  final String customerCode;
  final String fullName;
  final String phoneWhatsapp;
  final String installationAddress;
  final String? email;
  final String? latitude;
  final String? longitude;
  final String? primaryStatus;
  final String? primaryPackage;
  final String? primaryRouter;
  final String? primaryPppoe;
  final String? primaryIp;
  final String? primaryNextBilling;

  String get initials {
    final parts = fullName.trim().split(RegExp(r'\s+')).where((e) => e.isNotEmpty).toList();
    if (parts.isEmpty) return 'IQ';
    if (parts.length == 1) return parts.first.substring(0, parts.first.length.clamp(1, 2)).toUpperCase();
    return '${parts[0][0]}${parts[1][0]}'.toUpperCase();
  }

  factory CustomerSummary.fromJson(Map<String, dynamic> json) {
    return CustomerSummary(
      id: (json['id'] as num).toInt(),
      customerCode: (json['customer_code'] ?? '').toString(),
      fullName: (json['full_name'] ?? '').toString(),
      phoneWhatsapp: (json['phone_whatsapp'] ?? '').toString(),
      installationAddress: (json['installation_address'] ?? '').toString(),
      email: json['email']?.toString(),
      latitude: json['latitude']?.toString(),
      longitude: json['longitude']?.toString(),
      primaryStatus: json['primary_status']?.toString(),
      primaryPackage: json['primary_package']?.toString(),
      primaryRouter: json['primary_router']?.toString(),
      primaryPppoe: json['primary_pppoe']?.toString(),
      primaryIp: json['primary_ip']?.toString(),
      primaryNextBilling: json['primary_next_billing']?.toString(),
    );
  }
}

class CustomerListResult {
  const CustomerListResult({
    required this.customers,
    required this.packages,
    required this.routers,
    required this.total,
  });

  final List<CustomerSummary> customers;
  final List<SelectOption> packages;
  final List<SelectOption> routers;
  final int total;

  factory CustomerListResult.fromJson(Map<String, dynamic> json) {
    final pagination = json['pagination'] as Map<String, dynamic>? ?? {};
    return CustomerListResult(
      customers: ((json['customers'] as List?) ?? const [])
          .map((e) => CustomerSummary.fromJson(e as Map<String, dynamic>))
          .toList(),
      packages: ((json['packages'] as List?) ?? const [])
          .map((e) => SelectOption.fromJson(e as Map<String, dynamic>))
          .toList(),
      routers: ((json['routers'] as List?) ?? const [])
          .map((e) => SelectOption.fromJson(e as Map<String, dynamic>))
          .toList(),
      total: (pagination['total'] as num? ?? 0).toInt(),
    );
  }
}

class SubscriptionDetail {
  const SubscriptionDetail({
    required this.id,
    required this.serviceUsername,
    required this.packageName,
    required this.routerName,
    required this.status,
    required this.nextBillingDate,
    required this.mikrotikSyncStatus,
    this.staticIpAddress,
    this.lastConnectedIp,
  });

  final int id;
  final String serviceUsername;
  final String packageName;
  final String routerName;
  final String status;
  final String nextBillingDate;
  final String mikrotikSyncStatus;
  final String? staticIpAddress;
  final String? lastConnectedIp;

  factory SubscriptionDetail.fromJson(Map<String, dynamic> json) {
    return SubscriptionDetail(
      id: (json['id'] as num).toInt(),
      serviceUsername: (json['service_username'] ?? '').toString(),
      packageName: (json['package_name'] ?? '-').toString(),
      routerName: (json['router_name'] ?? '-').toString(),
      status: (json['status'] ?? 'active').toString(),
      nextBillingDate: (json['next_billing_date'] ?? '').toString(),
      mikrotikSyncStatus: (json['mikrotik_sync_status'] ?? 'synced').toString(),
      staticIpAddress: json['static_ip_address']?.toString(),
      lastConnectedIp: json['last_connected_ip']?.toString(),
    );
  }
}

class CustomerDetail {
  const CustomerDetail({
    required this.customer,
    required this.subscriptions,
    required this.invoices,
    required this.tickets,
  });

  final CustomerSummary customer;
  final List<SubscriptionDetail> subscriptions;
  final List<InvoiceItem> invoices;
  final List<TicketItem> tickets;

  factory CustomerDetail.fromJson(Map<String, dynamic> json) {
    final cust = CustomerSummary.fromJson(json['customer'] as Map<String, dynamic>);
    return CustomerDetail(
      customer: cust,
      subscriptions: ((json['subscriptions'] as List?) ?? const [])
          .map((e) => SubscriptionDetail.fromJson(e as Map<String, dynamic>))
          .toList(),
      invoices: ((json['invoices'] as List?) ?? const [])
          .map((e) {
            final map = Map<String, dynamic>.from(e as Map<String, dynamic>);
            map.putIfAbsent('customer_id', () => cust.id);
            map.putIfAbsent('customer_name', () => cust.fullName);
            map.putIfAbsent('customer_code', () => cust.customerCode);
            map.putIfAbsent('customer_phone', () => cust.phoneWhatsapp);
            return InvoiceItem.fromJson(map);
          })
          .toList(),
      tickets: ((json['tickets'] as List?) ?? const [])
          .map((e) {
            final map = Map<String, dynamic>.from(e as Map<String, dynamic>);
            map.putIfAbsent('customer_id', () => cust.id);
            map.putIfAbsent('customer_name', () => cust.fullName);
            map.putIfAbsent('customer_code', () => cust.customerCode);
            return TicketItem.fromJson(map);
          })
          .toList(),
    );
  }
}

class InvoiceItem {
  const InvoiceItem({
    required this.id,
    required this.invoiceNumber,
    required this.customerId,
    required this.customerCode,
    required this.customerName,
    required this.customerPhone,
    required this.packageName,
    required this.billingPeriodStart,
    required this.billingPeriodEnd,
    required this.totalAmount,
    required this.status,
    required this.dueDate,
    required this.smartPaymentUrl,
    this.paidAt,
  });

  final int id;
  final String invoiceNumber;
  final int customerId;
  final String customerCode;
  final String customerName;
  final String customerPhone;
  final String packageName;
  final String billingPeriodStart;
  final String billingPeriodEnd;
  final String totalAmount;
  final String status;
  final String dueDate;
  final String smartPaymentUrl;
  final String? paidAt;

  bool get isPayable => status == 'unpaid' || status == 'overdue';

  factory InvoiceItem.fromJson(Map<String, dynamic> json) {
    return InvoiceItem(
      id: (json['id'] as num).toInt(),
      invoiceNumber: (json['invoice_number'] ?? '').toString(),
      customerId: (json['customer_id'] as num? ?? 0).toInt(),
      customerCode: (json['customer_code'] ?? '').toString(),
      customerName: (json['customer_name'] ?? '-').toString(),
      customerPhone: (json['customer_phone'] ?? '').toString(),
      packageName: (json['package_name'] ?? '-').toString(),
      billingPeriodStart: (json['billing_period_start'] ?? '').toString(),
      billingPeriodEnd: (json['billing_period_end'] ?? '').toString(),
      totalAmount: (json['total_amount'] ?? '0').toString(),
      status: (json['status'] ?? 'unpaid').toString(),
      dueDate: (json['due_date'] ?? '').toString(),
      smartPaymentUrl: (json['smart_payment_url'] ?? '').toString(),
      paidAt: json['paid_at']?.toString(),
    );
  }
}

class MikrotikRouterItem {
  const MikrotikRouterItem({
    required this.id,
    required this.name,
    required this.host,
    required this.rosVersionType,
    required this.isReachable,
  });

  final int id;
  final String name;
  final String host;
  final String rosVersionType;
  final bool isReachable;

  factory MikrotikRouterItem.fromJson(Map<String, dynamic> json) {
    return MikrotikRouterItem(
      id: (json['id'] as num).toInt(),
      name: (json['name'] ?? '').toString(),
      host: (json['host'] ?? '').toString(),
      rosVersionType: (json['ros_version_type'] ?? 'v7').toString(),
      isReachable: json['is_reachable'] == true,
    );
  }
}

class PppoeSession {
  const PppoeSession({
    required this.id,
    required this.name,
    required this.address,
    required this.uptime,
    required this.callerId,
    required this.service,
  });

  final String id;
  final String name;
  final String address;
  final String uptime;
  final String callerId;
  final String service;

  factory PppoeSession.fromJson(Map<String, dynamic> json) {
    return PppoeSession(
      id: (json['.id'] ?? json['id'] ?? '').toString(),
      name: (json['name'] ?? '').toString(),
      address: (json['address'] ?? '-').toString(),
      uptime: (json['uptime'] ?? '-').toString(),
      callerId: (json['caller-id'] ?? json['caller_id'] ?? '').toString(),
      service: (json['service'] ?? 'pppoe').toString(),
    );
  }
}

class PppoeSecret {
  const PppoeSecret({
    required this.id,
    required this.name,
    required this.profile,
    required this.disabled,
    this.remoteAddress,
  });

  final String id;
  final String name;
  final String profile;
  final bool disabled;
  final String? remoteAddress;

  factory PppoeSecret.fromJson(Map<String, dynamic> json) {
    final rawDisabled = json['disabled'];
    return PppoeSecret(
      id: (json['.id'] ?? json['id'] ?? '').toString(),
      name: (json['name'] ?? '').toString(),
      profile: (json['profile'] ?? '-').toString(),
      disabled: rawDisabled == true || rawDisabled == 'true',
      remoteAddress: (json['remote-address'] ?? json['remote_address'])?.toString(),
    );
  }
}

class MikrotikPppoeData {
  const MikrotikPppoeData({
    required this.routers,
    required this.selectedRouterId,
    required this.activeSessions,
    required this.secrets,
    this.errorMessage,
  });

  final List<MikrotikRouterItem> routers;
  final int? selectedRouterId;
  final List<PppoeSession> activeSessions;
  final List<PppoeSecret> secrets;
  final String? errorMessage;

  factory MikrotikPppoeData.fromJson(Map<String, dynamic> json) {
    return MikrotikPppoeData(
      routers: ((json['routers'] as List?) ?? const [])
          .map((e) => MikrotikRouterItem.fromJson(e as Map<String, dynamic>))
          .toList(),
      selectedRouterId: (json['selected_router_id'] as num?)?.toInt(),
      activeSessions: ((json['active_sessions'] as List?) ?? const [])
          .map((e) => PppoeSession.fromJson(e as Map<String, dynamic>))
          .toList(),
      secrets: ((json['secrets'] as List?) ?? const [])
          .map((e) => PppoeSecret.fromJson(e as Map<String, dynamic>))
          .toList(),
      errorMessage: json['error_message']?.toString(),
    );
  }
}

class TrafficSample {
  const TrafficSample({required this.rxMbps, required this.txMbps});

  final double rxMbps;
  final double txMbps;

  factory TrafficSample.fromJson(Map<String, dynamic> json) {
    final rxBps = (json['rx_bits_per_second'] as num? ?? 0).toDouble();
    final txBps = (json['tx_bits_per_second'] as num? ?? 0).toDouble();
    final rxMbps = json.containsKey('rx_mbps')
        ? (json['rx_mbps'] as num? ?? 0).toDouble()
        : rxBps / 1e6;
    final txMbps = json.containsKey('tx_mbps')
        ? (json['tx_mbps'] as num? ?? 0).toDouble()
        : txBps / 1e6;
    return TrafficSample(rxMbps: rxMbps, txMbps: txMbps);
  }
}

class TicketItem {
  const TicketItem({
    required this.id,
    required this.ticketNumber,
    required this.customerId,
    required this.customerName,
    required this.customerCode,
    required this.subject,
    required this.priority,
    required this.status,
    this.category = 'technical',
    this.assignedToName,
    this.createdAt = '',
  });

  final int id;
  final String ticketNumber;
  final int customerId;
  final String customerName;
  final String customerCode;
  final String subject;
  final String priority;
  final String status;
  final String category;
  final String? assignedToName;
  final String createdAt;

  factory TicketItem.fromJson(Map<String, dynamic> json) {
    return TicketItem(
      id: (json['id'] as num).toInt(),
      ticketNumber: (json['ticket_number'] ?? '').toString(),
      customerId: (json['customer_id'] as num? ?? 0).toInt(),
      customerName: (json['customer_name'] ?? '-').toString(),
      customerCode: (json['customer_code'] ?? '').toString(),
      subject: (json['subject'] ?? '').toString(),
      priority: (json['priority'] ?? 'medium').toString(),
      status: (json['status'] ?? 'open').toString(),
      category: (json['category'] ?? 'technical').toString(),
      assignedToName: json['assigned_to_name']?.toString(),
      createdAt: (json['created_at'] ?? '').toString(),
    );
  }
}

class TicketReplyItem {
  const TicketReplyItem({
    required this.id,
    required this.userName,
    required this.userRole,
    required this.message,
    required this.isInternalNote,
    this.createdAt,
  });

  final int id;
  final String userName;
  final String userRole;
  final String message;
  final bool isInternalNote;
  final String? createdAt;

  factory TicketReplyItem.fromJson(Map<String, dynamic> json) {
    return TicketReplyItem(
      id: (json['id'] as num).toInt(),
      userName: (json['user_name'] ?? 'User').toString(),
      userRole: (json['user_role'] ?? 'staff').toString(),
      message: (json['message'] ?? '').toString(),
      isInternalNote: json['is_internal_note'] == true,
      createdAt: json['created_at']?.toString(),
    );
  }
}

class TicketDetail {
  const TicketDetail({
    required this.id,
    required this.ticketNumber,
    required this.subject,
    required this.description,
    required this.priority,
    required this.status,
    required this.customerName,
    required this.customerCode,
    required this.customerPhone,
    required this.replies,
    this.assignedToName,
    this.packageName,
  });

  final int id;
  final String ticketNumber;
  final String subject;
  final String description;
  final String priority;
  final String status;
  final String customerName;
  final String customerCode;
  final String customerPhone;
  final String? assignedToName;
  final String? packageName;
  final List<TicketReplyItem> replies;

  factory TicketDetail.fromJson(Map<String, dynamic> json) {
    final t = json['ticket'] as Map<String, dynamic>? ?? {};
    final c = json['customer'] as Map<String, dynamic>? ?? {};
    return TicketDetail(
      id: (t['id'] as num).toInt(),
      ticketNumber: (t['ticket_number'] ?? '').toString(),
      subject: (t['subject'] ?? '').toString(),
      description: (t['description'] ?? '').toString(),
      priority: (t['priority'] ?? 'medium').toString(),
      status: (t['status'] ?? 'open').toString(),
      assignedToName: t['assigned_to_name']?.toString(),
      customerName: (c['full_name'] ?? '-').toString(),
      customerCode: (c['customer_code'] ?? '').toString(),
      customerPhone: (c['phone_whatsapp'] ?? '').toString(),
      packageName: json['package_name']?.toString(),
      replies: ((json['replies'] as List?) ?? const [])
          .map((e) => TicketReplyItem.fromJson(e as Map<String, dynamic>))
          .toList(),
    );
  }
}
