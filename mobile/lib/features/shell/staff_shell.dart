import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';
import '../customers/customer_detail_screen.dart';
import '../customers/customers_screen.dart';
import '../customers/onboard_customer_sheet.dart';
import '../dashboard/dashboard_screen.dart';
import '../mikrotik/mikrotik_screen.dart';
import '../ops/ops_screen.dart';

class StaffShell extends StatefulWidget {
  const StaffShell({super.key, required this.controller});

  final AppController controller;

  @override
  State<StaffShell> createState() => _StaffShellState();
}

class _StaffShellState extends State<StaffShell> {
  int _tabIndex = 0;
  final List<int> _tabHistory = [0];
  DateTime? _lastBackPressAt;

  final _dashboardKey = GlobalKey<DashboardScreenState>();
  final _customersKey = GlobalKey<CustomersScreenState>();
  final _mikrotikKey = GlobalKey<MikrotikScreenState>();
  final _opsKey = GlobalKey<OpsScreenState>();

  List<SelectOption> _packages = const [];
  List<SelectOption> _routers = const [];

  void _navigateTab(int index, {String? filter}) {
    if (index != _tabIndex) {
      if (_tabHistory.isEmpty || _tabHistory.last != index) {
        _tabHistory.add(index);
        if (_tabHistory.length > 20) {
          _tabHistory.removeAt(0);
        }
      }
      setState(() => _tabIndex = index);
    }
    if (index == 1 && filter != null) {
      _customersKey.currentState?.applyFilter(filter);
    } else if (index == 3 && filter != null) {
      _opsKey.currentState?.openSection(filter);
    }
  }

  void _handleBackPressed() {
    if (_tabHistory.length > 1) {
      _tabHistory.removeLast();
      setState(() => _tabIndex = _tabHistory.last);
      return;
    }

    if (_tabIndex != 0) {
      _tabHistory
        ..clear()
        ..add(0);
      setState(() => _tabIndex = 0);
      return;
    }

    final now = DateTime.now();
    if (_lastBackPressAt == null ||
        now.difference(_lastBackPressAt!) > const Duration(seconds: 2)) {
      _lastBackPressAt = now;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(
          const SnackBar(
            duration: Duration(seconds: 2),
            content: Text('Tekan kembali sekali lagi untuk keluar'),
          ),
        );
      return;
    }

    SystemNavigator.pop();
  }

  Future<void> _openReceiveCashSheet(
    int invoiceId,
    String customerName,
    String invoiceNumber,
    String amount,
  ) async {
    final scheme = Theme.of(context).colorScheme;
    final confirmed = await showModalBottomSheet<bool>(
      context: context,
      builder: (ctx) => Padding(
        padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              'KASIR TUNAI 1-TAP',
              style: TextStyle(
                fontSize: 12,
                fontWeight: FontWeight.w700,
                color: scheme.primary,
              ),
            ),
            const SizedBox(height: 2),
            Text(
              customerName,
              style: Theme.of(ctx)
                  .textTheme
                  .titleLarge
                  ?.copyWith(fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 2),
            Text(
              invoiceNumber,
              style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
            ),
            const SizedBox(height: 14),
            Container(
              padding: const EdgeInsets.all(14),
              decoration: BoxDecoration(
                color: scheme.surfaceContainer,
                borderRadius: BorderRadius.circular(16),
              ),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(
                    'Total Tagihan',
                    style: TextStyle(color: scheme.onSurfaceVariant),
                  ),
                  Text(
                    formatRupiahString(amount),
                    style: const TextStyle(
                      fontWeight: FontWeight.w800,
                      fontSize: 18,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 12),
            Text(
              'Pelunasan tunai otomatis memperpanjang masa aktif 1 siklus, memulihkan PPPoE jika terisolir, dan mengirim kuitansi ke WhatsApp.',
              style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
            ),
            const SizedBox(height: 16),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(true),
              child: Text('Konfirmasi Terima Tunai (${formatRupiahString(amount)})'),
            ),
          ],
        ),
      ),
    );

