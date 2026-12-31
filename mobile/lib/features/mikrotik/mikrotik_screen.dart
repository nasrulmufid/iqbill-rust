import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';
import '../../core/theme/iqbill_theme.dart';

class MikrotikScreen extends StatefulWidget {
  const MikrotikScreen({super.key, required this.controller});

  final AppController controller;

  @override
  State<MikrotikScreen> createState() => MikrotikScreenState();
}

class MikrotikScreenState extends State<MikrotikScreen> {
  MikrotikPppoeData? _data;
  int? _selectedRouterId;
  String _segment = 'sessions'; // sessions | secrets | reconcile
  bool _loading = true;
  bool _trafficPlaying = true;
  String? _error;

  final List<TrafficSample> _history = [
    const TrafficSample(rxMbps: 112, txMbps: 28),
    const TrafficSample(rxMbps: 124, txMbps: 34),
    const TrafficSample(rxMbps: 132, txMbps: 37),
    const TrafficSample(rxMbps: 128, txMbps: 31),
    const TrafficSample(rxMbps: 141, txMbps: 42),
    const TrafficSample(rxMbps: 136, txMbps: 36),
    const TrafficSample(rxMbps: 148, txMbps: 44),
    const TrafficSample(rxMbps: 143, txMbps: 39),
  ];
  Timer? _trafficTimer;

  @override
  void initState() {
    super.initState();
    reload();
    _trafficTimer = Timer.periodic(
      const Duration(seconds: 3),
      (_) => _pollTraffic(),
    );
  }

  @override
  void dispose() {
    _trafficTimer?.cancel();
    super.dispose();
  }

