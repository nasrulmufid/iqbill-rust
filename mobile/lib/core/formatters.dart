import 'package:material_ui/material_ui.dart';

import 'theme/iqbill_theme.dart';

String formatRupiah(num value) {
  final rounded = value.round();
  final negative = rounded < 0;
  final digits = rounded.abs().toString();
  final buffer = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    final posFromRight = digits.length - i;
    if (i > 0 && posFromRight % 3 == 0) {
      buffer.write('.');
    }
    buffer.write(digits[i]);
  }
  return '${negative ? '-' : ''}Rp $buffer';
}

String formatRupiahString(String raw) {
  final parsed = double.tryParse(raw) ?? 0;
  return formatRupiah(parsed);
}

String compactRupiah(num value) {
  if (value >= 1e9) {
    return 'Rp ${(value / 1e9).toStringAsFixed(2).replaceAll('.', ',')} M';
  }
  if (value >= 1e6) {
    return 'Rp ${(value / 1e6).toStringAsFixed(2).replaceAll('.', ',')} Jt';
  }
  if (value >= 1e3) {
    return 'Rp ${(value / 1e3).toStringAsFixed(0)} Rb';
  }
  return formatRupiah(value);
}

String statusLabel(String status) {
  switch (status) {
    case 'active':
      return 'Aktif';
    case 'isolated':
      return 'Terisolir';
    case 'pending_installation':
      return 'Pending';
    case 'suspended':
      return 'Ditangguhkan';
    case 'terminated':
      return 'Berhenti';
    case 'unpaid':
      return 'Belum Lunas';
    case 'overdue':
      return 'Jatuh Tempo';
    case 'paid':
      return 'Lunas';
    case 'cancelled':
      return 'Dibatalkan';
    case 'open':
      return 'Terbuka';
    case 'in_progress':
      return 'Diproses';
    case 'waiting_customer':
      return 'Menunggu Pelanggan';
    case 'resolved':
      return 'Selesai';
    case 'closed':
      return 'Ditutup';
    case 'urgent':
      return 'Darurat';
    case 'high':
      return 'Tinggi';
    case 'medium':
      return 'Normal';
    case 'low':
      return 'Rendah';
    default:
      return status;
  }
}

class StatusBadge extends StatelessWidget {
  const StatusBadge({super.key, required this.status});

  final String status;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final sc = context.statusColors;

    final Color bg;
    final Color fg;
    switch (status) {
      case 'active':
      case 'paid':
      case 'resolved':
      case 'healthy':
        bg = sc.successContainer;
        fg = sc.onSuccessContainer;
      case 'isolated':
      case 'overdue':
      case 'urgent':
      case 'high':
      case 'failed':
        bg = scheme.errorContainer;
        fg = scheme.onErrorContainer;
      case 'unpaid':
      case 'in_progress':
      case 'open':
      case 'pending_installation':
      case 'waiting_customer':
        bg = sc.warningContainer;
        fg = sc.onWarningContainer;
      default:
        bg = scheme.secondaryContainer;
        fg = scheme.onSecondaryContainer;
    }

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Text(
        statusLabel(status),
        style: TextStyle(
          fontSize: 12,
          fontWeight: FontWeight.w600,
          color: fg,
        ),
      ),
    );
  }
}

Uri? buildWhatsAppUri(String phone, {String? text}) {
  final digits = phone.replaceAll(RegExp(r'\D'), '');
  if (digits.isEmpty) return null;
  final intl = digits.startsWith('0') ? '62${digits.substring(1)}' : digits;
  return Uri.https(
    'wa.me',
    '/$intl',
    text != null && text.isNotEmpty ? {'text': text} : null,
  );
}

Uri? buildMapsUri(String? lat, String? lng) {
  if (lat == null || lng == null || lat.isEmpty || lng.isEmpty) return null;
  return Uri.https('www.google.com', '/maps/search/', {'api': '1', 'query': '$lat,$lng'});
}
