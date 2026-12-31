import 'package:material_ui/material_ui.dart';

import '../../core/formatters.dart';
import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';
import 'customer_detail_screen.dart';

class CustomersScreen extends StatefulWidget {
  const CustomersScreen({
    super.key,
    required this.controller,
    required this.onDataLoaded,
  });

  final AppController controller;
  final void Function(List<SelectOption> packages, List<SelectOption> routers)
      onDataLoaded;

  @override
  State<CustomersScreen> createState() => CustomersScreenState();
}

class CustomersScreenState extends State<CustomersScreen> {
  final _searchController = TextEditingController();
  String _statusFilter = 'all';
  List<CustomerSummary> _customers = const [];
  bool _loading = true;
  String? _error;

  static const _filters = [
    ('all', 'Semua'),
    ('active', 'Aktif'),
    ('isolated', 'Terisolir'),
    ('pending_installation', 'Pending'),
  ];

  @override
  void initState() {
    super.initState();
    reload();
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  void applyFilter(String status) {
    setState(() => _statusFilter = status);
    reload();
  }

  Future<void> reload() async {
    setState(() {
      _loading = _customers.isEmpty;
      _error = null;
    });
    try {
      final result = await widget.controller.api.fetchCustomers(
        search: _searchController.text,
        status: _statusFilter,
      );
      if (!mounted) return;
      widget.onDataLoaded(result.packages, result.routers);
      setState(() {
        _customers = result.customers;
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

    return RefreshIndicator(
      onRefresh: reload,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 100),
        children: [
          // M3 Pill SearchBar
          SearchBar(
            controller: _searchController,
            hintText: 'Cari nama, IQ-Code, PPPoE, IP...',
            elevation: const WidgetStatePropertyAll(0),
            backgroundColor: WidgetStatePropertyAll(scheme.surfaceContainerHigh),
            leading: Icon(Icons.search_rounded, color: scheme.onSurfaceVariant),
            trailing: [
              if (_searchController.text.isNotEmpty)
                IconButton(
                  onPressed: () {
                    _searchController.clear();
                    reload();
                  },
                  icon: const Icon(Icons.close_rounded),
                ),
            ],
            onChanged: (_) => reload(),
          ),
          const SizedBox(height: 12),

          // FilterChip Row
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: _filters.map((entry) {
                final selected = _statusFilter == entry.$1;
                return Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: FilterChip(
                    selected: selected,
                    label: Text(entry.$2),
                    onSelected: (_) => applyFilter(entry.$1),
                  ),
                );
              }).toList(),
            ),
          ),
          const SizedBox(height: 12),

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
          else if (_customers.isEmpty)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(24),
                child: Text(
                  'Tidak ada pelanggan yang cocok dengan filter saat ini.',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: scheme.onSurfaceVariant),
                ),
              ),
            )
          else
            ..._customers.map(
              (c) => Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: Card(
                  child: InkWell(
                    borderRadius: BorderRadius.circular(22),
                    onTap: () async {
                      await Navigator.of(context).push(
                        MaterialPageRoute<void>(
                          builder: (_) => CustomerDetailScreen(
                            controller: widget.controller,
                            customerId: c.id,
                          ),
                        ),
                      );
                      reload();
                    },
                    child: Padding(
                      padding: const EdgeInsets.all(14),
                      child: Row(
                        children: [
                          Container(
                            width: 46,
                            height: 46,
                            decoration: BoxDecoration(
                              color: scheme.primaryContainer,
                              borderRadius: BorderRadius.circular(15),
                            ),
                            alignment: Alignment.center,
                            child: Text(
                              c.initials,
                              style: TextStyle(
                                fontWeight: FontWeight.w700,
                                color: scheme.onPrimaryContainer,
                              ),
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Row(
                                  children: [
                                    Expanded(
                                      child: Text(
                                        c.fullName,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: const TextStyle(
                                          fontWeight: FontWeight.w600,
                                          fontSize: 14,
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: 8),
                                    StatusBadge(
                                      status: c.primaryStatus ?? 'pending_installation',
                                    ),
                                  ],
                                ),
                                const SizedBox(height: 3),
                                Text(
                                  '${c.customerCode} • ${c.primaryPackage ?? 'Belum berlangganan'}',
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: TextStyle(
                                    fontSize: 12,
                                    color: scheme.onSurfaceVariant,
                                  ),
                                ),
                                if (c.primaryPppoe != null) ...[
                                  const SizedBox(height: 2),
                                  Text(
                                    '${c.primaryPppoe}${c.primaryIp != null ? ' • ${c.primaryIp}' : ''}',
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: TextStyle(
                                      fontSize: 12,
                                      fontFamily: 'monospace',
                                      color: scheme.onSurfaceVariant,
                                    ),
                                  ),
                                ],
                              ],
                            ),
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