  Future<void> reload({int? routerId}) async {
    final targetRouter = routerId ?? _selectedRouterId;
    setState(() {
      _loading = _data == null;
      _error = null;
    });
    try {
      final result = await widget.controller.api.fetchMikrotikPppoe(
        routerId: targetRouter,
      );
      if (!mounted) return;
      setState(() {
        _data = result;
        _selectedRouterId = result.selectedRouterId;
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

  Future<void> _pollTraffic() async {
    if (!_trafficPlaying || !mounted || _data == null) return;
    final routerId = _selectedRouterId;
    final sessions = _data!.activeSessions;
    if (routerId == null || sessions.isEmpty) return;

    try {
      final sample = await widget.controller.api.fetchTraffic(
        routerId: routerId,
        username: sessions.first.name,
      );
      if (!mounted) return;
      setState(() {
        _history.removeAt(0);
        _history.add(sample);
      });
    } catch (_) {
      // Keep last known samples if router traffic endpoint times out.
    }
  }

  Future<void> _disconnectSession(PppoeSession session) async {
    final routerId = _selectedRouterId;
    if (routerId == null) return;

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Putuskan Sesi PPPoE?'),
        content: Text(
          'Sesi aktif ${session.name} (${session.address}) akan diputuskan dari router.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Batal'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Putuskan'),
          ),
        ],
      ),
    );

    if (confirmed != true) return;
    try {
      final msg = await widget.controller.api.disconnectPppoeSession(
        routerId: routerId,
        sessionId: session.id,
      );
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      reload();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  Future<void> _reconcileSelected() async {
    final routerId = _selectedRouterId;
    if (routerId == null) return;
    try {
      final msg = await widget.controller.api.reconcileRouter(routerId);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(msg)));
      reload();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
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
              Text(_error!, textAlign: TextAlign.center),
              const SizedBox(height: 12),
              FilledButton.tonal(onPressed: reload, child: const Text('Coba Lagi')),
            ],
          ),
        ),
      );
    }

    final data = _data!;
    final selectedRouter = data.routers.cast<MikrotikRouterItem?>().firstWhere(
          (r) => r?.id == _selectedRouterId,
          orElse: () => data.routers.isNotEmpty ? data.routers.first : null,
        );
    final latest = _history.last;

    return RefreshIndicator(
      onRefresh: reload,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 100),
        children: [
          if (data.routers.isNotEmpty)
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: data.routers.map((r) {
                  final selected = r.id == selectedRouter?.id;
                  return Padding(
                    padding: const EdgeInsets.only(right: 8),
                    child: ChoiceChip(
                      selected: selected,
                      avatar: Icon(
                        Icons.circle,
                        size: 10,
                        color: r.isReachable ? sc.success : scheme.error,
                      ),
                      label: Text(r.name),
                      onSelected: (_) => reload(routerId: r.id),
                    ),
                  );
                }).toList(),
              ),
            ),

          const SizedBox(height: 12),

          if (selectedRouter != null)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                selectedRouter.name,
                                style: const TextStyle(
                                  fontWeight: FontWeight.w700,
                                  fontSize: 15,
                                ),
                              ),
                              const SizedBox(height: 2),
                              Text(
                                '${selectedRouter.host} • ROS ${selectedRouter.rosVersionType}',
                                style: TextStyle(
                                  fontSize: 12,
                                  fontFamily: 'monospace',
                                  color: scheme.onSurfaceVariant,
                                ),
                              ),
                            ],
                          ),
                        ),
                        StatusBadge(
                          status: selectedRouter.isReachable ? 'active' : 'failed',
                        ),
                      ],
                    ),
                    const SizedBox(height: 12),
                    Row(
                      children: [
                        Expanded(
                          child: _StatBox(
                            label: 'Sesi Aktif',
                            value: '${data.activeSessions.length}',
                          ),
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: _StatBox(
                            label: 'Total Secrets',
                            value: '${data.secrets.length}',
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),

          const SizedBox(height: 12),

          // Live Traffic Monitor Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const Text(
                              'Live Traffic Monitor (3 dtk)',
                              style: TextStyle(
                                fontSize: 13,
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                            const SizedBox(height: 4),
                            Wrap(
                              spacing: 12,
                              runSpacing: 2,
                              children: [
                                Text(
                                  '↓ Rx ${latest.rxMbps.toStringAsFixed(1)} Mbps',
                                  style: TextStyle(
                                    fontSize: 12,
                                    fontWeight: FontWeight.w700,
                                    color: scheme.primary,
                                  ),
                                ),
                                Text(
                                  '↑ Tx ${latest.txMbps.toStringAsFixed(1)} Mbps',
                                  style: TextStyle(
                                    fontSize: 12,
                                    fontWeight: FontWeight.w700,
                                    color: scheme.tertiary,
                                  ),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ),
                      const SizedBox(width: 8),
                      FilledButton.tonal(
                        onPressed: () =>
                            setState(() => _trafficPlaying = !_trafficPlaying),
                        child: Text(_trafficPlaying ? 'Jeda' : 'Lanjut'),
                      ),
                    ],
                  ),
                  const SizedBox(height: 14),
                  SizedBox(
                    height: 92,
                    width: double.infinity,
                    child: CustomPaint(
                      painter: _TrafficSparklinePainter(
                        history: _history,
                        rxColor: scheme.primary,
                        txColor: scheme.tertiary,
                        gridColor: scheme.outlineVariant,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),

          if (data.errorMessage != null) ...[
            const SizedBox(height: 12),
            Container(
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: scheme.errorContainer,
                borderRadius: BorderRadius.circular(14),
              ),
              child: Text(
                data.errorMessage!,
                style: TextStyle(fontSize: 12, color: scheme.onErrorContainer),
              ),
            ),
          ],

          const SizedBox(height: 14),

          SegmentedButton<String>(
            segments: const [
              ButtonSegment(value: 'sessions', label: Text('Sesi Aktif')),
              ButtonSegment(value: 'secrets', label: Text('Secrets')),
              ButtonSegment(value: 'reconcile', label: Text('Rekonsiliasi')),
            ],
            selected: {_segment},
            onSelectionChanged: (s) => setState(() => _segment = s.first),
          ),

          const SizedBox(height: 12),

          if (_segment == 'sessions')
            ..._buildSessionsList(data.activeSessions, scheme)
          else if (_segment == 'secrets')
            ..._buildSecretsList(data.secrets, scheme)
          else
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const Text(
                      'Rekonsiliasi Antrean MikroTik',
                      style: TextStyle(fontWeight: FontWeight.w700, fontSize: 14),
                    ),
                    const SizedBox(height: 6),
                    Text(
                      'Sinkronkan ulang semua perubahan secret, isolir, dan profil yang tertunda pada router terpilih.',
                      style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
                    ),
                    const SizedBox(height: 14),
                    FilledButton.icon(
                      onPressed: _reconcileSelected,
                      icon: const Icon(Icons.sync_rounded),
                      label: const Text('Jalankan Rekonsiliasi Router'),
                    ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }

  List<Widget> _buildSessionsList(List<PppoeSession> sessions, ColorScheme scheme) {
    if (sessions.isEmpty) {
      return [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Text(
              'Tidak ada sesi PPPoE aktif pada router ini.',
              style: TextStyle(color: scheme.onSurfaceVariant),
            ),
          ),
        ),
      ];
    }
    return sessions
        .map(
          (s) => Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Card(
              child: Padding(
                padding: const EdgeInsets.all(14),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            s.name,
                            style: const TextStyle(
                              fontFamily: 'monospace',
                              fontWeight: FontWeight.w700,
                              fontSize: 13,
                            ),
                          ),
                          const SizedBox(height: 3),
                          Text(
                            '${s.address} • Uptime ${s.uptime}',
                            style: TextStyle(
                              fontSize: 12,
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ],
                      ),
                    ),
                    FilledButton.tonal(
                      style: FilledButton.styleFrom(
                        backgroundColor: scheme.errorContainer,
                        foregroundColor: scheme.onErrorContainer,
                        padding: const EdgeInsets.symmetric(
                          horizontal: 14,
                          vertical: 8,
                        ),
                      ),
                      onPressed: () => _disconnectSession(s),
                      child: const Text('Putus'),
                    ),
                  ],
                ),
              ),
            ),
          ),
        )
        .toList();
  }

  List<Widget> _buildSecretsList(List<PppoeSecret> secrets, ColorScheme scheme) {
    if (secrets.isEmpty) {
      return [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Text(
              'Belum ada PPPoE secret terbaca.',
              style: TextStyle(color: scheme.onSurfaceVariant),
            ),
          ),
        ),
      ];
    }
    return secrets
        .map(
          (s) => Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Card(
              child: ListTile(
                title: Text(
                  s.name,
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                subtitle: Text(
                  'Profile: ${s.profile}${s.remoteAddress != null ? ' • ${s.remoteAddress}' : ''}',
                  style: const TextStyle(fontSize: 12),
                ),
                trailing: StatusBadge(status: s.disabled ? 'isolated' : 'active'),
              ),
            ),
          ),
        )
        .toList();
  }
}

