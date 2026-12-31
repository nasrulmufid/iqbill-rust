import 'package:material_ui/material_ui.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';
import '../../core/theme/iqbill_theme.dart';

class DashboardScreen extends StatefulWidget {
  const DashboardScreen({
    super.key,
    required this.controller,
    required this.onNavigateTab,
    required this.onOpenReceiveCash,
    required this.onQuickReconcile,
  });

  final AppController controller;
  final void Function(int tabIndex, {String? filter}) onNavigateTab;
  final Future<void> Function(int invoiceId, String customerName, String invoiceNumber, String amount)
      onOpenReceiveCash;
  final Future<void> Function() onQuickReconcile;

  @override
  State<DashboardScreen> createState() => DashboardScreenState();
}

class DashboardScreenState extends State<DashboardScreen> {
  DashboardData? _data;
  bool _loading = true;
  String? _error;
  bool _grossMode = false;
  int _selectedMonthIdx = 5;

  @override
  void initState() {
    super.initState();
    reload();
  }

  Future<void> reload() async {
    setState(() {
      _loading = _data == null;
      _error = null;
    });
    try {
      final result = await widget.controller.api.fetchDashboard();
      if (!mounted) return;
      setState(() {
        _data = result;
        if (result.monthlyRevenue.isNotEmpty) {
          _selectedMonthIdx = result.monthlyRevenue.length - 1;
        }
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = e.toString();
        _loading = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final sc = context.statusColors;

    if (_loading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_error != null && _data == null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.cloud_off_rounded, size: 42, color: scheme.error),
              const SizedBox(height: 12),
              Text(_error!, textAlign: TextAlign.center),
              const SizedBox(height: 16),
              FilledButton.tonal(
                onPressed: reload,
                child: const Text('Coba Lagi'),
              ),
            ],
          ),
        ),
      );
    }

    final data = _data!;
    final months = data.monthlyRevenue;
    final selectedMonth = months.isNotEmpty
        ? months[_selectedMonthIdx.clamp(0, months.length - 1)]
        : null;
    final headlineRevenue = selectedMonth != null
        ? (_grossMode ? selectedMonth.gross : selectedMonth.net)
        : (_grossMode ? data.paidGross : data.paidNet);
    final maxRevenue = months.fold<double>(
      1,
      (prev, p) {
        final v = _grossMode ? p.gross : p.net;
        return v > prev ? v : prev;
      },
    );

    return RefreshIndicator(
      onRefresh: reload,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 100),
        children: [
          // Violet Primary Container Hero Revenue Card
          Container(
            padding: const EdgeInsets.all(18),
            decoration: BoxDecoration(
              color: scheme.primaryContainer,
              borderRadius: BorderRadius.circular(26),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            'Pendapatan ${_grossMode ? 'Kotor (Gross)' : 'Bersih (Net)'}'
                            '${selectedMonth != null ? ' • ${selectedMonth.label}' : ''}',
                            style: TextStyle(
                              fontSize: 12,
                              fontWeight: FontWeight.w500,
                              color: scheme.onPrimaryContainer.withValues(alpha: 0.85),
                            ),
                          ),
                          const SizedBox(height: 4),
                          Text(
                            compactRupiah(headlineRevenue),
                            style: Theme.of(context).textTheme.headlineMedium?.copyWith(
                                  fontWeight: FontWeight.w800,
                                  color: scheme.onPrimaryContainer,
                                ),
                          ),
                        ],
                      ),
                    ),
                    Container(
                      padding: const EdgeInsets.all(3),
                      decoration: BoxDecoration(
                        color: scheme.surface,
                        borderRadius: BorderRadius.circular(999),
                      ),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          _MiniToggle(
                            label: 'Net',
                            selected: !_grossMode,
                            onTap: () => setState(() => _grossMode = false),
                          ),
                          _MiniToggle(
                            label: 'Gross',
                            selected: _grossMode,
                            onTap: () => setState(() => _grossMode = true),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
                if (months.isNotEmpty) ...[
                  const SizedBox(height: 16),
                  SizedBox(
                    height: 86,
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.end,
                      children: [
                        for (var i = 0; i < months.length; i++)
                          Expanded(
                            child: GestureDetector(
                              onTap: () => setState(() => _selectedMonthIdx = i),
                              child: Padding(
                                padding: const EdgeInsets.symmetric(horizontal: 4),
                                child: Column(
                                  mainAxisAlignment: MainAxisAlignment.end,
                                  children: [
                                    AnimatedContainer(
                                      duration: const Duration(milliseconds: 200),
                                      height: ((_grossMode ? months[i].gross : months[i].net) /
                                                  maxRevenue *
                                                  56)
                                              .clamp(12, 56),
                                      decoration: BoxDecoration(
                                        color: scheme.primary.withValues(
                                          alpha: i == _selectedMonthIdx ? 1.0 : 0.35,
                                        ),
                                        borderRadius: const BorderRadius.vertical(
                                          top: Radius.circular(10),
                                        ),
                                      ),
                                    ),
                                    const SizedBox(height: 6),
                                    Text(
                                      months[i].label,
                                      style: TextStyle(
                                        fontSize: 12,
                                        fontWeight: i == _selectedMonthIdx
                                            ? FontWeight.w700
                                            : FontWeight.w500,
                                        color: scheme.onPrimaryContainer,
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ],
              ],
            ),
          ),

          const SizedBox(height: 14),

          // 2x2 KPI Tonal Grid
          GridView.count(
            crossAxisCount: 2,
            shrinkWrap: true,
            physics: const NeverScrollableScrollPhysics(),
            mainAxisSpacing: 10,
            crossAxisSpacing: 10,
            childAspectRatio: 1.48,
            children: [
              _KpiCard(
                label: 'Pelanggan Aktif',
                value: '${data.activeSubscriptions}',
                caption: 'Total ${data.totalCustomers} terdaftar',
                captionColor: sc.success,
                onTap: () => widget.onNavigateTab(1, filter: 'active'),
              ),
              _KpiCard(
                label: 'Terisolir',
                value: '${data.isolatedSubscriptions}',
                caption: data.isolatedSubscriptions > 0
                    ? 'Perlu tindak lanjut'
                    : 'Semua lancar',
                captionColor: data.isolatedSubscriptions > 0 ? scheme.error : sc.success,
                onTap: () => widget.onNavigateTab(1, filter: 'isolated'),
              ),
              _KpiCard(
                label: 'Belum Lunas',
                value: compactRupiah(data.unpaidTotal + data.overdueTotal),
                caption: '${data.unpaidInvoices + data.overdueInvoices} invoice aktif',
                captionColor: sc.warning,
                onTap: () => widget.onNavigateTab(3, filter: 'invoices'),
              ),
              _KpiCard(
                label: 'Tiket Terbuka',
                value: '${data.openTickets}',
                caption: 'Helpdesk & NOC',
                captionColor: scheme.primary,
                onTap: () => widget.onNavigateTab(3, filter: 'tickets'),
              ),
            ],
          ),

          const SizedBox(height: 14),

          // System Health Strip
          Card(
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: Column(
                children: [
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      const Text(
                        'Kesehatan Sistem',
                        style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600),
                      ),
                      StatusBadge(
                        status: data.failedJobs == 0 &&
                                data.onlineRouters == data.activeRouters
                            ? 'healthy'
                            : 'open',
                      ),
                    ],
                  ),
                  const SizedBox(height: 10),
                  Row(
                    children: [
                      Expanded(
                        child: _HealthTile(
                          title: '${data.onlineRouters}/${data.activeRouters}',
                          subtitle: 'MikroTik',
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: _HealthTile(
                          title: data.schedulerStatus == 'healthy' ? 'Aktif' : data.schedulerStatus,
                          subtitle: 'Scheduler',
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: _HealthTile(
                          title: '${data.failedJobs} gagal',
                          subtitle: 'Queue Worker',
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),

          const SizedBox(height: 14),

          // Quick Actions Horizontal Pills
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: [
                if (data.recentInvoices.isNotEmpty &&
                    (widget.controller.session?.user.canManageFinance ?? false))
                  Padding(
                    padding: const EdgeInsets.only(right: 8),
                    child: FilledButton.tonalIcon(
                      onPressed: () {
                        final first = data.recentInvoices.first;
                        widget.onOpenReceiveCash(
                          first.id,
                          first.customerName,
                          first.invoiceNumber,
                          first.totalAmount,
                        );
                      },
                      icon: const Icon(Icons.payments_rounded, size: 18),
                      label: const Text('Terima Tunai'),
                    ),
                  ),
                if (widget.controller.session?.user.canManageNoc ?? false)
                  Padding(
                    padding: const EdgeInsets.only(right: 8),
                    child: FilledButton.tonalIcon(
                      onPressed: widget.onQuickReconcile,
                      icon: const Icon(Icons.sync_rounded, size: 18),
                      label: const Text('Sync MikroTik'),
                    ),
                  ),
                OutlinedButton.icon(
                  onPressed: () => widget.onNavigateTab(2),
                  icon: const Icon(Icons.router_rounded, size: 18),
                  label: const Text('Live PPPoE'),
                ),
              ],
            ),
          ),

          const SizedBox(height: 18),

          // Recent Unpaid Invoices
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(
                'Tagihan Perlu Diproses',
                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
              ),
              TextButton(
                onPressed: () => widget.onNavigateTab(3, filter: 'invoices'),
                child: const Text('Lihat semua'),
              ),
            ],
          ),
          const SizedBox(height: 6),
          if (data.recentInvoices.isEmpty)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(20),
                child: Text(
                  'Tidak ada tagihan belum lunas saat ini.',
                  style: TextStyle(color: scheme.onSurfaceVariant),
                ),
              ),
            )
          else
            ...data.recentInvoices.take(5).map(
                  (inv) => Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: Card(
                      child: InkWell(
                        borderRadius: BorderRadius.circular(22),
                        onTap: (widget.controller.session?.user.canManageFinance ?? false)
                            ? () => widget.onOpenReceiveCash(
                                  inv.id,
                                  inv.customerName,
                                  inv.invoiceNumber,
                                  inv.totalAmount,
                                )
                            : null,
                        child: Padding(
                          padding: const EdgeInsets.all(14),
                          child: Row(
                            children: [
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      inv.customerName,
                                      style: const TextStyle(
                                        fontWeight: FontWeight.w600,
                                        fontSize: 14,
                                      ),
                                    ),
                                    const SizedBox(height: 3),
                                    Text(
                                      '${inv.invoiceNumber} • Tempo ${inv.dueDate}',
                                      style: TextStyle(
                                        fontSize: 12,
                                        color: scheme.onSurfaceVariant,
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                              const SizedBox(width: 10),
                              Column(
                                crossAxisAlignment: CrossAxisAlignment.end,
                                children: [
                                  Text(
                                    formatRupiahString(inv.totalAmount),
                                    style: const TextStyle(
                                      fontWeight: FontWeight.w700,
                                      fontSize: 14,
                                    ),
                                  ),
                                  const SizedBox(height: 4),
                                  StatusBadge(status: inv.status),
                                ],
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
        ],
      ),
    );
  }
}

class _MiniToggle extends StatelessWidget {
  const _MiniToggle({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return GestureDetector(
      onTap: onTap,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 160),
        padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 5),
        decoration: BoxDecoration(
          color: selected ? scheme.primary : Colors.transparent,
          borderRadius: BorderRadius.circular(999),
        ),
        child: Text(
          label,
          style: TextStyle(
            fontSize: 12,
            fontWeight: FontWeight.w600,
            color: selected ? scheme.onPrimary : scheme.onSurfaceVariant,
          ),
        ),
      ),
    );
  }
}

class _KpiCard extends StatelessWidget {
  const _KpiCard({
    required this.label,
    required this.value,
    required this.caption,
    required this.captionColor,
    required this.onTap,
  });

  final String label;
  final String value;
  final String caption;
  final Color captionColor;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      child: InkWell(
        borderRadius: BorderRadius.circular(22),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(
                label,
                style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
              ),
              Text(
                value,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w800),
              ),
              Text(
                caption,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                  color: captionColor,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _HealthTile extends StatelessWidget {
  const _HealthTile({required this.title, required this.subtitle});

  final String title;
  final String subtitle;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 6),
      decoration: BoxDecoration(
        color: scheme.surfaceContainer,
        borderRadius: BorderRadius.circular(14),
      ),
      child: Column(
        children: [
          Text(
            title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 12),
          ),
          const SizedBox(height: 2),
          Text(
            subtitle,
            style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}
