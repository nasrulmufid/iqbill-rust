import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';

class CustomerDetailScreen extends StatefulWidget {
  const CustomerDetailScreen({
    super.key,
    required this.controller,
    required this.customerId,
  });

  final AppController controller;
  final int customerId;

  @override
  State<CustomerDetailScreen> createState() => _CustomerDetailScreenState();
}

class _CustomerDetailScreenState extends State<CustomerDetailScreen> {
  CustomerDetail? _detail;
  bool _loading = true;
  bool _busy = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = _detail == null;
      _error = null;
    });
    try {
      final result = await widget.controller.api.fetchCustomerDetail(widget.customerId);
      if (!mounted) return;
      setState(() {
        _detail = result;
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

  Future<void> _provision(SubscriptionDetail sub, String action) async {
    setState(() => _busy = true);
    try {
      final msg = await widget.controller.api.provisionSubscription(sub.id, action);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      await _load();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _receiveCash(InvoiceItem invoice) async {
    setState(() => _busy = true);
    try {
      final msg = await widget.controller.api.receiveCashPayment(invoice.id);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      await _load();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _openUri(Uri? uri, String fallbackMsg) async {
    if (uri == null) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(fallbackMsg)));
      return;
    }
    final launched = await launchUrl(uri, mode: LaunchMode.externalApplication);
    if (!launched && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(fallbackMsg)));
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final user = widget.controller.session?.user;

    return Scaffold(
      appBar: AppBar(title: const Text('Detail Pelanggan')),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : _error != null && _detail == null
              ? Center(child: Text(_error!))
              : RefreshIndicator(
                  onRefresh: _load,
                  child: ListView(
                    padding: const EdgeInsets.all(16),
                    children: [
                      _buildHeaderCard(context, _detail!, scheme, user),
                      const SizedBox(height: 14),
                      if (_detail!.subscriptions.isNotEmpty) ...[
                        _buildSubscriptionCard(
                          context,
                          _detail!.subscriptions.first,
                          _detail!.customer,
                          scheme,
                        ),
                        const SizedBox(height: 14),
                      ],
                      if ((user?.canManageFinance ?? false) &&
                          _detail!.invoices.any((i) => i.isPayable)) ...[
                        Builder(
                          builder: (context) {
                            final inv = _detail!.invoices.firstWhere((i) => i.isPayable);
                            return FilledButton.icon(
                              onPressed: _busy ? null : () => _receiveCash(inv),
                              icon: const Icon(Icons.payments_rounded),
                              label: Text(
                                'Terima Tunai 1-Tap (${formatRupiahString(inv.totalAmount)})',
                              ),
                            );
                          },
                        ),
                        const SizedBox(height: 16),
                      ],
                      Text(
                        'Riwayat Tagihan',
                        style: Theme.of(context)
                            .textTheme
                            .titleSmall
                            ?.copyWith(fontWeight: FontWeight.w700),
                      ),
                      const SizedBox(height: 8),
                      if (_detail!.invoices.isEmpty)
                        Card(
                          child: Padding(
                            padding: const EdgeInsets.all(16),
                            child: Text(
                              'Belum ada tagihan.',
                              style: TextStyle(color: scheme.onSurfaceVariant),
                            ),
                          ),
                        )
                      else
                        ..._detail!.invoices.map(
                          (inv) => Padding(
                            padding: const EdgeInsets.only(bottom: 8),
                            child: Card(
                              child: ListTile(
                                title: Text(
                                  inv.invoiceNumber,
                                  style: const TextStyle(
                                    fontSize: 13,
                                    fontWeight: FontWeight.w600,
                                  ),
                                ),
                                subtitle: Text(
                                  'Tempo ${inv.dueDate}',
                                  style: const TextStyle(fontSize: 12),
                                ),
                                trailing: Column(
                                  mainAxisAlignment: MainAxisAlignment.center,
                                  crossAxisAlignment: CrossAxisAlignment.end,
                                  children: [
                                    Text(
                                      formatRupiahString(inv.totalAmount),
                                      style: const TextStyle(
                                        fontWeight: FontWeight.w700,
                                        fontSize: 13,
                                      ),
                                    ),
                                    const SizedBox(height: 2),
                                    StatusBadge(status: inv.status),
                                  ],
                                ),
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
    );
  }

  Widget _buildHeaderCard(
    BuildContext context,
    CustomerDetail detail,
    ColorScheme scheme,
    StaffUser? user,
  ) {
    final c = detail.customer;
    final sub = detail.subscriptions.isNotEmpty ? detail.subscriptions.first : null;
    final isIsolated = sub?.status == 'isolated';

    return Container(
      padding: const EdgeInsets.all(18),
      decoration: BoxDecoration(
        color: scheme.primaryContainer,
        borderRadius: BorderRadius.circular(24),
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
                      c.customerCode,
                      style: TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 12,
                        color: scheme.onPrimaryContainer.withValues(alpha: 0.8),
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      c.fullName,
                      style: Theme.of(context).textTheme.titleLarge?.copyWith(
                            fontWeight: FontWeight.w800,
                            color: scheme.onPrimaryContainer,
                          ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      c.phoneWhatsapp,
                      style: TextStyle(
                        fontSize: 13,
                        color: scheme.onPrimaryContainer.withValues(alpha: 0.9),
                      ),
                    ),
                  ],
                ),
              ),
              StatusBadge(status: sub?.status ?? 'pending_installation'),
            ],
          ),
          const SizedBox(height: 14),
          Row(
            children: [
              Expanded(
                child: _ActionPill(
                  icon: Icons.chat_rounded,
                  label: 'WhatsApp',
                  onTap: () => _openUri(
                    buildWhatsAppUri(c.phoneWhatsapp),
                    'Nomor WhatsApp tidak valid',
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _ActionPill(
                  icon: Icons.location_on_rounded,
                  label: 'Peta GPS',
                  onTap: () => _openUri(
                    buildMapsUri(c.latitude, c.longitude),
                    'Koordinat GPS belum tersimpan',
                  ),
                ),
              ),
              if (sub != null && (user?.canManageNoc ?? false)) ...[
                const SizedBox(width: 8),
                Expanded(
                  child: _ActionPill(
                    icon: isIsolated ? Icons.bolt_rounded : Icons.block_rounded,
                    label: isIsolated ? 'Pulihkan' : 'Isolir',
                    onTap: _busy
                        ? null
                        : () => _provision(sub, isIsolated ? 'restore' : 'isolate'),
                  ),
                ),
              ],
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildSubscriptionCard(
    BuildContext context,
    SubscriptionDetail sub,
    CustomerSummary customer,
    ColorScheme scheme,
  ) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'LANGGANAN & MIKROTIK',
              style: TextStyle(
                fontSize: 12,
                fontWeight: FontWeight.w700,
                color: scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(child: _InfoItem(label: 'Paket', value: sub.packageName)),
                Expanded(child: _InfoItem(label: 'Masa Aktif', value: sub.nextBillingDate)),
              ],
            ),
            const SizedBox(height: 10),
            Row(
              children: [
                Expanded(
                  child: _InfoItem(
                    label: 'PPPoE Secret',
                    value: sub.serviceUsername,
                    mono: true,
                  ),
                ),
                Expanded(
                  child: _InfoItem(
                    label: 'IP Statik / Terakhir',
                    value: sub.staticIpAddress ?? sub.lastConnectedIp ?? '-',
                    mono: true,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 10),
            Row(
              children: [
                Expanded(child: _InfoItem(label: 'Router', value: sub.routerName)),
                Expanded(child: _InfoItem(label: 'Sync MikroTik', value: sub.mikrotikSyncStatus)),
              ],
            ),
            const Divider(height: 24),
            Text(
              'Alamat: ${customer.installationAddress}',
              style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
            ),
          ],
        ),
      ),
    );
  }
}

class _ActionPill extends StatelessWidget {
  const _ActionPill({
    required this.icon,
    required this.label,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surface,
      borderRadius: BorderRadius.circular(14),
      child: InkWell(
        borderRadius: BorderRadius.circular(14),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 10, horizontal: 6),
          child: Column(
            children: [
              Icon(icon, size: 19, color: scheme.primary),
              const SizedBox(height: 4),
              Text(
                label,
                style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w600),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _InfoItem extends StatelessWidget {
  const _InfoItem({
    required this.label,
    required this.value,
    this.mono = false,
  });

  final String label;
  final String value;
  final bool mono;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          label,
          style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
        ),
        const SizedBox(height: 2),
        Text(
          value,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(
            fontSize: 13,
            fontWeight: FontWeight.w600,
            fontFamily: mono ? 'monospace' : null,
          ),
        ),
      ],
    );
  }
}
