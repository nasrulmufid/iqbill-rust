import 'package:material_ui/material_ui.dart';
import 'package:geolocator/geolocator.dart';

import '../../core/models/models.dart';
import '../../core/state/app_controller.dart';

class OnboardCustomerSheet extends StatefulWidget {
  const OnboardCustomerSheet({
    super.key,
    required this.controller,
    required this.packages,
    required this.routers,
  });

  final AppController controller;
  final List<SelectOption> packages;
  final List<SelectOption> routers;

  @override
  State<OnboardCustomerSheet> createState() => _OnboardCustomerSheetState();
}

class _OnboardCustomerSheetState extends State<OnboardCustomerSheet> {
  final _formKey = GlobalKey<FormState>();
  final _nameController = TextEditingController();
  final _phoneController = TextEditingController();
  final _addressController = TextEditingController();

  int? _packageId;
  int? _routerId;
  String _paymentMethod = 'online';
  String? _latitude;
  String? _longitude;
  bool _capturingGps = false;
  bool _submitting = false;

  @override
  void initState() {
    super.initState();
    if (widget.packages.isNotEmpty) _packageId = widget.packages.first.id;
    if (widget.routers.isNotEmpty) _routerId = widget.routers.first.id;
  }

  @override
  void dispose() {
    _nameController.dispose();
    _phoneController.dispose();
    _addressController.dispose();
    super.dispose();
  }

  Future<void> _captureGps() async {
    setState(() => _capturingGps = true);
    try {
      if (widget.controller.session?.isDemo == true) {
        setState(() {
          _latitude = '-6.915422';
          _longitude = '107.612904';
        });
        return;
      }

      var permission = await Geolocator.checkPermission();
      if (permission == LocationPermission.denied) {
        permission = await Geolocator.requestPermission();
      }
      if (permission == LocationPermission.denied ||
          permission == LocationPermission.deniedForever) {
        if (!mounted) return;
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Izin lokasi GPS ditolak perangkat.')),
        );
        return;
      }

      final pos = await Geolocator.getCurrentPosition();
      if (!mounted) return;
      setState(() {
        _latitude = pos.latitude.toStringAsFixed(6);
        _longitude = pos.longitude.toStringAsFixed(6);
      });
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Gagal membaca GPS: $e')),
      );
    } finally {
      if (mounted) setState(() => _capturingGps = false);
    }
  }

  Future<void> _submit() async {
    if (!_formKey.currentState!.validate()) return;
    setState(() => _submitting = true);
    try {
      final msg = await widget.controller.api.createCustomer(
        fullName: _nameController.text,
        phoneWhatsapp: _phoneController.text,
        installationAddress: _addressController.text,
        latitude: _latitude,
        longitude: _longitude,
        packageId: _packageId,
        routerId: _routerId,
        paymentMethod: _paymentMethod,
      );
      if (!mounted) return;
      Navigator.of(context).pop(msg);
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
    } finally {
      if (mounted) setState(() => _submitting = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final bottomInset = MediaQuery.of(context).viewInsets.bottom;

    return Padding(
      padding: EdgeInsets.fromLTRB(20, 0, 20, 20 + bottomInset),
      child: SingleChildScrollView(
        child: Form(
          key: _formKey,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                'ONBOARDING TEKNISI LAPANGAN',
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w700,
                  color: scheme.primary,
                ),
              ),
              const SizedBox(height: 2),
              Text(
                'Tambah Pelanggan Baru',
                style: Theme.of(context)
                    .textTheme
                    .titleLarge
                    ?.copyWith(fontWeight: FontWeight.w700),
              ),
              const SizedBox(height: 16),
              TextFormField(
                controller: _nameController,
                decoration: const InputDecoration(
                  labelText: 'Nama Lengkap',
                  prefixIcon: Icon(Icons.person_outline_rounded),
                ),
                validator: (v) => (v ?? '').trim().isEmpty ? 'Nama wajib diisi' : null,
              ),
              const SizedBox(height: 12),
              TextFormField(
                controller: _phoneController,
                keyboardType: TextInputType.phone,
                decoration: const InputDecoration(
                  labelText: 'Nomor WhatsApp',
                  hintText: '0812xxxxxxxx',
                  prefixIcon: Icon(Icons.phone_outlined),
                ),
                validator: (v) => (v ?? '').trim().isEmpty ? 'Nomor WA wajib diisi' : null,
              ),
              const SizedBox(height: 12),
              TextFormField(
                controller: _addressController,
                maxLines: 2,
                decoration: const InputDecoration(
                  labelText: 'Alamat Instalasi',
                  prefixIcon: Icon(Icons.home_outlined),
                ),
                validator: (v) => (v ?? '').trim().isEmpty ? 'Alamat wajib diisi' : null,
              ),
              const SizedBox(height: 12),
              if (widget.packages.isNotEmpty) ...[
                DropdownButtonFormField<int>(
                  initialValue: _packageId,
                  isExpanded: true,
                  decoration: const InputDecoration(labelText: 'Paket Layanan'),
                  items: widget.packages
                      .map((p) => DropdownMenuItem(value: p.id, child: Text(p.label)))
                      .toList(),
                  onChanged: (v) => setState(() => _packageId = v),
                ),
                const SizedBox(height: 12),
              ],
              if (widget.routers.isNotEmpty) ...[
                DropdownButtonFormField<int>(
                  initialValue: _routerId,
                  isExpanded: true,
                  decoration: const InputDecoration(labelText: 'Router MikroTik'),
                  items: widget.routers
                      .map((r) => DropdownMenuItem(value: r.id, child: Text(r.label)))
                      .toList(),
                  onChanged: (v) => setState(() => _routerId = v),
                ),
                const SizedBox(height: 12),
              ],
              SegmentedButton<String>(
                segments: const [
                  ButtonSegment(
                    value: 'online',
                    label: Text('QRIS Online'),
                    icon: Icon(Icons.qr_code_rounded),
                  ),
                  ButtonSegment(
                    value: 'cash',
                    label: Text('Tunai Langsung'),
                    icon: Icon(Icons.payments_rounded),
                  ),
                ],
                selected: {_paymentMethod},
                onSelectionChanged: (s) => setState(() => _paymentMethod = s.first),
              ),
              const SizedBox(height: 12),
              Container(
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: scheme.surfaceContainer,
                  borderRadius: BorderRadius.circular(16),
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text(
                            'Koordinat GPS Instalasi',
                            style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600),
                          ),
                          const SizedBox(height: 2),
                          Text(
                            _latitude != null && _longitude != null
                                ? '$_latitude, $_longitude'
                                : 'Belum dikunci',
                            style: TextStyle(
                              fontSize: 12,
                              fontFamily: 'monospace',
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ],
                      ),
                    ),
                    FilledButton.tonalIcon(
                      onPressed: _capturingGps ? null : _captureGps,
                      icon: const Icon(Icons.my_location_rounded, size: 18),
                      label: Text(_capturingGps ? 'Membaca...' : 'Ambil GPS'),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 16),
              FilledButton(
                onPressed: _submitting ? null : _submit,
                child: Text(
                  _submitting ? 'Menyimpan...' : 'Simpan & Provision PPPoE',
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