    if (confirmed != true) return;
    try {
      final msg = await widget.controller.api.receiveCashPayment(invoiceId);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      _dashboardKey.currentState?.reload();
      _customersKey.currentState?.reload();
      _opsKey.currentState?.reload();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  Future<void> _openOnboardingSheet() async {
    if (_packages.isEmpty || _routers.isEmpty) {
      try {
        final data = await widget.controller.api.fetchCustomers();
        _packages = data.packages;
        _routers = data.routers;
      } catch (_) {}
    }
    if (!mounted) return;

    final resultMsg = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      builder: (_) => OnboardCustomerSheet(
        controller: widget.controller,
        packages: _packages,
        routers: _routers,
      ),
    );

    if (resultMsg != null && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(resultMsg)));
      _dashboardKey.currentState?.reload();
      _customersKey.currentState?.reload();
      _navigateTab(1);
    }
  }

  Future<void> _openQuickSearch() async {
    final searchCtrl = TextEditingController();
    List<CustomerSummary> results = const [];
    try {
      final initial = await widget.controller.api.fetchCustomers();
      results = initial.customers;
    } catch (_) {}
    if (!mounted) return;

    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setSheetState) {
          return Padding(
            padding: EdgeInsets.fromLTRB(
              20,
              0,
              20,
              20 + MediaQuery.of(ctx).viewInsets.bottom,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  'Quick Customer Search',
                  style: Theme.of(ctx)
                      .textTheme
                      .titleMedium
                      ?.copyWith(fontWeight: FontWeight.w700),
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: searchCtrl,
                  autofocus: true,
                  decoration: const InputDecoration(
                    hintText: 'Ketik IQ-Code, nama, PPPoE, atau IP...',
                    prefixIcon: Icon(Icons.search_rounded),
                  ),
                  onChanged: (q) async {
                    try {
                      final res = await widget.controller.api.fetchCustomers(search: q);
                      setSheetState(() => results = res.customers);
                    } catch (_) {}
                  },
                ),
                const SizedBox(height: 12),
                ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 280),
                  child: ListView.separated(
                    shrinkWrap: true,
                    itemCount: results.length.clamp(0, 6),
                    separatorBuilder: (_, _) => const SizedBox(height: 6),
                    itemBuilder: (_, idx) {
                      final c = results[idx];
                      return ListTile(
                        shape: RoundedRectangleBorder(
                          borderRadius: BorderRadius.circular(16),
                        ),
                        tileColor: Theme.of(ctx).colorScheme.surfaceContainer,
                        title: Text(
                          c.fullName,
                          style: const TextStyle(
                            fontSize: 13,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        subtitle: Text(
                          '${c.customerCode}${c.primaryIp != null ? ' • ${c.primaryIp}' : ''}',
                          style: const TextStyle(fontSize: 12),
                        ),
                        trailing: StatusBadge(
                          status: c.primaryStatus ?? 'pending_installation',
                        ),
                        onTap: () {
                          Navigator.of(ctx).pop();
                          Navigator.of(context).push(
                            MaterialPageRoute<void>(
                              builder: (_) => CustomerDetailScreen(
                                controller: widget.controller,
                                customerId: c.id,
                              ),
                            ),
                          );
                        },
                      );
                    },
                  ),
                ),
              ],
            ),
          );
        },
      ),
    );
    searchCtrl.dispose();
  }

  Future<void> _quickReconcile() async {
    try {
      final pppoe = await widget.controller.api.fetchMikrotikPppoe();
      final rid = pppoe.selectedRouterId;
      if (rid == null) {
        if (!mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Belum ada router MikroTik aktif.')),
        );
        return;
      }
      final msg = await widget.controller.api.reconcileRouter(rid);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      _dashboardKey.currentState?.reload();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final session = widget.controller.session!;
    final user = session.user;

    final titles = [
      (session.company.name, user.roleLabel),
      ('Pelanggan', 'Pencarian & Status Layanan'),
      ('MikroTik NOC', 'PPPoE & Live Traffic'),
      ('Billing & Tiket', 'Kasir & Helpdesk'),
    ];
    final currentHeader = titles[_tabIndex];
    final showOnboardFab =
        user.canManageNoc && (_tabIndex == 0 || _tabIndex == 1);

    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) {
        if (didPop) return;
        _handleBackPressed();
      },
      child: Scaffold(
        appBar: AppBar(
          titleSpacing: 16,
          title: Row(
            children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(12),
                child: Image.asset(
                  'assets/images/iqbill-logo.png',
                  width: 38,
                  height: 38,
                  fit: BoxFit.cover,
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      currentHeader.$1,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: 16,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    Text(
                      currentHeader.$2,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 12,
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          actions: [
            IconButton.filledTonal(
              onPressed: _openQuickSearch,
              icon: const Icon(Icons.search_rounded),
              tooltip: 'Quick Search',
            ),
            const SizedBox(width: 4),
            IconButton.filledTonal(
              onPressed: widget.controller.toggleThemeMode,
              icon: Icon(
                widget.controller.themeMode == ThemeMode.dark
                    ? Icons.light_mode_rounded
                    : Icons.dark_mode_rounded,
              ),
              tooltip: 'Tema Light/Dark',
            ),
            PopupMenuButton<String>(
              icon: const Icon(Icons.more_vert_rounded),
              onSelected: (action) async {
                if (action == 'toggle_biometric') {
                  final next = !widget.controller.biometricEnabled;
                  final msg = await widget.controller.setBiometricEnabled(next);
                  if (!context.mounted) return;
                  ScaffoldMessenger.of(context)
                      .showSnackBar(SnackBar(content: Text(msg)));
                } else if (action == 'lock') {
                  widget.controller.lockWithBiometric();
                } else if (action == 'logout') {
                  await widget.controller.logout();
                }
              },
              itemBuilder: (_) => [
                PopupMenuItem(
                  enabled: false,
                  child: Text(
                    '${user.name} (${user.roleLabel})',
                    style: const TextStyle(fontWeight: FontWeight.w600),
                  ),
                ),
                const PopupMenuDivider(),
                if (widget.controller.canUseBiometrics)
                  PopupMenuItem(
                    value: 'toggle_biometric',
                    child: Row(
                      children: [
                        const Icon(Icons.fingerprint_rounded, size: 18),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            widget.controller.biometricEnabled
                                ? 'Nonaktifkan Biometrik'
                                : 'Aktifkan Login Biometrik',
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ],
                    ),
                  ),
                if (widget.controller.biometricEnabled &&
                    widget.controller.canUseBiometrics)
                  const PopupMenuItem(
                    value: 'lock',
                    child: Row(
                      children: [
                        Icon(Icons.lock_outline_rounded, size: 18),
                        SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            'Kunci Sesi (Biometrik)',
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ],
                    ),
                  ),
                const PopupMenuItem(
                  value: 'logout',
                  child: Row(
                    children: [
                      Icon(Icons.logout_rounded, size: 18),
                      SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          'Keluar & Hapus Sesi',
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ],
        ),
        body: IndexedStack(
          index: _tabIndex,
          children: [
            DashboardScreen(
              key: _dashboardKey,
              controller: widget.controller,
              onNavigateTab: _navigateTab,
              onOpenReceiveCash: _openReceiveCashSheet,
              onQuickReconcile: _quickReconcile,
            ),
            CustomersScreen(
              key: _customersKey,
              controller: widget.controller,
              onDataLoaded: (pkgs, routers) {
                _packages = pkgs;
                _routers = routers;
              },
            ),
            MikrotikScreen(
              key: _mikrotikKey,
              controller: widget.controller,
            ),
            OpsScreen(
              key: _opsKey,
              controller: widget.controller,
              onOpenReceiveCash: _openReceiveCashSheet,
            ),
          ],
        ),
        floatingActionButton: showOnboardFab
            ? FloatingActionButton.extended(
                onPressed: _openOnboardingSheet,
                icon: const Icon(Icons.person_add_alt_1_rounded),
                label: const Text('Pelanggan'),
              )
            : null,
        bottomNavigationBar: NavigationBar(
          selectedIndex: _tabIndex,
          onDestinationSelected: (idx) => _navigateTab(idx),
          destinations: const [
            NavigationDestination(
              icon: Icon(Icons.dashboard_outlined),
              selectedIcon: Icon(Icons.dashboard_rounded),
              label: 'Beranda',
            ),
            NavigationDestination(
              icon: Icon(Icons.people_outline_rounded),
              selectedIcon: Icon(Icons.people_rounded),
              label: 'Pelanggan',
            ),
            NavigationDestination(
              icon: Icon(Icons.router_outlined),
              selectedIcon: Icon(Icons.router_rounded),
              label: 'MikroTik',
            ),
            NavigationDestination(
              icon: Icon(Icons.receipt_long_outlined),
              selectedIcon: Icon(Icons.receipt_long_rounded),
              label: 'Billing',
            ),
          ],
        ),
      ),
    );
  }
}
