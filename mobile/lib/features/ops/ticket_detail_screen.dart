import 'package:material_ui/material_ui.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';
import '../../core/theme/iqbill_theme.dart';

class TicketDetailScreen extends StatefulWidget {
  const TicketDetailScreen({
    super.key,
    required this.controller,
    required this.ticketId,
  });

  final AppController controller;
  final int ticketId;

  @override
  State<TicketDetailScreen> createState() => _TicketDetailScreenState();
}

class _TicketDetailScreenState extends State<TicketDetailScreen> {
  final _replyController = TextEditingController();
  TicketDetail? _detail;
  bool _loading = true;
  bool _sending = false;
  bool _isInternalNote = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _replyController.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    setState(() => _loading = _detail == null);
    try {
      final result = await widget.controller.api.fetchTicketDetail(widget.ticketId);
      if (!mounted) return;
      setState(() {
        _detail = result;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() => _loading = false);
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  Future<void> _claim() async {
    try {
      final msg = await widget.controller.api.claimTicket(widget.ticketId);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      _load();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  Future<void> _updateStatus(String nextStatus) async {
    try {
      final msg = await widget.controller.api.updateTicketStatus(
        ticketId: widget.ticketId,
        status: nextStatus,
      );
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      _load();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  Future<void> _sendReply() async {
    final text = _replyController.text.trim();
    if (text.isEmpty) return;
    setState(() => _sending = true);
    try {
      await widget.controller.api.replyTicket(
        ticketId: widget.ticketId,
        message: text,
        isInternalNote: _isInternalNote,
      );
      _replyController.clear();
      await _load();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final sc = context.statusColors;

    return Scaffold(
      appBar: AppBar(
        title: Text(_detail?.ticketNumber ?? 'Detail Tiket'),
        actions: [
          if (_detail != null)
            PopupMenuButton<String>(
              icon: const Icon(Icons.more_vert_rounded),
              onSelected: _updateStatus,
              itemBuilder: (_) => const [
                PopupMenuItem(value: 'in_progress', child: Text('Tandai Diproses')),
                PopupMenuItem(value: 'resolved', child: Text('Tandai Selesai')),
                PopupMenuItem(value: 'closed', child: Text('Tutup Tiket')),
              ],
            ),
        ],
      ),
      body: _loading || _detail == null
          ? const Center(child: CircularProgressIndicator())
          : Column(
              children: [
                Expanded(
                  child: ListView(
                    padding: const EdgeInsets.all(16),
                    children: [
                      Card(
                        child: Padding(
                          padding: const EdgeInsets.all(14),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                                children: [
                                  StatusBadge(status: _detail!.priority),
                                  StatusBadge(status: _detail!.status),
                                ],
                              ),
                              const SizedBox(height: 8),
                              Text(
                                _detail!.subject,
                                style: const TextStyle(
                                  fontWeight: FontWeight.w700,
                                  fontSize: 15,
                                ),
                              ),
                              const SizedBox(height: 4),
                              Text(
                                '${_detail!.customerName} (${_detail!.customerCode})',
                                style: TextStyle(
                                  fontSize: 12,
                                  color: scheme.onSurfaceVariant,
                                ),
                              ),
                              const SizedBox(height: 10),
                              Row(
                                children: [
                                  Expanded(
                                    child: Text(
                                      _detail!.assignedToName != null
                                          ? 'Ditangani: ${_detail!.assignedToName}'
                                          : 'Belum diklaim teknisi',
                                      style: TextStyle(
                                        fontSize: 12,
                                        fontWeight: FontWeight.w600,
                                        color: scheme.primary,
                                      ),
                                    ),
                                  ),
                                  if (_detail!.assignedToName == null)
                                    FilledButton.tonal(
                                      onPressed: _claim,
                                      child: const Text('Klaim Tiket'),
                                    ),
                                ],
                              ),
                            ],
                          ),
                        ),
                      ),
                      const SizedBox(height: 14),
                      ..._detail!.replies.map((r) {
                        final isStaff = r.userRole != 'customer';
                        final Color bg;
                        final Color fg;
                        if (r.isInternalNote) {
                          bg = sc.warningContainer;
                          fg = sc.onWarningContainer;
                        } else if (isStaff) {
                          bg = scheme.primaryContainer;
                          fg = scheme.onPrimaryContainer;
                        } else {
                          bg = scheme.surfaceContainerHigh;
                          fg = scheme.onSurface;
                        }

                        return Align(
                          alignment: isStaff
                              ? Alignment.centerRight
                              : Alignment.centerLeft,
                          child: Container(
                            margin: const EdgeInsets.only(bottom: 10),
                            padding: const EdgeInsets.all(12),
                            constraints: const BoxConstraints(maxWidth: 310),
                            decoration: BoxDecoration(
                              color: bg,
                              borderRadius: BorderRadius.circular(18),
                            ),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  '${r.userName}${r.isInternalNote ? ' • Catatan Internal' : ''}',
                                  style: TextStyle(
                                    fontSize: 12,
                                    fontWeight: FontWeight.w700,
                                    color: fg,
                                  ),
                                ),
                                const SizedBox(height: 4),
                                Text(
                                  r.message,
                                  style: TextStyle(fontSize: 13, color: fg),
                                ),
                              ],
                            ),
                          ),
                        );
                      }),
                    ],
                  ),
                ),

                // Reply Bar
                Container(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 14),
                  decoration: BoxDecoration(
                    color: scheme.surfaceContainer,
                    border: Border(
                      top: BorderSide(color: scheme.outlineVariant),
                    ),
                  ),
                  child: SafeArea(
                    top: false,
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Row(
                          children: [
                            Switch.adaptive(
                              value: _isInternalNote,
                              onChanged: (v) => setState(() => _isInternalNote = v),
                            ),
                            const SizedBox(width: 6),
                            Text(
                              'Catatan Internal (tersembunyi dari pelanggan)',
                              style: TextStyle(
                                fontSize: 12,
                                color: scheme.onSurfaceVariant,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        Row(
                          children: [
                            Expanded(
                              child: TextField(
                                controller: _replyController,
                                textInputAction: TextInputAction.send,
                                onSubmitted: (_) => _sendReply(),
                                decoration: InputDecoration(
                                  hintText: _isInternalNote
                                      ? 'Tulis catatan internal NOC...'
                                      : 'Balas pelanggan...',
                                ),
                              ),
                            ),
                            const SizedBox(width: 8),
                            IconButton.filled(
                              onPressed: _sending ? null : _sendReply,
                              icon: const Icon(Icons.send_rounded),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
    );
  }
}
