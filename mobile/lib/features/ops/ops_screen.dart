import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';
import 'ticket_detail_screen.dart';

class OpsScreen extends StatefulWidget {
  const OpsScreen({
    super.key,
    required this.controller,
    required this.onOpenReceiveCash,
  });

  final AppController controller;
  final Future<void> Function(
    int invoiceId,
    String customerName,
    String invoiceNumber,
    String amount,
  ) onOpenReceiveCash;

  @override
  State<OpsScreen> createState() => OpsScreenState();
}

class OpsScreenState extends State<OpsScreen> {
  String _section = 'invoices'; // invoices | tickets
  List<InvoiceItem> _invoices = const [];
  List<TicketItem> _tickets = const [];
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    reload();
  }

  void openSection(String section) {
    setState(() => _section = section);
    reload();
  }

  Future<void> reload() async {
    setState(() {
      _loading = _invoices.isEmpty && _tickets.isEmpty;
      _error = null;
    });
    try {
      final results = await Future.wait([
        widget.controller.api.fetchInvoices(),
        widget.controller.api.fetchTickets(),
      ]);
      if (!mounted) return;
      setState(() {
        _invoices = results[0] as List<InvoiceItem>;
        _tickets = results[1] as List<TicketItem>;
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

  Future<void> _sendPaymentLinkWa(InvoiceItem inv) async {
    final text =
        'Halo ${inv.customerName}, berikut link pembayaran tagihan ${inv.invoiceNumber} sebesar ${formatRupiahString(inv.totalAmount)}: ${inv.smartPaymentUrl}';
    final uri = buildWhatsAppUri(inv.customerPhone, text: text);
    if (uri != null && await launchUrl(uri, mode: LaunchMode.externalApplication)) {
      return;
    }
    await Clipboard.setData(ClipboardData(text: inv.smartPaymentUrl));
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(content: Text('Link pembayaran disalin ke clipboard')),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final canFinance = widget.controller.session?.user.canManageFinance ?? false;
    final unpaidCount = _invoices.where((i) => i.isPayable).length;

    return RefreshIndicator(
      onRefresh: reload,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 100),
        children: [
          SegmentedButton<String>(
            segments: [
              ButtonSegment(
                value: 'invoices',
                label: Text('Tagihan ($unpaidCount Aktif)'),
                icon: const Icon(Icons.receipt_long_rounded),
              ),
              ButtonSegment(
                value: 'tickets',
                label: Text('Tiket (${_tickets.length})'),
                icon: const Icon(Icons.support_agent_rounded),
              ),
            ],
            selected: {_section},
            onSelectionChanged: (s) => setState(() => _section = s.first),
          ),
          const SizedBox(height: 14),
          if (_loading)
            const Padding(
              padding: EdgeInsets.all(36),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (_error != null)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(18),
                child: Column(
                  children: [
                    Text(_error!, style: TextStyle(color: scheme.error)),
                    const SizedBox(height: 10),
                    FilledButton.tonal(
                      onPressed: reload,
                      child: const Text('Muat Ulang'),
                    ),
                  ],
                ),
              ),
            )
          else if (_section == 'invoices')
            ..._buildInvoiceCards(scheme, canFinance)
          else
            ..._buildTicketCards(scheme),
        ],
      ),
    );
  }

  List<Widget> _buildInvoiceCards(ColorScheme scheme, bool canFinance) {
    if (_invoices.isEmpty) {
      return [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Text(
              'Belum ada tagihan tercatat.',
              textAlign: TextAlign.center,
              style: TextStyle(color: scheme.onSurfaceVariant),
            ),
          ),
        ),
      ];
    }

    return _invoices
        .map(
          (inv) => Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Card(
              child: Padding(
                padding: const EdgeInsets.all(14),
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
                                inv.customerName,
                                style: const TextStyle(
                                  fontWeight: FontWeight.w700,
                                  fontSize: 14,
                                ),
                              ),
                              const SizedBox(height: 2),
                              Text(
                                '${inv.invoiceNumber} • ${inv.packageName}',
                                style: TextStyle(
                                  fontSize: 12,
                                  color: scheme.onSurfaceVariant,
                                ),
                              ),
                            ],
                          ),
                        ),
                        StatusBadge(status: inv.status),
                      ],
                    ),
                    const Divider(height: 20),
                    Wrap(
                      alignment: WrapAlignment.spaceBetween,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      spacing: 10,
                      runSpacing: 10,
                      children: [
                        Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(
                              formatRupiahString(inv.totalAmount),
                              style: const TextStyle(
                                fontWeight: FontWeight.w800,
                                fontSize: 15,
                              ),
                            ),
                            Text(
                              'Tempo ${inv.dueDate}',
                              style: TextStyle(
                                fontSize: 12,
                                color: scheme.onSurfaceVariant,
                              ),
                            ),
                          ],
                        ),
                        if (inv.isPayable)
                          Wrap(
                            spacing: 8,
                            runSpacing: 6,
                            children: [
                              OutlinedButton(
                                style: OutlinedButton.styleFrom(
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 12,
                                    vertical: 8,
                                  ),
                                ),
                                onPressed: () => _sendPaymentLinkWa(inv),
                                child: const Text('Kirim WA'),
                              ),
                              if (canFinance)
                                FilledButton(
                                  style: FilledButton.styleFrom(
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: 14,
                                      vertical: 8,
                                    ),
                                  ),
                                  onPressed: () async {
                                    await widget.onOpenReceiveCash(
                                      inv.id,
                                      inv.customerName,
                                      inv.invoiceNumber,
                                      inv.totalAmount,
                                    );
                                    reload();
                                  },
                                  child: const Text('Tunai'),
                                ),
                            ],
                          ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          ),
        )
        .toList();
  }

  List<Widget> _buildTicketCards(ColorScheme scheme) {
    if (_tickets.isEmpty) {
      return [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Text(
              'Tidak ada tiket bantuan saat ini.',
              textAlign: TextAlign.center,
              style: TextStyle(color: scheme.onSurfaceVariant),
            ),
          ),
        ),
      ];
    }

    return _tickets
        .map(
          (t) => Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Card(
              child: InkWell(
                borderRadius: BorderRadius.circular(22),
                onTap: () async {
                  await Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => TicketDetailScreen(
                        controller: widget.controller,
                        ticketId: t.id,
                      ),
                    ),
                  );
                  reload();
                },
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Text(
                            t.ticketNumber,
                            style: TextStyle(
                              fontSize: 12,
                              fontFamily: 'monospace',
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                          StatusBadge(status: t.priority),
                        ],
                      ),
                      const SizedBox(height: 6),
                      Text(
                        t.subject,
                        style: const TextStyle(
                          fontWeight: FontWeight.w700,
                          fontSize: 14,
                        ),
                      ),
                      const SizedBox(height: 8),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Expanded(
                            child: Text(
                              '${t.customerName}${t.assignedToName != null ? ' • ${t.assignedToName}' : ''}',
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(
                                fontSize: 12,
                                color: scheme.onSurfaceVariant,
                              ),
                            ),
                          ),
                          StatusBadge(status: t.status),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        )
        .toList();
  }
}