class _StatBox extends StatelessWidget {
  const _StatBox({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: scheme.surfaceContainer,
        borderRadius: BorderRadius.circular(14),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            label,
            style: TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
          ),
          const SizedBox(height: 2),
          Text(
            value,
            style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800),
          ),
        ],
      ),
    );
  }
}

class _TrafficSparklinePainter extends CustomPainter {
  _TrafficSparklinePainter({
    required this.history,
    required this.rxColor,
    required this.txColor,
    required this.gridColor,
  });

  final List<TrafficSample> history;
  final Color rxColor;
  final Color txColor;
  final Color gridColor;

  @override
  void paint(Canvas canvas, Size size) {
    final gridPaint = Paint()
      ..color = gridColor.withValues(alpha: 0.45)
      ..strokeWidth = 1;
    canvas.drawLine(
      Offset(0, size.height * 0.3),
      Offset(size.width, size.height * 0.3),
      gridPaint,
    );
    canvas.drawLine(
      Offset(0, size.height * 0.68),
      Offset(size.width, size.height * 0.68),
      gridPaint,
    );

    if (history.length < 2) return;

    final maxVal = history
        .map((e) => e.rxMbps > e.txMbps ? e.rxMbps : e.txMbps)
        .fold<double>(50, (a, b) => a > b ? a : b) *
        1.15;

    void drawLine(double Function(TrafficSample) selector, Color color, double width) {
      final paint = Paint()
        ..color = color
        ..strokeWidth = width
        ..style = PaintingStyle.stroke
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round;

      final path = Path();
      for (var i = 0; i < history.length; i++) {
        final x = (i / (history.length - 1)) * size.width;
        final normalized = (selector(history[i]) / maxVal).clamp(0.0, 1.0);
        final y = size.height - normalized * (size.height - 10) - 5;
        if (i == 0) {
          path.moveTo(x, y);
        } else {
          path.lineTo(x, y);
        }
      }
      canvas.drawPath(path, paint);
    }

    drawLine((s) => s.rxMbps, rxColor, 2.6);
    drawLine((s) => s.txMbps, txColor, 2.0);
  }

  @override
  bool shouldRepaint(covariant _TrafficSparklinePainter oldDelegate) => true;
}
